#!/bin/sh
set -ef
export LC_ALL=C

for argument in $(cat /proc/cmdline); do
    case "$argument" in
        rea.token=*) token=${argument#rea.token=} ;;
        rea.kernel=*) expected_kernel=${argument#rea.kernel=} ;;
        rea.phase=*) phase=${argument#rea.phase=} ;;
    esac
done
validate_token() {
    [ "${#1}" -eq 32 ]
    case "$1" in
        *[!0-9a-f]*) return 1 ;;
    esac
}
validate_token "${token:?}"
[ "$(uname -m)" = aarch64 ]
[ "$(uname -r)" = "${expected_kernel:?}" ]
[ "$(cat /proc/1/comm)" = systemd ]
[ "$(findmnt -n -o SOURCE,FSTYPE /)" = '/dev/vda ext4' ]
[ "$(stat -fc %T /sys/fs/cgroup)" = cgroup2fs ]
validate_token "$(cat /etc/machine-id)"
[ -d /var/log/journal/"$(cat /etc/machine-id)" ]
[ "$(hostname)" = rea-mobile ]
systemctl is-active --quiet dbus.service
systemctl is-active --quiet systemd-journald.service
systemctl is-active --quiet systemd-udevd.service
udevadm settle --timeout=20
systemctl is-active --quiet dev-ttyAMA0.device
[ "$(systemctl show -p Result --value systemd-modules-load.service)" = success ]
modprobe --dry-run --quiet configfs
busctl --system status org.freedesktop.systemd1 >/dev/null
logger -t rea-acceptance "journal-$token"
journalctl --sync
journalctl -b -t rea-acceptance --no-pager -o cat | grep -Fx "journal-$token"
[ "$(stat -c '%U:%G:%a' /var/lib/rea/apps)" = 'rea:rea:750' ]
[ "$(stat -c '%U:%G:%a' /var/lib/rea/acceptance)" = 'root:root:700' ]
for account in root rea-admin rea; do
    passwd -S "$account" | grep -Eq "^${account} L "
done
id -nG rea-admin | tr ' ' '\n' | grep -Fx sudo
if id -nG rea | tr ' ' '\n' | grep -Fxq sudo; then
    exit 1
fi
printf 'REA_SYSTEM_OK %s %s\n' "$token" "$expected_kernel" > /dev/ttyAMA0
file="/var/lib/rea/acceptance/$token"
case "${phase:?}" in
    write)
        [ ! -e "$file" ]
        (umask 077; printf '%s\n' "$token" > "$file")
        sync
        printf 'REA_PERSISTENCE_WRITTEN %s\n' "$token" > /dev/ttyAMA0
        systemctl --no-block reboot
        ;;
    read)
        [ "$(cat "$file")" = "$token" ]
        rm "$file"
        sync
        [ ! -e "$file" ]
        printf 'REA_PERSISTENCE_OK %s\n' "$token" > /dev/ttyAMA0
        systemctl --no-block poweroff
        ;;
    *) exit 1 ;;
esac
