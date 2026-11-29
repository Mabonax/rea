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
# Boot-scoped write-ahead ownership record. Root-only, never sourced as shell.
umask 077
journal_dir=/run/rea-network-owner
mkdir -m 0700 "$journal_dir"
journal="$journal_dir/session"
boot_id=$(cat /proc/sys/kernel/random/boot_id)
read -r app_uid generation extra < /etc/rea-core/apps/netreader
[ -z "$extra" ]
printf '%s\n' "$boot_id" | grep -Eq '^[a-f0-9-]{36}
    exec 9>/run/rea-network-fixture.lock || exit 1
    flock -n 9 || exit 1
    verify_intent "$1" || exit 1
    # Stop connectivity before inspecting or terminating processes.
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
    # Do not kill numeric PIDs from a stale list: refuse live occupants.
    # The external watchdog must own process-tree termination separately.
    for ns in rea-driver-client rea-driver-server; do
        if ip netns list | awk '{print $1}' | grep -Fxq "$ns"; then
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
if timeout -k 5 90 /rea-enrolled-network-session "$(id -u rea-admin)" "$(id -u rea-core)"; then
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
for attempt in 1 2 3 4 5 6 7 8 9 10; do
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
# An incorrect session identity must not authorize recovery or consume intent.
session=$(cat /proc/sys/kernel/random/uuid)
write_intent "$session"
if recover wrong-session; then exit 1; fi
[ -f "$journal" ]
recover "$session"
[ ! -e "$journal" ]
echo REA_ENROLLED_JOURNAL_OK
[ ! -e /etc/rea-core/network-grants/netreader ]
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]

printf '%s\n' "$generation" | grep -Eq '^[a-f0-9]{32}
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    # Stop connectivity before inspecting or terminating processes.
    for ns in rea-driver-client rea-driver-server; do
        if ip netns list | awk '{print $1}' | grep -Fxq "$ns"; then
            case "$ns" in
                rea-driver-client) link=rea-client ;;
                rea-driver-server) link=rea-server ;;
            esac
            if ip -n "$ns" link show dev "$link" >/dev/null 2>&1; then
                ip -n "$ns" link set "$link" down
            fi
            [ -z "$(ip -n "$ns" -o link show up)" ]
        fi
    done
    # Do not kill numeric PIDs from a stale list: refuse live occupants.
    # The external watchdog must own process-tree termination separately.
    for ns in rea-driver-client rea-driver-server; do
        if ip netns list | awk '{print $1}' | grep -Fxq "$ns"; then
            [ -z "$(ip netns pids "$ns")" ]
            ip netns del "$ns"
        fi
    done
    [ -z "$(ip netns list)" ]
    [ "$(ip -o link show | wc -l)" -eq 1 ]
)
# Bound supervisor execution. timeout owns the direct child; recovery
# deliberately does not assume all descendants belong to its process group.
if timeout -k 5 90 /rea-enrolled-network-session "$(id -u rea-admin)" "$(id -u rea-core)"; then
    recover "$session"
else
    # A failed test remains failed even if resources were recovered.
    if recover; then
        echo REA_ENROLLED_RECOVERY_CLEAN
    else
        echo REA_ENROLLED_RECOVERY_QUARANTINED
    fi
    exit 1
fi
# Inject an abandoned empty namespace pair and prove external cleanup.
(
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    ip netns add rea-driver-client
    ip netns add rea-driver-server
    ip -n rea-driver-client link add rea-client type veth peer name rea-server netns rea-driver-server
    ip -n rea-driver-client link set rea-client up
    ip -n rea-driver-server link set rea-server up
)
recover
echo REA_ENROLLED_RECOVERY_OK
# Crash injection: a separate process acquires the lock, creates a
# disconnected namespace pair, enables both links and is killed.
# The parent observes the child exit before attempting recovery.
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
for attempt in 1 2 3 4 5 6 7 8 9 10; do
    if grep -Fxq ready "$ready"; then break; fi
    if ! kill -0 "$owner" 2>/dev/null; then break; fi
    sleep 1
done
if ! grep -Fxq ready "$ready"; then
    kill -KILL "$owner" 2>/dev/null || :
    wait "$owner" 2>/dev/null || :
    recover || :
    exit 1
