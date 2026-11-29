# Phase 20.4 — automatic network fixture build

The separate qemu-arm64-virt-network-fixture target shares persistent
kernel requirements and adds built-in veth, nftables and conntrack.
The executor uses the normal configuration validation path. The signed
Debian bootstrap accepts a network-fixture profile adding nftables and
Python 3. The default package list and previous targets are unchanged.

The CI workflow builds the fixed Linux 6.12 Git object, creates a separate
2 GiB ext4 guest, performs existing persistence verification, and invokes
the network acceptance runner. QEMU has no NIC. Host downloads are required;
upstream commit signature and immutable Debian package versions are not
independently pinned. Archive digest is locally derived. CI retains reports
and logs rather than disk images. The Phase 20 runtime passed in [run 46184455396](https://github.com/Mabonax/rea/actions/runs/46184455396).
The Phase 21 extension adds synthetic UID enforcement and stale-generation
denial to the guest acceptance gate.

Local invocation uses the same network-build.mjs command as CI with absolute
paths to a pinned source input, matching source archive/tree, Debian keyring
and output parent. The workspace must have sufficient free disk and RAM.
