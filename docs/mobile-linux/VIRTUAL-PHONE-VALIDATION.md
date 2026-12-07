# VP-05.5 validation checkpoint

At source commit 33fac0e5144b0ced947d8161bd70f1c14f84df00, the four
integrated classifier tests passed using manually copied committed source
in a temporary directory under Node 22.16.0. Two new capture observer
tests also passed using the copied capture module. No full checkout or
ARM64 guest execution was performed. qemu-system-aarch64 is absent in
the validation environment.

## Linux host procedure

Use a clean checkout of the virtual prototype branch. Run host tests:

    node --test experiments/mobile-linux/virtual-phone/*.test.mjs
    (cd experiments/mobile-linux/virtual-phone && python3 -m unittest discover -v)
    python3 -m compileall -q experiments/mobile-linux/virtual-phone

Resolve any failures before building. Follow VIRTUAL-PHONE-WAYLAND.md
for the pinned graphics kernel and signed Debian virtual-phone rootfs
build. Use matching Image, effective.config and rootfs.ext4 from that
build in BUNDLE. Do not reuse a baseline image.

    mkdir -p "$HOME/rea-graphics-evidence"
    node experiments/mobile-linux/virtual-phone/verify.mjs BUNDLE "$HOME/rea-graphics-evidence" gtk

Require report.json status graphical_kernel_input_verified, unchanged
base disk hash, screenshot and serial log. This verifies compositor and
kernel input, not shell UI. Inspect the screenshot visually.

Then launch the same bundle interactively:

    node experiments/mobile-linux/virtual-phone/launch.mjs BUNDLE gtk

Manually check the home screen, clock, files, settings counters, recent
views, contrast toggle, back/home navigation, terminal launch, typing
whoami and uname -m, exit and return to shell. Capture actual screenshots
and record failures, package versions and the exact source commit.
Do not claim prototype release until both gates pass. No physical
phone flashing is required.

## Reuse a verified local bundle

Generate a checksum list once after the graphical acceptance run:

```sh
(cd BUNDLE && sha256sum Image effective.config rootfs.ext4 > artifact-sha256.txt)
```

From the repository, start the verified bundle with:

```sh
scripts/launch-rea-virtual-phone.sh BUNDLE gtk
```

The wrapper checks the bundle checksums and delegates to the offline launcher,
which uses a disposable disk snapshot. Use `sdl` if the host requires SDL.

The Debian trixie profile uses the real providers for the virtual GTK
introspection dependencies and the D-Bus session bus. Weston receives the
guest GPU and input device descriptors through seatd, whose socket is scoped
to the existing `rea` group in graphical boots. Weston and the GTK shell
run as `rea`. The head timing sets the physical scanout to 720 × 1280.

Weston 14 announces pointer capability on its first motion event. The
acceptance runner sends a motion-only probe, checks the compositor's advertised
capabilities, then runs the independent evdev delivery check using new tablet
and keyboard events. QMP captures the acceptance frame. The interactive shell is checked
separately at its portrait resolution. The launcher
gives QEMU a private directory for its disposable disk snapshot.
