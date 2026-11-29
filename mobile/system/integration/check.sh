#!/bin/sh
set -efu
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
step=init
on_exit() {
    code=$?
    if [ "$code" -ne 0 ]; then
        printf '\nREA_PHASE17_FAILED %s\n' "$step" > /dev/ttyAMA0
        systemctl --no-block poweroff
    fi
}
trap on_exit EXIT

app() { runuser -u rea -- /usr/local/bin/rea-mobile --json "$@"; }
admin() { runuser -u rea-admin -- /usr/local/bin/rea-mobile --json "$@"; }
# Start every marker on a fresh serial line even if getty just wrote a prompt
# or an ANSI probe without a trailing newline.
emit() { printf '\n%s\n' "$*" > /dev/ttyAMA0; }
reject() {
    rejection_pattern=$1
    shift
    if "$@" > /run/rea-phase17-rejection.log 2>&1; then return 1; fi
    if ! grep -qiE "$rejection_pattern" /run/rea-phase17-rejection.log; then
        case "$step" in application-*) cat /run/rea-phase17-rejection.log > /dev/ttyAMA0 ;; esac
        return 1
    fi
}
wait_for_result() {
    attempt=0
    while [ "$attempt" -lt 15 ]; do
        if [ -s "$1" ]; then return 0; fi
        attempt=$((attempt+1))
        sleep 1
    done
    return 1
}
config=/var/lib/rea-core/config.json
expected_file=/var/lib/rea/acceptance/phase17.expected
bus=org.realinux.Mobile1
path=/org/realinux/Mobile1
interface=org.realinux.Mobile1.Core

step=identity
[ "$(cat /proc/1/comm)" = systemd ]
[ "$(uname -m)" = aarch64 ]
[ "$(uname -r)" = 6.12.0 ]
[ "$(findmnt -n -o SOURCE,FSTYPE /)" = '/dev/vda ext4' ]
pid=$(systemctl show -p MainPID --value rea-core.service)
[ "$pid" -gt 0 ]
[ "$(awk '/^Uid:/{print $2}' "/proc/$pid/status")" = "$(id -u rea-core)" ]
grep -Eq '^NoNewPrivs:[[:space:]]+1$' "/proc/$pid/status"
grep -Eq '^Seccomp:[[:space:]]+2$' "/proc/$pid/status"
grep -Eq '^CapEff:[[:space:]]+0+$' "/proc/$pid/status"
[ "$(stat -c '%U:%a' /var/lib/rea-core)" = 'rea-core:700' ]

step=api
info=$(app system info)
memory=$(awk '/^MemTotal:/{print $2}' /proc/meminfo)
capacity=$(stat -f -c '%S %b' / | awk '{printf "%.0f", $1*$2}')
printf '%s\n' "$info" | grep -Fq '"architecture":"aarch64"'
printf '%s\n' "$info" | grep -Fq '"kernel":"6.12.0"'
printf '%s\n' "$info" | grep -Fq '"os":"REA Linux Mobile 0.3 (Debian 13 base)"'
printf '%s\n' "$info" | grep -Fq "\"memory_total_kib\":$memory"
printf '%s\n' "$info" | grep -Fq "\"root_capacity_bytes\":$capacity"
app system health | grep -Fq '"status":"ready"'
app system version | grep -Fq '"version":"0.3.0"'
app service list | grep -Fq '"journal-audit"'
app audit status | grep -Fq '"sink":"journald"'
app config get schema.version | grep -Fq '"value":"1"'
emit REA_PHASE17_SERVICE_OK

