#!/bin/sh
# Runs as PID 1 inside the isolated ARM64 bootstrap VM.
set -eu
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
export HOME=/root DEBIAN_FRONTEND=noninteractive
bootstrap_failed() {
    echo REA_BOOTSTRAP_FAILED
    sync
    echo o > /proc/sysrq-trigger
}
trap bootstrap_failed EXIT

mount -t proc proc /proc
mount -t sysfs sysfs /sys
mkdir -p /dev/pts /run
mount -t devpts devpts /dev/pts
mount -t tmpfs tmpfs /run
printf '#!/bin/sh\nexit 101\n' > /usr/sbin/policy-rc.d
chmod 755 /usr/sbin/policy-rc.d
/debootstrap/debootstrap --second-stage
mountpoint -q /proc || mount -t proc proc /proc
rm -f /usr/sbin/policy-rc.d

passwd -l root
useradd -m -U -s /bin/bash rea-admin
useradd -m -U -s /bin/bash rea
usermod -aG sudo rea-admin
chmod 750 /home/rea-admin /home/rea
install -d -m 0755 /etc/rea /var/lib/rea /var/log/journal
install -d -m 0750 -o rea -g rea /var/lib/rea/apps
install -d -m 0700 /var/lib/rea/acceptance
printf 'rea-mobile\n' > /etc/hostname
printf '127.0.0.1 localhost\n127.0.1.1 rea-mobile\n::1 localhost ip6-localhost ip6-loopback\n' > /etc/hosts
rm -f /etc/os-release
cat > /etc/os-release <<'IDENTITY'
NAME="REA Linux Mobile"
PRETTY_NAME="REA Linux Mobile 0.2 (Debian 13 base)"
ID=rea-mobile
ID_LIKE=debian
VERSION_ID="0.2"
VERSION_CODENAME=trixie
IDENTITY
printf '/dev/vda / ext4 defaults 0 1\n' > /etc/fstab
printf 'uninitialized\n' > /etc/machine-id
rm -f /var/lib/dbus/machine-id
ln -s /etc/machine-id /var/lib/dbus/machine-id
install -m 644 /usr/local/share/rea/rea-persistence.service /etc/systemd/system/
install -m 644 /usr/local/share/rea/rea-stop-probe.service /etc/systemd/system/
systemctl --root=/ enable rea-persistence.service
if [ -f /usr/local/share/rea/rea-virtual-phone.service ]; then
    install -D -m 644 /usr/local/share/rea/seatd.conf /etc/systemd/system/seatd.service.d/rea-virtual-phone.conf
    install -d /etc/systemd/system/getty@tty1.service.d
    printf "[Unit]\nConditionKernelCommandLine=!rea.virtual-phone=1\n" > /etc/systemd/system/getty@tty1.service.d/rea-virtual-phone.conf
    install -m 644 /usr/local/share/rea/rea-virtual-phone.service /etc/systemd/system/
    systemctl --root=/ enable rea-virtual-phone.service
    install -m 644 /usr/local/share/rea/rea-shell.service /etc/systemd/system/
    systemctl --root=/ enable rea-shell.service
    install -m 644 /usr/local/share/rea/rea-graphics-acceptance.service /etc/systemd/system/
    systemctl --root=/ enable rea-graphics-acceptance.service
fi
# Replace the interpreter before unlinking the script so its open inode
# cannot prevent a read-only remount of the root filesystem.
trap - EXIT
exec /bin/sh -ec '
    rm -f /usr/local/sbin/rea-bootstrap
    sync
    mount -n -o remount,ro /
    echo REA_BOOTSTRAP_OK
    exec /sbin/poweroff -f
'
