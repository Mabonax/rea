#!/bin/sh
set -eu
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
grep -qw 'rea.virtual-phone=1' /proc/cmdline || exit 1
grep -qw 'rea.graphics-accept=1' /proc/cmdline || exit 1
grep -qx 'ID=rea-mobile' /etc/os-release || exit 1
[ "$(uname -m)" = aarch64 ] || exit 1
emit() { printf '\n%s\n' "$1" > /dev/ttyAMA0; }
step=drm
finish() {
    code=$?
    trap - EXIT
    if [ "$code" -ne 0 ]; then
        emit "REA_GRAPHICS_FAILED $step"
        journalctl -b -u rea-virtual-phone.service --no-pager -n 60 > /dev/ttyAMA0 || :
    fi
    systemctl --no-block poweroff
    exit "$code"
}
trap finish EXIT
attempt=0
while [ "$attempt" -lt 60 ]; do
    if [ -c /dev/dri/card0 ] && [ -S /run/rea-virtual-phone/wayland-0 ]; then break; fi
    attempt=$((attempt+1))
    sleep 1
done
[ "$attempt" -lt 60 ]
connected=no
for status in /sys/class/drm/card*-*/status; do
    if [ -f "$status" ] && [ "$(cat "$status")" = connected ]; then connected=yes; fi
done
[ "$connected" = yes ]
emit REA_GRAPHICS_DRM_OK
step=wayland
systemctl is-active --quiet rea-virtual-phone.service
pid=$(systemctl show -p MainPID --value rea-virtual-phone.service)
[ "$pid" -gt 1 ]
[ "$(awk '/^Uid:/{print $2}' "/proc/$pid/status")" = "$(id -u rea)" ]
timeout 10 runuser -u rea -- env XDG_RUNTIME_DIR=/run/rea-virtual-phone WAYLAND_DISPLAY=wayland-0 wayland-info > /run/rea-wayland-info
grep -Fq "'wl_compositor'" /run/rea-wayland-info
grep -Fq "'wl_output'" /run/rea-wayland-info
grep -Fq "'wl_seat'" /run/rea-wayland-info
emit REA_GRAPHICS_WAYLAND_OK
step=input
# Weston 14 publishes pointer capability on the first motion event.
if grep -qw "rea.graphics-input=1" /proc/cmdline; then
    emit REA_GRAPHICS_POINTER_PROBE
    for attempt in $(seq 1 15); do
        timeout 3 runuser -u rea -- env XDG_RUNTIME_DIR=/run/rea-virtual-phone WAYLAND_DISPLAY=wayland-0 wayland-info > /run/rea-wayland-info
        if grep -Eq 'capabilities:.*pointer' /run/rea-wayland-info; then break; fi
        sleep 1
    done
fi
grep -Eq 'capabilities:.*pointer' /run/rea-wayland-info
grep -Eq 'capabilities:.*keyboard' /run/rea-wayland-info
emit REA_GRAPHICS_INPUT_ADVERTISED
if grep -qw "rea.graphics-input=1" /proc/cmdline; then
    step=evdev
    python3 /usr/local/libexec/rea-input-probe.py > /dev/ttyAMA0
fi
step=stop
systemctl stop rea-virtual-phone.service
! systemctl is-active --quiet rea-virtual-phone.service
emit REA_GRAPHICS_STOPPED