step=phase
case " $(cat /proc/cmdline) " in
  *" rea.stage=read "*)
    label=$(cat "$expected_file")
    app config get system.label | grep -Fq "\"value\":\"$label\""
    rm "$expected_file"
    step=application-persistence
    runuser -u rea-app-reader -- rea-mobile --json app status | grep -Fq '"id":"reader"'
    reject AccessDenied runuser -u rea-app-other -- rea-mobile app status
    admin app list | grep -Fq '"status_read":false'
    step=network-grant-persistence
    [ "$(stat -c '%u:%a:%h' /etc/rea-core/network-grants/reader)" = '0:600:1' ]
    read -r uid generation < /etc/rea-core/apps/reader
    grep -Fxq "$uid $generation 10.77.20.2 8443 connect-tcp" /etc/rea-core/network-grants/reader
    [ ! -e /etc/rea-core/network-grants/other ]
    rea-networkctl revoke reader
    [ ! -e /etc/rea-core/network-grants/reader ]
    emit REA_NETWORK_GRANTS_PERSISTED
    step='launcher-reboot'
    [ ! -e /var/lib/rea-app-reader/result ]
    rea-appctl start reader
    wait_for_result /var/lib/rea-app-reader/result
    grep -Fq '"id":"reader"' /var/lib/rea-app-reader/result
    rea-appctl stop reader
    emit REA_LAUNCHER_PERSISTED
    emit REA_APP_PERMISSIONS_PERSISTED
    step=shutdown
    systemctl stop rea-core.service
    step='bus-name-ownership'
    if runuser -u rea -- busctl --system call org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus RequestName su "$bus" 4 > /run/rea-phase17-name.log 2>&1; then
        cat /run/rea-phase17-name.log > /dev/ttyAMA0
        exit 1
    fi
    cat /run/rea-phase17-name.log > /dev/ttyAMA0
    grep -qiE 'AccessDenied|not allowed|rejected|denied|permission' /run/rea-phase17-name.log
    journalctl --sync
    journalctl -b -u rea-core.service -o cat --no-pager | grep -F '"event_id":"service.stopped"' > /dev/ttyAMA0
    emit REA_PHASE17_PERSISTED_AND_STOPPED
    systemctl --no-block poweroff
    exit 0
    ;;
  *" rea.stage=write "*) ;;
  *) exit 1 ;;
esac

step=permissions
# Keep the diagnostic command off the serial TTY. Getty can reset the
# terminal while the command is running and invalidate an open serial FD.
TERM=dumb SYSTEMD_COLORS=0 systemd-analyze security --no-pager rea-core.service \
    > /run/rea-security-diagnostic.log 2>&1
score=$(grep -F 'Overall exposure level' /run/rea-security-diagnostic.log)
emit "$score"
app config get system.label | grep -Fq '"value":"REA Linux Mobile"'
admin config set system.label authorised
before=$(sha256sum "$config")
step=permission-1
reject AccessDenied app config set system.label unauthorised
step=permission-2
reject AccessDenied runuser -u rea -- env "REA_ADMIN_UID=$(id -u rea-admin)" /usr/local/bin/rea-mobile config set system.label spoofed
step=permission-3
reject 'InvalidArgs|signature' runuser -u rea-admin -- busctl --system call "$bus" "$path" "$interface" SetConfig ssu system.label spoof "$(id -u rea-admin)"
step=permission-5
reject NotSupported admin config set ../config.json blocked
step=permission-6
reject AccessDenied admin config set schema.version 2
secret=REA_PHASE17_REJECTED_SENTINEL
long=$(awk -v word="$secret" 'BEGIN {for (i=0;i<30;i++) printf "%s", word}')
step=permission-7
reject InvalidArgs admin config set system.label "$long"
[ "$before" = "$(sha256sum "$config")" ]

step=corrupt-state
cp -p "$config" /run/rea-phase17-known-good
rm "$config"
printf 'test-target\n' > /run/rea-phase17-link-target
ln -s /run/rea-phase17-link-target "$config"
reject IOError admin config set system.label unsafe
[ "$(cat /run/rea-phase17-link-target)" = test-target ]
[ -L "$config" ]
rm "$config"
printf '{"schema_version":99,"label":"corruption"}\n' > "$config"
chown rea-core:rea-core "$config"
chmod 0600 "$config"
bad=$(sha256sum "$config")
app system health | grep -Fq '"status":"degraded"'
reject IOError admin config set system.label blocked
[ "$bad" = "$(sha256sum "$config")" ]
mv /run/rea-phase17-known-good "$config"
[ "$before" = "$(sha256sum "$config")" ]

step=concurrent
admin config set system.label concurrent-a >/run/rea-phase17-a.log &
a=$!
admin config set system.label concurrent-b >/run/rea-phase17-b.log &
b=$!
wait "$a"
wait "$b"
app config get system.label | grep -Eq '"value":"concurrent-[ab]"'

step=restart
systemctl kill --kill-whom=main --signal=KILL rea-core.service
attempt=0
while [ "$attempt" -lt 25 ]; do
    new=$(systemctl show -p MainPID --value rea-core.service)
    if [ "$new" != "$pid" ] && [ "$new" -gt 0 ] && app system health >/dev/null 2>&1; then break; fi
    attempt=$((attempt + 1))
    sleep 1
done
[ "$attempt" -lt 25 ]
app config get system.label | grep -Eq '"value":"concurrent-[ab]"'

