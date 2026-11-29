#!/bin/sh
# Test-only PID 1, installed exclusively into a disposable disk copy.
set -eu
export PATH=/usr/sbin:/usr/bin:/sbin:/bin LC_ALL=C
failed() {
    echo REA_NETWORK_FAILED
    sync
    echo o > /proc/sysrq-trigger
}
trap failed EXIT
mount -t proc proc /proc
grep -qw 'rea.network-fixture=1' /proc/cmdline
grep -Fxq 'ID=rea-mobile' /etc/os-release
mount -t sysfs sysfs /sys
mount -t tmpfs tmpfs /run
mount -t tmpfs tmpfs /tmp
sh /rea-network-fixture
sh /rea-application-network-fixture
sh /rea-enrolled-network-session.sh
trap - EXIT
sync
mount -n -o remount,ro /
exec /sbin/poweroff -f
