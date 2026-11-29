# Phase 22.9 — enrolled identity session acceptance

Adds an ARM64 Rust example exercising the registry-backed supervisor and
fixed-probe session driver with actual guest enrollment records. The
guest wrapper creates accounts using rea-enroll-app and grants access
using rea-networkctl. The executable holds the fixture and enrollment
locks, denies the other identity, starts a fixed probe, removes the
grant under the lock and requires supervisor reconciliation to close
the session. Three markers identify activation, revocation and closure.

This is a standalone test slice, not yet wired into the QEMU build or
serial acceptance gate. It tests lifecycle and credentials, not packet
traffic. The administrative revoke is simulated by deleting the record
under the shared lock. Production launcher and released images remain
unchanged. Compile and runtime verification are pending.
