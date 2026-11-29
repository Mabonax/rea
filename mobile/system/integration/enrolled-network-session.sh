#!/bin/sh
# Run only in the disposable networking guest, before production installation.
set -eu
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C
[ "$(id -u)" -eq 0 ]
[ "$(uname -m)" = aarch64 ]
grep -Fxq ID=rea-mobile /etc/os-release
grep -qw rea.network-fixture=1 /proc/cmdline
[ ! -e /etc/rea-core ] && [ ! -L /etc/rea-core ]
install -d -m 0755 /etc/rea-core /etc/rea-core/apps
install -d -m 0700 /etc/rea-core/network-grants
# Use the actual administrative enrollment and grant tools, not synthetic UIDs.
sh /rea-enroll-app add netreader
sh /rea-enroll-app add netother
useradd --system --user-group --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin rea-core
sh /rea-networkctl grant netreader 10.77.20.2 8443
# The parent owns the disposable fixture scope. Never recover arbitrary
# namespace names or run this guard outside the isolated test guest.
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]
# Boot-scoped write-ahead ownership record; never sourced as shell.
umask 077
journal_dir=/run/rea-network-owner
mkdir -m 0700 "$journal_dir"
journal="$journal_dir/session"
# Only the disposable guest may mount and own this cgroup hierarchy.
cgroot=/sys/fs/cgroup
mkdir -p "$cgroot"
mount -t cgroup2 none "$cgroot"
[ "$(stat -f -c %T "$cgroot")" = cgroup2fs ]
cgbase="$cgroot/rea-fixture"
mkdir "$cgbase"
# Require the actual controllers rather than silently skipping limits.
for controller in cpu memory pids io; do
    grep -qw "$controller" "$cgroot/cgroup.controllers"
done
printf '+cpu +memory +pids +io\n' > "$cgroot/cgroup.subtree_control"
printf '+cpu +memory +pids +io\n' > "$cgbase/cgroup.subtree_control"
configure_group() {
    group_path="$cgbase/$1"
    mkdir "$group_path" || return 1
    printf '134217728\n' > "$group_path/memory.max" || return 1
    printf '0\n' > "$group_path/memory.swap.max" || return 1
    printf '50000 100000\n' > "$group_path/cpu.max" || return 1
    printf '32\n' > "$group_path/pids.max" || return 1
    [ "$(cat "$group_path/memory.max")" = 134217728 ] &&
    [ "$(cat "$group_path/memory.swap.max")" = 0 ] &&
    [ "$(cat "$group_path/cpu.max")" = '50000 100000' ] &&
    [ "$(cat "$group_path/pids.max")" = 32 ]
}
boot_id=$(cat /proc/sys/kernel/random/boot_id)
read -r app_uid generation extra < /etc/rea-core/apps/netreader
[ -z "$extra" ]
printf '%s\n' "$boot_id" | grep -Eq '^[a-f0-9-]{36}$'
printf '%s\n' "$generation" | grep -Eq '^[a-f0-9]{32}$'
write_intent() (
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    [ ! -e "$journal" ] && [ ! -L "$journal" ] || exit 1
    [ -z "$(ip netns list)" ] || exit 1
    tmp=$(mktemp "$journal_dir/intent.XXXXXX")
    trap 'rm -f -- "$tmp"' EXIT
    printf 'v1 %s %s netreader %s %s rea-driver-client rea-driver-server rea-fixture/%s\n' \
        "$boot_id" "$1" "$app_uid" "$generation" "$1" > "$tmp"
    mv -T -- "$tmp" "$journal"
)
verify_intent() {
    [ -f "$journal" ] && [ ! -L "$journal" ] || return 1
    [ "$(stat -c '%u:%a:%h' "$journal")" = '0:600:1' ] || return 1
    [ "$(wc -l < "$journal")" -eq 1 ] || return 1
    read -r version boot session_id app uid gen client server group extra < "$journal" || return 1
    [ "$version" = v1 ] && [ "$boot" = "$boot_id" ] &&
    [ "$session_id" = "$1" ] && [ "$app" = netreader ] &&
    [ "$uid" = "$app_uid" ] && [ "$gen" = "$generation" ] &&
    [ "$client" = rea-driver-client ] && [ "$server" = rea-driver-server ] &&
    [ "$group" = "rea-fixture/$1" ] && [ -z "$extra" ]
}
recover() (
    exec 9>/run/rea-network-fixture.lock || exit 1
    flock -n 9 || exit 1
    verify_intent "$1" || exit 1
    for ns in rea-driver-client rea-driver-server; do
        listing=$(ip netns list) || exit 1
        if printf '%s\n' "$listing" | awk '{print $1}' | grep -Fxq "$ns"; then
            case "$ns" in
                rea-driver-client) link=rea-client ;;
                rea-driver-server) link=rea-server ;;
            esac
            if ip -n "$ns" link show dev "$link" >/dev/null 2>&1; then
                ip -n "$ns" link set "$link" down || exit 1
            fi
            up=$(ip -n "$ns" -o link show up) || exit 1
            [ -z "$up" ] || exit 1
        fi
    done
    if [ "$#" -eq 2 ]; then
        read -r isolated_at _idle < /proc/uptime || exit 1
        printf 'REA_CRASH_ISOLATION_UPTIME %s %s\n' "$2" "$isolated_at"
    fi
    # The journal binds an exact cgroup path, never an arbitrary PID list.
    group="$cgbase/$1"
    if [ -d "$group" ]; then
        [ -f "$group/cgroup.kill" ] || exit 1
        printf '1\n' > "$group/cgroup.kill" || exit 1
        for _attempt in 1 2 3 4 5 6 7 8 9 10; do
            if grep -Fxq 'populated 0' "$group/cgroup.events"; then break; fi
            sleep 1
        done
        grep -Fxq 'populated 0' "$group/cgroup.events" || exit 1
        rmdir "$group" || exit 1
    fi
    for ns in rea-driver-client rea-driver-server; do
        listing=$(ip netns list) || exit 1
        if printf '%s\n' "$listing" | awk '{print $1}' | grep -Fxq "$ns"; then
            occupants=$(ip netns pids "$ns") || exit 1
            [ -z "$occupants" ] || exit 1
            ip netns del "$ns" || exit 1
        fi
    done
    listing=$(ip netns list) || exit 1
    [ -z "$listing" ] || exit 1
    links=$(ip -o link show) || exit 1
    [ "$(printf '%s\n' "$links" | wc -l)" -eq 1 ] || exit 1
    rm -- "$journal"
)
# Bound supervisor execution. timeout owns the direct child; recovery
# deliberately does not assume all descendants belong to its process group.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
configure_group "$session"
# Move the launcher itself before exec; all its descendants inherit membership.
if timeout -k 5 90 sh -c '
    printf "%s\n" "$$" > "$1/cgroup.procs" || exit 1
    shift
    exec /rea-enrolled-network-session "$@"
