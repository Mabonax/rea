# VP-03: experimental Weston guest

The opt-in virtual-phone bootstrap profile includes Weston, Mesa, PAM/logind,
libinput and fonts from the existing signed Debian archive. The persistent
builder requires at least 4096 MiB for this profile. It installs a dedicated
unit and configuration during guest bootstrap; the unit only starts when
rea.virtual-phone=1 is supplied by the graphical launcher. The baseline
profile is unchanged.

Build the graphics kernel first using the pinned planner, then use:

    node experiments/mobile-linux/persistent/build.mjs --execute OUTPUT_ROOT IMAGE KERNEL_OUTPUT KERNEL_RELEASE IMAGE_SHA256 DEBIAN_KEYRING 4096 https://deb.debian.org/debian virtual-phone

Copy the resulting rootfs.ext4 and matching Image/effective.config into a
trusted bundle and launch using virtual-phone/launch.mjs. The first session
uses the existing nonroot rea account and software rendering. It is a
deliberately unlocked offline development desktop, not a secure mobile login
or the REA shell. Do not put sensitive data into it. The requested portrait
mode depends on the actual DRM connector and available modes.

The existing persistence acceptance runs without the graphical boot flag.
It is not evidence of Wayland success. Real ARM64 boot, logind seat/VT access,
Weston command-line compatibility, DRM connector naming, graphical output,
pointer/keyboard and clean shutdown remain unverified. No graphical acceptance
marker is emitted by this change. No production network or physical device
is involved.
