# Phase 20.3 — network guest acceptance runner

The runner consumes a prepared, trusted ARM64 persistent REA package with
Image, rootfs.ext4 and build-manifest.json matching their SHA-256 digests.
The package must contain iproute2, nftables, Python 3 and their dependencies
from signed Debian sources. The kernel must have the built-in options in
network-kernel.mjs. This module constructs and validates a separate fragment;
it is not yet wired into the source compiler executor. Do not assume the
existing v0.2/v0.3 images have these capabilities.

Prepare a separate derivative locally, never modify the verified packages.
Use the network kernel fragment during a reviewed kernel build and verify
the effective configuration. Update the derivative manifest with exact
artifact hashes and retain dependency provenance.

```sh
node --test mobile/system/integration/network-kernel.test.mjs
node mobile/system/integration/network-boot.mjs --execute /absolute/prepared-package /absolute/evidence
```

The runner verifies input hashes, copies the disk, injects two test scripts
using debugfs, boots with no virtual NIC, captures bounded serial output,
requires an exact fixture success marker followed by poweroff, checks ext4
integrity, and verifies the protected seed and kernel did not change. The
test-only PID 1 does not run the ordinary application launcher or systemd.
The runtime remains unverified until an actual execution succeeds.

CI checks syntax and policy-plan tests only; no prepared guest is distributed
or downloaded automatically. The next task is to build the separate kernel
and signed package derivative and execute the acceptance runner locally.