' sh "$cgbase/$session" "$(id -u rea-admin)" "$(id -u rea-core)"; then
    recover "$session"
else
    # A failed test remains failed even if resources were recovered.
    if recover "$session"; then
        echo REA_ENROLLED_RECOVERY_CLEAN
    else
        echo REA_ENROLLED_RECOVERY_QUARANTINED
    fi
    exit 1
fi
# Inject an abandoned empty namespace pair and prove external cleanup.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
(
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    ip netns add rea-driver-client
    ip netns add rea-driver-server
    ip -n rea-driver-client link add rea-client type veth peer name rea-server netns rea-driver-server
    ip -n rea-driver-client link set rea-client up
    ip -n rea-driver-server link set rea-server up
)
recover "$session"
echo REA_ENROLLED_RECOVERY_OK
# Crash injection: a separate process acquires the lock, creates a
# disconnected namespace pair, enables both links and is killed.
# The parent observes the child exit before attempting recovery.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
ready=$(mktemp /run/rea-recovery-ready.XXXXXX)
trap 'rm -f -- "$ready"' EXIT
(
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    ip netns add rea-driver-client
    ip netns add rea-driver-server
    ip -n rea-driver-client link add rea-client type veth peer name rea-server netns rea-driver-server
    ip -n rea-driver-client link set rea-client up
    ip -n rea-driver-server link set rea-server up
    printf 'ready\n' > "$ready"
    exec sleep 60
) &
owner=$!
for _attempt in 1 2 3 4 5 6 7 8 9 10; do
    if grep -Fxq ready "$ready"; then break; fi
    if ! kill -0 "$owner" 2>/dev/null; then break; fi
    sleep 1
done
if ! grep -Fxq ready "$ready"; then
    kill -KILL "$owner" 2>/dev/null || :
    wait "$owner" 2>/dev/null || :
    recover "$session" || :
    exit 1
fi
kill -KILL "$owner"
if wait "$owner" 2>/dev/null; then exit 1; fi
recover "$session"
rm -f -- "$ready"
trap - EXIT
echo REA_ENROLLED_OWNER_CRASH_RECOVERED
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
if recover wrong-session; then exit 1; fi
[ -f "$journal" ]
recover "$session"
[ ! -e "$journal" ]
echo REA_ENROLLED_JOURNAL_OK
# Independent containment test: a launcher and its child both occupy
# the journal-bound group. Recovery must kill the group and remove it.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
configure_group "$session"
sh -c '
    printf "%s\n" "$$" > "$1/cgroup.procs" || exit 1
    sleep 60 &
    wait
