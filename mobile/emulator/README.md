# REA Mobile Emulator — experimental foundation

Base: `7ba9d92cea187db80478aef623a6e88022abac33` from `codex/mobile-linux-foundation`. The original TypeScript analysis platform and Rust guest workspace remain unchanged.

## Audit and reuse

- `experiments/mobile-linux/persistent/qemu.mjs`: canonical ARM64 virt/TCG boot arguments, raw ext4 disk, bounded artifact checks, offline default.
- `experiments/mobile-linux/persistent/build.mjs`: source-built Debian guest and build manifest.
- `mobile/system`: Rust guest services and D-Bus client; see `docs/mobile-linux/SERVICE-API.md`.
- `docs/mobile-linux/PHASE-21-VERIFICATION.md`: outstanding network acceptance gate; emulator work does not supersede it.
- No graphical guest shell or emulator manager was identified in the audited mobile tree.

## First launcher

On an unprivileged Linux desktop with Node and QEMU ARM64 plus GTK display support, verify the package hashes against its trusted release manifest first. The launcher does not independently authenticate the package.

    node --test mobile/emulator/launch.test.mjs
    node mobile/emulator/launch.mjs --execute /absolute/verified/package y7-class

The directory must contain Image and rootfs.ext4. The launcher copies both to a temporary private directory, boots offline, adds VirtIO GPU, absolute pointer and keyboard devices and discards the session on exit. A crash or forced termination can leave temporary files. QEMU is not a security sandbox; use only trusted guest artifacts. No physical device access or flashing.

Profiles: compact (1 GiB, 720x1280) and y7-class (3 GiB, 720x1520). Both retain the existing two virtual Cortex-A57 CPUs; the latter is a display/memory approximation, not Snapdragon or Huawei hardware emulation. Actual display modes depend on guest and host drivers.

## Acceptance gates

1. Run argument regression tests and confirm QEMU device options on the target host.
2. Check kernel DRM, VirtIO GPU/input and evdev support; build a separate graphical guest derivative with verified package provenance.
3. Boot a Wayland compositor and minimal REA shell; capture actual guest screenshots and input evidence. The current launcher alone does not supply a graphical guest.
4. Introduce an independent host manager (Rust candidate), QMP over private Unix sockets, explicit lifecycle and bounded logs.
5. Add persistent per-device images, snapshots, recovery and multiple instances without sharing writable disks.
6. Add separately authorized isolated virtual networking and simulated sensors; preserve default offline behavior and guest security policy.
7. Add x86-64/KVM fast mode only after a distinct compatible kernel and userspace build exists.

Status: source scaffold only; graphical boot, UI, actual touch gestures and runtime tests require verification. Never report physical-device compatibility from virtual testing.
