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
/rea-enrolled-network-session "$(id -u rea-admin)" "$(id -u rea-core)"
[ ! -e /etc/rea-core/network-grants/netreader ]
[ -z "$(ip netns list)" ]
[ "$(ip -o link show | wc -l)" -eq 1 ]
