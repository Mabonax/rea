# Network daemon containment inspection

The read-only script checks the staged service after it has been explicitly
provisioned and started in a disposable ARM64 REA guest. It refuses root on
ordinary host systems by requiring systemd PID 1, aarch64, REA os-release
and the rea.install=1 boot flag. It performs no installation or activation.

Run inside the guest:

    sh check-networkd-containment.sh

The success marker is REA_NETWORKD_CONTAINMENT_INSPECTION_OK. The check
inspects effective unit properties, all four process UIDs/GIDs, capability
sets, seccomp, no-new-privileges, mount and network namespace separation,
cgroup memory/task limits and protected registry permissions. It is not a
proof that every syscall or write is denied. Active socket creation and
filesystem write probes inside an equivalently sandboxed disposable service,
actual D-Bus calls, account provisioning and shutdown acceptance remain
required. This script is not wired into existing guest boot pipelines.
The current container does not run systemd PID 1, and lacks cargo/rustc;
actual runtime acceptance has not been performed.
