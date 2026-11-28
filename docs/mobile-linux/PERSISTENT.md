# Persistent ARM64 development target

The persistent target is `qemu-arm64-virt-persistent`. The existing
`qemu-arm64-virt` BusyBox boot remains the recovery and diagnostic environment.

## Kernel

Use the existing kernel executor with a schema-version-1 input. Set `target`
to `qemu-arm64-virt-persistent`, `virtio_extras` to `false`, and supply the
pinned Linux kernel revision, archive digest and job count. The persistent
target does not take a BusyBox pin. The executor runs ARM64 defconfig,
merges the target fragment, resolves Kconfig, and refuses a kernel build if
any mandatory option resolves away from built-in support.

The storage path requires built-in VirtIO MMIO, VirtIO block, ext4 and an
auto-mounted devtmpfs. Proc, sysfs, tmpfs, PTYs, Unix sockets, cgroups, namespaces,
file handles, event and timer descriptors, inotify, seccomp, and BPF support
cover the systemd userspace. Networking builds in IPv4, IPv6, packet sockets,
netfilter, and VirtIO net. The direct root path is `/dev/vda` and needs no initramfs.

## Debian root image

Debian 13 (trixie) provides a supported ARM64 release, APT, systemd and D-Bus.
The host needs debootstrap with `--force-check-sig`, the Debian archive
keyring, fakeroot, e2fsprogs, kmod, Node.js and QEMU system AArch64. The first
bootstrap stage verifies signed Debian archive metadata and package hashes.
The second stage runs inside an ARM64 QEMU VM with the source-built kernel.
The builder does not mount the image on the host or use host binfmt.

```sh
node experiments/mobile-linux/persistent/build.mjs --execute \
  /absolute/output-parent /absolute/Image /absolute/kernel-output 6.12.0 IMAGE_SHA256 \
  /absolute/debian-archive-keyring.pgp 1024
```

The parent must exist. Each build creates a dedicated run directory. Capacity
is bounded from 768 through 8192 MiB. A new sparse regular file is formatted
as ext4, checked with read-only e2fsck, and fingerprinted. The default mirror
tracks trixie. To pin the package set, pass a reviewed
`https://snapshot.debian.org/archive/debian/YYYYMMDDThhmmssZ` mirror as the
last argument. Signature checks remain mandatory. The build records the signed
Release file, package archive names and digests, installed dpkg status, disk
digest, kernel release and kernel digest. Archive files remain in the isolated
foreign stage. Exact disk bytes also depend on filesystem UUIDs and timestamps.

Bootstrap packages scope the environment to systemd, D-Bus, APT, sudo, CA
certificates, udev, kmod and iproute2. The kernel output supplies built-in module
metadata so kmod can resolve built-in features. The prototype ships no
loadable modules. The guest hostname is `rea-mobile`. Systemd
generates the machine ID on normal first boot. No host keys or passwords are
embedded. The init system maintains logs under `/var/log/journal`.

## Boot and local account provisioning

Keep `boot-persistent.sh` and `qemu.mjs` beside the source-built `Image` and
`rootfs.ext4`. Run `./boot-persistent.sh` for a serial console, with 1024 MiB
RAM and networking disabled. The raw disk is writable and its hash changes
during use. Start from a copy to retain a pristine seed and its checksums.

Root, `rea-admin` and `rea` have locked passwords on the seed. Only
`rea-admin` belongs to sudo. The `rea` account owns `/var/lib/rea/apps`.
Configuration lives under `/etc/rea` and root-controlled state under
`/var/lib/rea`. There is no SSH server. A trusted image owner can provision
unique credentials in an offline serial session:

1. Boot a working disk copy with `./boot-persistent.sh 1024 provision`. This
   explicitly grants an owner shell via the kernel command line.
2. Run `mount -t proc proc /proc`, then set distinct local passwords with
   `passwd rea-admin` and, if needed, `passwd rea`. If the utility needs a
   controlling terminal, enter a child shell using
   `setsid --wait --ctty /bin/sh </dev/ttyAMA0 >/dev/ttyAMA0 2>&1`.
3. Run `sync`, `mount -o remount,ro /`, and `/sbin/poweroff -f`.
   Start the ordinary profile and sign in through the serial console.

Maintenance and test modes are for trusted owners of the VM artifacts.
The acceptance unit runs only with the explicit test kernel parameter.
The verifier boots a disposable copy, writes a unique marker, waits for a
systemd reboot and the first QEMU process to exit, restarts the copy, checks
and removes the marker, and waits for a systemd poweroff. Each phase checks
ARM64, release, PID 1, ext4, cgroup v2, D-Bus, journald, machine identity and
account boundaries. The two serial logs and structured report are retained.

## Network and service development

`./boot-persistent.sh 1024 restricted` attaches a VirtIO NIC on QEMU's
restricted user network with no host forwarding. It is intended for local
interface and route experiments. Use guest `ip link` and `ip route` to
inspect it and provision addressing explicitly. DNS, firewall and WireGuard
integration remain future test profiles. The default and maintenance profiles
have no NIC.

Rust applications can cross-compile for `aarch64-unknown-linux-gnu` with
`aarch64-linux-gnu-gcc` and a compatible ARM64 glibc sysroot. Build against a
sysroot no newer than the Debian guest's runtime and verify ELF interpreter
and shared-library requirements. Define each systemd service with a dedicated
non-root account, bounded writable state directories and a least-privilege
D-Bus policy. Prefer a private socket or authenticated D-Bus method for
privileged operations, and send stdout and stderr to journald. A Rust service
is unnecessary for the kernel, systemd, and persistence acceptance milestone.
