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
if /rea-enrolled-network-session "$(id -u rea-admin)" "$(id -u rea-core)"; then
    recover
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
[ ! -e /etc/rea-core/network-grants/netreader ]
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]
