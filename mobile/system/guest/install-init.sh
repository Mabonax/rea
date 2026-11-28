#!/bin/sh
# Temporary PID 1 for isolated installation into a disposable ARM64 VM disk.
set -eu
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
mount -t proc proc /proc
mount -t sysfs sysfs /sys
mount -t tmpfs -o size=64m tmpfs /run
mkdir /run/rea-install
tar --extract --file=/rea-phase17.tar --directory=/run/rea-install --no-same-owner
sh /run/rea-install/install.sh
# A second run validates the guest installer's repeatability.
sh /run/rea-install/install.sh
exec /bin/sh -ec '
    rm /rea-phase17.tar /rea-phase17-init
    sync
    mount -n -o remount,ro /
    echo REA_PHASE17_INSTALL_OK
    exec /sbin/poweroff -f
'