step=audit
journalctl --sync
journalctl -b -u rea-core.service -o cat --no-pager > /run/rea-phase17-journal.log
for event in service.started authorization.allowed authorization.rejected config.updated config.failed health.degraded; do
    grep -Fq "\"event_id\":\"$event\"" /run/rea-phase17-journal.log
done
if grep -Fq "$secret" /run/rea-phase17-journal.log; then exit 1; fi
sed -n '/^{"component":"rea-core","event_id":/p' /run/rea-phase17-journal.log | head -40 > /dev/ttyAMA0
emit REA_PHASE17_SECURITY_OK

step=application-enrollment
reject AccessDenied app app list
reject AccessDenied app app grant reader app.status.read
if rea-enroll-app add ../escape; then exit 1; fi
rea-enroll-app add reader
rea-enroll-app add other
step=network-grant-administration
grants=/etc/rea-core/network-grants
[ "$(stat -c '%u:%a' "$grants")" = '0:700' ]
[ -z "$(ls -A "$grants")" ]
if runuser -u rea-app-reader -- rea-networkctl grant reader 10.77.20.2 8443; then exit 1; fi
if rea-networkctl grant absent 10.77.20.2 8443; then exit 1; fi
lock=/etc/rea-core/enrollment.lock
mv -- "$lock" "$lock.test-original"
printf '%s\n' unchanged > /run/rea-phase17-lock-target
ln -s /run/rea-phase17-lock-target "$lock"
if rea-networkctl grant reader 10.77.20.2 8443; then exit 1; fi
[ "$(cat /run/rea-phase17-lock-target)" = unchanged ]
rm -- "$lock" /run/rea-phase17-lock-target
mv -- "$lock.test-original" "$lock"
if rea-networkctl grant reader 10.77.20.255 8443; then exit 1; fi
if rea-networkctl grant reader 10.77.20.2 65536; then exit 1; fi
rea-networkctl grant reader 10.77.20.2 8443
read -r uid generation < /etc/rea-core/apps/reader
grep -Fxq "$uid $generation 10.77.20.2 8443 connect-tcp" "$grants/reader"
[ "$(stat -c '%u:%a:%h' "$grants/reader")" = '0:600:1' ]
if runuser -u rea-app-reader -- test -r "$grants/reader"; then exit 1; fi
rea-networkctl grant reader 10.77.20.3 8444
grep -Fxq "$uid $generation 10.77.20.3 8444 connect-tcp" "$grants/reader"
rea-networkctl grant other 10.77.20.2 8443
rea-networkctl revoke other
rea-networkctl revoke other
[ ! -e "$grants/other" ]
step=application-duplicate
enrollment_before=$(sha256sum /etc/rea-core/apps/reader)
if rea-enroll-app add reader; then exit 1; fi
[ "$enrollment_before" = "$(sha256sum /etc/rea-core/apps/reader)" ]
step=application-default-deny
reject AccessDenied runuser -u rea-app-reader -- rea-mobile app status
step=application-action
reject NotSupported admin app grant reader app.status.write
step=application-grant-reader
admin app grant reader app.status.read
runuser -u rea-app-reader -- rea-mobile --json app status | grep -Fq '"id":"reader"'
step=application-isolation
reject AccessDenied runuser -u rea-app-other -- env REA_APP_ID=reader rea-mobile app status
reject AccessDenied runuser -u rea-app-reader -- rea-mobile app grant other app.status.read
step=application-grant-other
admin app grant other app.status.read
runuser -u rea-app-other -- rea-mobile --json app status | grep -Fq '"id":"other"'
step=application-revoke
admin app revoke other app.status.read
reject AccessDenied runuser -u rea-app-other -- rea-mobile app status
step=application-reenrollment
rea-enroll-app remove reader
[ ! -e "$grants/reader" ]
reject AccessDenied runuser -u rea-app-reader -- rea-mobile app status
rea-enroll-app add reader
reject AccessDenied runuser -u rea-app-reader -- rea-mobile app status
admin app grant reader app.status.read
journalctl --sync
journalctl -b -u rea-core.service -o cat --no-pager |
  grep -E '"event_id":"permission\.(granted|revoked)"' > /dev/ttyAMA0
emit REA_APP_PERMISSIONS_OK
emit REA_NETWORK_GRANTS_OK

step='launcher-install'
install -d -m 0755 /run/rea-launcher-check
cat > /run/rea-launcher-check/program <<'PROGRAM'
#!/bin/sh
set -eu
if [ "$(id -un)" = rea-app-other ]; then
    [ ! -r /var/lib/rea-app-reader/result ]
    [ ! -x /usr/local/lib/rea-apps/reader ]