fi
kill -KILL "$owner"
if wait "$owner" 2>/dev/null; then exit 1; fi
recover
rm -f -- "$ready"
trap - EXIT
echo REA_ENROLLED_OWNER_CRASH_RECOVERED
[ ! -e /etc/rea-core/network-grants/netreader ]
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]

write_intent() (
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    [ ! -e "$journal" ] && [ ! -L "$journal" ]
    [ -z "$(ip netns list)" ]
    [ "$(ip -o link show | wc -l)" -eq 1 ]
    tmp=$(mktemp "$journal_dir/intent.XXXXXX")
    trap 'rm -f -- "$tmp"' EXIT
    printf 'v1 %s %s netreader %s %s rea-driver-client rea-driver-server\n' \
        "$boot_id" "$1" "$app_uid" "$generation" > "$tmp"
    mv -T -- "$tmp" "$journal"
)
verify_intent() {
    [ -f "$journal" ] && [ ! -L "$journal" ] || return 1
    [ "$(stat -c '%u:%a:%h' "$journal")" = '0:600:1' ] || return 1
    [ "$(wc -l < "$journal")" -eq 1 ] || return 1
    read -r version boot session app uid gen client server extra < "$journal" || return 1
    [ "$version" = v1 ] && [ "$boot" = "$boot_id" ] &&
    [ "$session" = "$1" ] && [ "$app" = netreader ] &&
    [ "$uid" = "$app_uid" ] && [ "$gen" = "$generation" ] &&
    [ "$client" = rea-driver-client ] && [ "$server" = rea-driver-server ] &&
    [ -z "$extra" ]
}
recover() (
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    # Stop connectivity before inspecting or terminating processes.
    for ns in rea-driver-client rea-driver-server; do
        if ip netns list | awk '{print $1}' | grep -Fxq "$ns"; then
            case "$ns" in
                rea-driver-client) link=rea-client ;;
                rea-driver-server) link=rea-server ;;
            esac
            if ip -n "$ns" link show dev "$link" >/dev/null 2>&1; then
                ip -n "$ns" link set "$link" down
            fi
            [ -z "$(ip -n "$ns" -o link show up)" ]
        fi
    done
    # Do not kill numeric PIDs from a stale list: refuse live occupants.
    # The external watchdog must own process-tree termination separately.
    for ns in rea-driver-client rea-driver-server; do
        if ip netns list | awk '{print $1}' | grep -Fxq "$ns"; then
            [ -z "$(ip netns pids "$ns")" ]
            ip netns del "$ns"
        fi
    done
    [ -z "$(ip netns list)" ]
    [ "$(ip -o link show | wc -l)" -eq 1 ]
)
# Bound supervisor execution. timeout owns the direct child; recovery
# deliberately does not assume all descendants belong to its process group.
if timeout -k 5 90 /rea-enrolled-network-session "$(id -u rea-admin)" "$(id -u rea-core)"; then
    recover "$session"
else
    # A failed test remains failed even if resources were recovered.
    if recover; then
        echo REA_ENROLLED_RECOVERY_CLEAN
    else
        echo REA_ENROLLED_RECOVERY_QUARANTINED
    fi
    exit 1
fi
# Inject an abandoned empty namespace pair and prove external cleanup.
(
    exec 9>/run/rea-network-fixture.lock
    flock -n 9
    ip netns add rea-driver-client
    ip netns add rea-driver-server
    ip -n rea-driver-client link add rea-client type veth peer name rea-server netns rea-driver-server
    ip -n rea-driver-client link set rea-client up
    ip -n rea-driver-server link set rea-server up
)
recover
echo REA_ENROLLED_RECOVERY_OK
# Crash injection: a separate process acquires the lock, creates a
# disconnected namespace pair, enables both links and is killed.
# The parent observes the child exit before attempting recovery.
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
for attempt in 1 2 3 4 5 6 7 8 9 10; do
    if grep -Fxq ready "$ready"; then break; fi
    if ! kill -0 "$owner" 2>/dev/null; then break; fi
    sleep 1
done
if ! grep -Fxq ready "$ready"; then
    kill -KILL "$owner" 2>/dev/null || :
    wait "$owner" 2>/dev/null || :
    recover || :
    exit 1
fi
kill -KILL "$owner"
if wait "$owner" 2>/dev/null; then exit 1; fi
recover
rm -f -- "$ready"
trap - EXIT
echo REA_ENROLLED_OWNER_CRASH_RECOVERED
[ ! -e /etc/rea-core/network-grants/netreader ]
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]
