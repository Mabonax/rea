# Phase 21.6 — supervisor orchestration boundary

The Rust supervisor drives the lifecycle through a typed backend contract.
It reloads trusted authorization before every activation operation and
before reporting Running. Failed reads or changed grants enter cleanup.
Explicit revocation before activation prevents startup. A failed normal
isolation or cleanup enters quarantine and attempts independent emergency
disconnect and process stop, recording both outcomes separately.

The backend must be bound to one immutable session identity and own the
trusted registry and verified kernel/process operations. The caller must
serialize operations under the enrollment/session lock. All backend calls
must be bounded and idempotent, including cleanup when setup was partial
or never started. Quarantine is sticky in memory; the future recovery
service must persist it and retry emergency operations independently.
Reconcile is synchronous, not continuous monitoring. No Linux backend,
service, D-Bus interface or production permission is enabled here.
Mock tests cover ordering, authorization loss, emergency failure and
pre-start cancellation. CI has not yet verified this commit.
