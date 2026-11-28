# Phase 20.1 — network policy contract

The initial network permission is an exact TCP destination and port bound to
the full application enrollment (ID, UID and generation). The policy evaluator
requires a verified UID and the current enrollment. Its first target is a
dedicated isolated test subnet 10.77.20.0/24, excluding .0, .1 and .255.
This address range is a design choice for a future disposable fixture, not
an assertion that the subnet is currently isolated or collision-free.

The Rust contract is deliberately not wired into D-Bus, persistence, the
launcher or a privileged networking helper. The existing offline systemd
profile is unchanged. No network grant is exposed to applications, and no
traffic is enabled. UDP, IPv6, DNS, listening, VPN and public Internet access
are out of scope. A policy result is not proof of kernel enforcement.

Next: build a separate disposable network namespace fixture, install
default-drop rules before enabling links, and verify exact endpoint access,
cross-app isolation, revocation of established flows and cleanup in ARM64
QEMU. Reserve the test subnet only after checking for conflicts. Do not
enable a network grant in production until enforcement is verified.