' sh "$cgbase/$session" &
contained=$!
for _attempt in 1 2 3 4 5 6 7 8 9 10; do
    members=$(wc -l < "$cgbase/$session/cgroup.procs")
    if [ "$members" -ge 2 ]; then break; fi
    sleep 1
done
[ "$(wc -l < "$cgbase/$session/cgroup.procs")" -ge 2 ]
recover "$session"
if wait "$contained" 2>/dev/null; then exit 1; fi
[ ! -e "$cgbase/$session" ]
echo REA_ENROLLED_CGROUP_OK
echo REA_ENROLLED_RESOURCE_LIMITS_OK
# Fresh group per resource test; the recovery parent stays outside it.
run_limited() {
    timeout -k 2 15 sh -c '
        printf "%s\n" "$$" > "$1/cgroup.procs" || exit 1
        shift
        exec /usr/bin/python3 -c "$1"
    ' sh "$cgbase/$session" "$1"
}
counter() {
    awk -v key="$2" '$1 == key { print $2; found=1 } END { if (!found) exit 1 }' "$1"
}
# CPU: require a kernel throttle counter increase, not merely elapsed time.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
configure_group "$session"
before=$(counter "$cgbase/$session/cpu.stat" nr_throttled)
if ! run_limited '
import time
end=time.monotonic()+2
while time.monotonic()<end:
    pass
'; then
    recover "$session" || :
    exit 1
fi
after=$(counter "$cgbase/$session/cpu.stat" nr_throttled)
[ "$after" -gt "$before" ] || { recover "$session" || :; exit 1; }
printf 'REA_RESOURCE_COUNTER cpu %s %s\n' "$before" "$after"
recover "$session"
echo REA_ENROLLED_CPU_THROTTLED
# PIDs: a bounded thread allocation must reach EAGAIN at the task ceiling.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
configure_group "$session"
before=$(counter "$cgbase/$session/pids.events" max)
if ! run_limited '
import threading
event=threading.Event()
threads=[]
denied=False
try:
    for i in range(40):
        t=threading.Thread(target=event.wait,args=(5,))
        try:
            t.start()
        except RuntimeError:
            denied=True
            break
        threads.append(t)
    assert denied and 1<=len(threads)<=31
finally:
    event.set()
    for t in threads:
        t.join()
'; then
    recover "$session" || :
    exit 1
fi
after=$(counter "$cgbase/$session/pids.events" max)
[ "$after" -gt "$before" ] || { recover "$session" || :; exit 1; }
printf 'REA_RESOURCE_COUNTER pids %s %s\n' "$before" "$after"
recover "$session"
echo REA_ENROLLED_PIDS_DENIED
# Memory: require a cgroup-local OOM kill. Never allocate outside this group.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
configure_group "$session"
before=$(counter "$cgbase/$session/memory.events" oom_kill)
status=0
run_limited '
blocks=[]
for i in range(48):
    block=bytearray(4*1024*1024)
    for page in range(0,len(block),4096):
        block[page]=1
    blocks.append(block)
' || status=$?
after=$(counter "$cgbase/$session/memory.events" oom_kill)
if [ "$status" -ne 137 ] || [ "$after" -le "$before" ]; then
    recover "$session" || :
    exit 1
fi
printf 'REA_RESOURCE_COUNTER memory %s %s\n' "$before" "$after"
recover "$session"
echo REA_ENROLLED_MEMORY_OOM_OK
# Storage: resolve the actual root filesystem block device, never assume
# a host device name. The disposable root disk is the only write target.
storage_failure() {
    printf 'fixture storage: %s\n' "$1" >&2
    exit 1
}
device=$(findmnt -nr -o MAJ:MIN --target /) || storage_failure 'root device lookup failed'
printf '%s\n' "$device" | grep -Eq '^[0-9]+:[0-9]+$' || storage_failure "unexpected root device: $device"
[ -e "/sys/dev/block/$device" ] || storage_failure "root device $device is missing from sysfs"
[ "$(findmnt -nr -o FSTYPE --target /)" = ext4 ] || storage_failure 'root filesystem is not ext4'
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
configure_group "$session"
group_path="$cgbase/$session"
printf '%s rbps=1048576 wbps=1048576\n' "$device" > "$group_path/io.max"
awk -v dev="$device" '$1==dev { for(i=2;i<=NF;i++) {if($i=="rbps=1048576") r=1; if($i=="wbps=1048576") w=1} } END {exit !(r&&w)}' "$group_path/io.max" ||
    storage_failure "unexpected limits for $device: $(cat "$group_path/io.max")"
