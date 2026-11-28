# BusyBox 1.36.1 compatibility checkpoint

The pinned source smoke run 46123514145 failed during compilation. Local
Codex diagnosis of its uploaded diagnostic archive reported that the kernel
compiled and BusyBox tc failed because legacy CBQ definitions were absent
from the cross-toolchain headers. TC is not required for the initial initramfs.
Disable CONFIG_TC before configuration resolution and check that it remains
disabled afterwards, while preserving static linking and the required init
applets. The regression test covers enabled, disabled and missing TC input
normalizes conflicting input declarations, and rejects conflicting effective
declarations.

The upstream source revisions are unchanged. This is a scoped prototype
compatibility fix, not a permanent networking policy. For later traffic
management, evaluate current iproute2 or a maintained BusyBox revision.

The pinned Linux 6.12 and BusyBox 1.36.1 sources built on Ubuntu x86-64
with AArch64 GCC 15.2. The resolved BusyBox configuration kept TC disabled,
and ELF inspection confirmed that the binary requires no dynamic interpreter
or shared libraries. QEMU 10.2.1 booted the generated kernel and REA initramfs
and emitted `REA_MOBILE_BOOT_OK` on the serial console.

For a v0.1 development bundle, place
[`boot-qemu.sh`](../../experiments/mobile-linux/boot-qemu.sh) beside the verified
`Image` and `initramfs.cpio.gz`. The launcher opens the guest serial shell with
networking disabled. In the guest, run `/bin/busybox --install -s /bin` to make
applet commands available by name for that boot. The interactive check ran
`uname -a`, `uname -m`, `ls`, `mount`, and read `/etc/os-release` and
`/proc/meminfo`.
