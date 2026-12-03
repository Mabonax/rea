#!/bin/sh
# Read-only runtime inspection of an already running disposable guest service.
set -eu
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
unit=rea-networkd.service
fail() { printf '%s\n' "FAIL: $*" >&2; exit 1; }
property() { systemctl show --property="$1" --value "$unit"; }
expect() { [ "$(property "$1")" = "$2" ] || fail "$1 expected $2"; }
[ "$(id -u)" = 0 ] || fail 'requires guest root for proc inspection'
[ "$(cat /proc/1/comm)" = systemd ] || fail 'requires systemd PID 1'
[ "$(uname -m)" = aarch64 ] || fail 'requires ARM64 guest'
grep -qw 'rea.install=1' /proc/cmdline || fail 'requires explicit REA guest boot flag'
grep -qx 'ID=rea-mobile' /etc/os-release || fail 'requires REA guest'
systemctl is-active --quiet "$unit" || fail 'service must already be running'
pid=$(property MainPID)
case "$pid" in ''|*[!0-9]*) fail 'invalid MainPID';; esac
[ "$pid" -gt 1 ] || fail 'invalid MainPID'
uid=$(id -u rea-networkd)
gid=$(id -g rea-networkd)
[ "$uid" -ne 0 ] || fail 'daemon account is root'
status=/proc/$pid/status
expect User rea-networkd
expect Group rea-networkd
expect Type dbus
expect BusName org.realinux.Mobile1.Network
for key in NoNewPrivileges ProtectHome PrivateTmp PrivateDevices PrivateNetwork ProtectKernelTunables ProtectKernelModules ProtectControlGroups RestrictSUIDSGID; do
    expect "$key" yes
done
expect ProtectSystem strict
expect CapabilityBoundingSet ''
expect AmbientCapabilities ''
expect RestrictAddressFamilies AF_UNIX
expect MemoryMax 134217728
expect TasksMax 32
awk -v uid="$uid" -v gid="$gid" '
    /^Uid:/ { u=($2==uid && $3==uid && $4==uid && $5==uid) }
    /^Gid:/ { g=($2==gid && $3==gid && $4==gid && $5==gid) }
    END { exit !(u && g) }
' "$status" || fail 'process identity mismatch'
for key in CapInh CapPrm CapEff CapBnd CapAmb; do
    grep -Eq "^$key:[[:space:]]+0+$" "$status" || fail "$key not empty"
done
grep -Eq '^NoNewPrivs:[[:space:]]+1$' "$status" || fail 'NoNewPrivs missing'
grep -Eq '^Seccomp:[[:space:]]+2$' "$status" || fail 'seccomp filter missing'
[ "$(readlink "/proc/$pid/ns/net")" != "$(readlink /proc/1/ns/net)" ] || fail 'network namespace shared'
[ "$(readlink "/proc/$pid/ns/mnt")" != "$(readlink /proc/1/ns/mnt)" ] || fail 'mount namespace shared'
cg=$(property ControlGroup)
case "$cg" in /system.slice/rea-networkd.service) ;; *) fail 'unexpected control group';; esac
[ "$(cat "/sys/fs/cgroup$cg/memory.max")" = 134217728 ] || fail 'memory limit not effective'
[ "$(cat "/sys/fs/cgroup$cg/pids.max")" = 32 ] || fail 'task limit not effective'
grep -Fxq "$pid" "/sys/fs/cgroup$cg/cgroup.procs" || fail 'daemon not in service cgroup'
[ "$(stat -c '%u:%a' /etc/rea-core/network-grants)" = '0:700' ] || fail 'unsafe grant directory'
[ "$(stat -c '%u:%a:%h' /etc/rea-core/enrollment.lock)" = '0:600:1' ] || fail 'unsafe enrollment lock'
[ "$(property MainPID)" = "$pid" ] || fail 'daemon changed during inspection'
systemctl is-active --quiet "$unit" || fail 'daemon stopped during inspection'
printf '%s\n' REA_NETWORKD_CONTAINMENT_INSPECTION_OK