io_bytes() {
    awk -v dev="$device" -v key="$2" '$1==dev {for(i=2;i<=NF;i++) {split($i,a,"="); if(a[1]==key) {print a[2]; found=1}}} END {if(!found) print 0}' "$1"
}
# O_DIRECT avoids counting only cached writes. Bound file size and duration.
scratch=$(mktemp /rea-io-probe.XXXXXX)
before=$(io_bytes "$group_path/io.stat" wbytes)
if ! timeout -k 2 30 sh -c '
    printf "%s\n" "$$" > "$1/cgroup.procs" || exit 1
    exec dd if=/dev/zero of="$2" bs=1M count=4 oflag=direct conv=fsync status=none
' sh "$group_path" "$scratch"; then
    rm -f -- "$scratch"
    recover "$session" || :
    exit 1
fi
after=$(io_bytes "$group_path/io.stat" wbytes)
if [ "$((after-before))" -lt 4194304 ]; then
    rm -f -- "$scratch"
    recover "$session" || :
    storage_failure "direct write counter increased from $before to $after for $device"
fi
printf 'REA_RESOURCE_COUNTER io_write %s %s\n' "$before" "$after"
before=$(io_bytes "$group_path/io.stat" rbytes)
if ! timeout -k 2 30 sh -c '
    printf "%s\n" "$$" > "$1/cgroup.procs" || exit 1
    exec dd if="$2" of=/dev/null bs=1M count=4 iflag=direct status=none
' sh "$group_path" "$scratch"; then
    rm -f -- "$scratch"
    recover "$session" || :
    exit 1
fi
after=$(io_bytes "$group_path/io.stat" rbytes)
rm -f -- "$scratch"
if [ "$((after-before))" -lt 4194304 ]; then
    recover "$session" || :
    storage_failure "direct read counter increased from $before to $after for $device"
fi
printf 'REA_RESOURCE_COUNTER io_read %s %s\n' "$before" "$after"
recover "$session"
echo REA_ENROLLED_IO_ACCOUNTING_OK
# Re-authorize only for the isolated crash fixture. Administrative
# permission is explicitly removed again after the owner is killed.
sh /rea-networkctl grant netreader 10.77.20.2 8443
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
configure_group "$session"
crash_ready="$journal_dir/crash-ready"
[ ! -e "$crash_ready" ]
sh -c '
    printf "%s\n" "$$" > "$1/cgroup.procs" || exit 1
    shift
    exec /rea-enrolled-network-session "$@" --crash-fixture
' sh "$cgbase/$session" "$(id -u rea-admin)" "$(id -u rea-core)" &
supervisor_pid=$!
# Allow the same bounded setup work as the normal lifecycle on slower TCG
# hosts. The live TCP and SIGKILL checks still follow readiness.
for _attempt in $(seq 1 60); do
    if [ -s "$crash_ready" ]; then break; fi
    if ! kill -0 "$supervisor_pid" 2>/dev/null; then break; fi
    sleep 1
done
if [ ! -f "$crash_ready" ] || [ "$(cat "$crash_ready")" != "$supervisor_pid" ] ||
   ! grep -Fxq "$supervisor_pid" "$cgbase/$session/cgroup.procs"; then
    if [ -s "$crash_ready" ]; then
        echo 'crash fixture: readiness PID or cgroup ownership did not match' >&2
    else
        echo 'crash fixture: supervisor did not publish readiness' >&2
    fi
    kill -KILL "$supervisor_pid" 2>/dev/null || :
    wait "$supervisor_pid" 2>/dev/null || :
    recover "$session" || :
    exit 1
fi
# Independent kernel observation of the live connection before crash.
if ! ip netns exec rea-driver-client ss -Htn state established | grep -Fq '10.77.20.2:8443'; then
    echo 'crash fixture: established socket was not observed' >&2
    kill -KILL "$supervisor_pid" 2>/dev/null || :
    wait "$supervisor_pid" 2>/dev/null || :
    recover "$session" || :
    exit 1
fi
echo REA_ENROLLED_CRASH_LIVE_FLOW
read -r kill_at _idle < /proc/uptime
kill -KILL "$supervisor_pid"
status=0
wait "$supervisor_pid" 2>/dev/null || status=$?
[ "$status" -eq 137 ]
# Recovery isolates both links before killing the remaining cgroup.
if ! recover "$session" "$kill_at"; then
    echo REA_ENROLLED_RECOVERY_QUARANTINED
    exit 1
fi
sh /rea-networkctl revoke netreader
rm -- "$crash_ready"
[ ! -e "$journal" ]
[ ! -e "$cgbase/$session" ]
[ ! -e /etc/rea-core/network-grants/netreader ]
echo REA_ENROLLED_SUPERVISOR_CRASH_RECOVERED
rmdir "$cgbase"
umount "$cgroot"
[ ! -e /etc/rea-core/network-grants/netreader ]
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]