fi
if rea-mobile --json app status > result.next 2> failure; then
    mv result.next result
else
    grep -Fq AccessDenied failure
    printf 'denied\n' > result
fi
exec sleep 300
PROGRAM
chmod 0755 /run/rea-launcher-check/program
ln -s program /run/rea-launcher-check/link
if rea-appctl install reader /run/rea-launcher-check/link; then exit 1; fi
ln /run/rea-launcher-check/program /run/rea-launcher-check/hardlink
if rea-appctl install reader /run/rea-launcher-check/hardlink; then exit 1; fi
rm /run/rea-launcher-check/hardlink
install -d -m 0777 /run/rea-launcher-check/writable
install -m 0755 /run/rea-launcher-check/program /run/rea-launcher-check/writable/program
if rea-appctl install reader /run/rea-launcher-check/writable/program; then exit 1; fi
install -m 0775 /run/rea-launcher-check/program /run/rea-launcher-check/unsafe-mode
if rea-appctl install reader /run/rea-launcher-check/unsafe-mode; then exit 1; fi
if runuser -u rea -- rea-appctl install reader /run/rea-launcher-check/program; then exit 1; fi
if rea-appctl start reader; then exit 1; fi
rea-appctl install reader /run/rea-launcher-check/program
rea-appctl install other /run/rea-launcher-check/program
step='launcher-isolation'
rea-appctl start reader
wait_for_result /var/lib/rea-app-reader/result
grep -Fq '"id":"reader"' /var/lib/rea-app-reader/result
launcher_pid=$(systemctl show -p MainPID --value rea-app@reader.service)
[ "$launcher_pid" -gt 0 ]
[ "$(awk '/^Uid:/{print $2}' "/proc/$launcher_pid/status")" = "$(id -u rea-app-reader)" ]
grep -Eq '^NoNewPrivs:[[:space:]]+1$' "/proc/$launcher_pid/status"
grep -Eq '^Seccomp:[[:space:]]+2$' "/proc/$launcher_pid/status"
grep -Eq '^CapEff:[[:space:]]+0+$' "/proc/$launcher_pid/status"
[ "$(readlink "/proc/$launcher_pid/ns/net")" != "$(readlink /proc/1/ns/net)" ]
[ "$(stat -c '%U:%a' /var/lib/rea-app-reader)" = 'rea-app-reader:700' ]
step='launcher-hardening'
launcher=rea-app@reader.service
for property in NoNewPrivileges ProtectHome PrivateTmp PrivateDevices PrivateNetwork \
    ProtectKernelTunables ProtectKernelModules ProtectControlGroups RestrictSUIDSGID; do
    [ "$(systemctl show -p "$property" --value "$launcher")" = yes ]
done
[ "$(systemctl show -p ProtectSystem --value "$launcher")" = strict ]
[ "$(systemctl show -p CapabilityBoundingSet --value "$launcher")" = "" ]
[ "$(systemctl show -p AmbientCapabilities --value "$launcher")" = "" ]
[ "$(systemctl show -p RestrictAddressFamilies --value "$launcher")" = AF_UNIX ]
[ "$(systemctl show -p MemoryMax --value "$launcher")" = 67108864 ]
[ "$(systemctl show -p TasksMax --value "$launcher")" = 16 ]
rea-appctl start other
wait_for_result /var/lib/rea-app-other/result
grep -Fxq denied /var/lib/rea-app-other/result
rea-appctl stop other

step='launcher-removal'
generation=$(cut -d ' ' -f 2 /etc/rea-core/apps/reader)
rea-enroll-app remove reader
[ -f "/var/lib/rea-retired-apps/reader-$generation.program" ]
[ -f "/var/lib/rea-retired-apps/reader-$generation.state/result" ]
[ ! -e /var/lib/rea-app-reader ]
if runuser -u rea-app-reader -- test -x /var/lib/rea-retired-apps; then exit 1; fi
if systemctl is-active --quiet rea-app@reader.service; then exit 1; fi
rea-enroll-app add reader
admin app grant reader app.status.read
if rea-appctl start reader; then exit 1; fi
rea-appctl install reader /run/rea-launcher-check/program
rea-networkctl grant reader 10.77.20.2 8443
emit REA_LAUNCHER_OK

step=persist
label="phase17-$(cat /proc/sys/kernel/random/boot_id)"
admin config set system.label "$label"
printf '%s\n' "$label" > "$expected_file"
sync
emit REA_PHASE17_WRITTEN
systemctl --no-block reboot
