# Phase 22.17 — disposable cgroup v2 containment

The offline guest mounts cgroup v2 and creates a dedicated root-owned
fixture subtree. The journal binds the exact session group. The
supervisor launcher enters the group before exec, so descendants inherit
membership. Recovery isolates namespace links first, then uses cgroup.kill
and waits for populated 0 before removing the group. It never sends
signals to PIDs obtained from an untrusted or stale process list.

An independent launcher-and-child fixture requires at least two group
members before recovery and verifies group removal. The gate adds
REA_ENROLLED_CGROUP_OK. No production delegation, resource limits,
persistent reboot recovery, or real supervisor crash test is provided.
Kernel configuration support, shell syntax, compilation and runtime
verification are still required. The guest must have an unmounted
cgroup v2 hierarchy at /sys/fs/cgroup.
