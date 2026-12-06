# Virtual phone milestone 1

Separate branch from the network foundation. The launcher reuses the persistent
ARM64 QEMU boot arguments and adds a VirtIO GPU, absolute pointer and keyboard.
It keeps the serial console and networking disabled. The disk is opened using
QEMU's temporary snapshot mode; guest changes are intentionally discarded.

Prerequisites: Node.js, QEMU with ARM64 virt and GTK or SDL display support,
and a trusted bundle containing Image, rootfs.ext4 and effective.config.
The graphics requirements exported by launch.mjs must be merged into the
kernel configuration and verified after olddefconfig. This change does not
yet integrate those requirements into the pinned build pipeline.

    node --test experiments/mobile-linux/virtual-phone/launch.test.mjs
    node experiments/mobile-linux/virtual-phone/launch.mjs /absolute/bundle gtk

SDL is an alternative where GTK is unavailable. No physical phone is involved.
The existing disk may boot only to a serial console until graphical guest
userspace is installed. Next: integrate the graphics kernel fragment, build
a dedicated guest image, add a Wayland compositor and mobile shell, and
capture a real graphical boot and pointer/keyboard acceptance evidence.
QEMU and Rust are unavailable in the current environment; no graphical boot
has been observed. The snapshot behavior requires real QEMU validation.
