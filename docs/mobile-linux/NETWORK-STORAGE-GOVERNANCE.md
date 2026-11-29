# Phase 22.21 — device-aware storage governance fixture

The offline guest resolves its ext4 root block device by major/minor
and enables the cgroup v2 io controller. A fresh journal-bound group
configures read and write limits of 1 MiB/s on that specific device,
checks io.max readback, and performs bounded 4 MiB direct writes and
reads of a temporary file on the disposable disk. io.stat must account
for at least 4 MiB in each direction. The host parser preserves both
byte counter deltas and requires REA_ENROLLED_IO_ACCOUNTING_OK.

This verifies configuration and accounting, not measured bandwidth
throttling accuracy. It requires the root filesystem's block device to
be the accounting device; stacked or partitioned layouts may require
additional mapping. No host disk or physical phone is targeted.
Kernel build, shell syntax, Node and ARM64 runtime tests remain pending.
