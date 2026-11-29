#!/bin/sh
set -eu
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

[ "$(id -u)" -eq 0 ]
grep -qw 'rea.install=1' /proc/cmdline
grep -Fxq 'ID=rea-mobile' /etc/os-release
[ "$(uname -m)" = aarch64 ]
directory=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
(cd "$directory" && sha256sum -c SHA256SUMS)
if ! id rea-core >/dev/null 2>&1; then
    useradd --system --user-group --no-create-home --home-dir /nonexistent --shell /usr/sbin/nologin rea-core
fi
[ "$(id -u rea-core)" -gt 0 ]
[ "$(id -g rea-core)" = "$(getent group rea-core | cut -d : -f 3)" ]
[ "$(getent passwd rea-core | cut -d : -f 7)" = /usr/sbin/nologin ]
admin_uid=$(id -u rea-admin)
[ "$admin_uid" -gt 0 ]
[ "$admin_uid" != "$(id -u rea-core)" ]

install -d -m 0755 /usr/local/sbin /usr/local/bin /usr/local/share/rea-core /etc/dbus-1/system.d
install -d -m 0755 /etc/rea-core /etc/rea-core/apps /usr/local/lib/rea-apps /usr/local/libexec
install -d -m 0700 /var/lib/rea-retired-apps /etc/rea-core/network-grants
install -m 0755 "$directory/rea-networkctl" /usr/local/sbin/rea-networkctl
install -m 0755 "$directory/rea-appctl" /usr/local/sbin/rea-appctl
install -m 0555 "$directory/rea-app-run" /usr/local/libexec/rea-app-run
install -m 0644 "$directory/rea-app@.service" /etc/systemd/system/rea-app@.service
install -m 0755 "$directory/rea-enroll-app" /usr/local/sbin/rea-enroll-app
install -m 0755 "$directory/rea-core" /usr/local/sbin/rea-core
install -m 0755 "$directory/rea-mobile" /usr/local/bin/rea-mobile
install -m 0644 "$directory/rea-core.service" /etc/systemd/system/rea-core.service
install -m 0644 "$directory/org.realinux.Mobile1.conf" /etc/dbus-1/system.d/org.realinux.Mobile1.conf
install -m 0644 "$directory/config.schema.json" /usr/local/share/rea-core/config.schema.json
printf 'REA_ADMIN_UID=%s\n' "$admin_uid" > /etc/default/rea-core
chmod 0644 /etc/default/rea-core
systemctl --root=/ enable rea-core.service
sed -i 's/^VERSION_ID=.*/VERSION_ID="0.3"/; s/^PRETTY_NAME=.*/PRETTY_NAME="REA Linux Mobile 0.3 (Debian 13 base)"/' /etc/os-release
