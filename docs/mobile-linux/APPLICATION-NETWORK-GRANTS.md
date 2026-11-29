# Phase 21.5 — persistent network permission records

The existing single-writer configuration store now supports a separate
network-grants.json schema version 1. It stores at most one exact TCP
endpoint per application, bound to its ID, UID and enrollment generation.
Records are bounded to 8192 bytes, validated on every read, sorted by
application ID and reject duplicate IDs, invalid grants, unsupported
schemas and unsafe files. Missing records grant nothing. Atomic file
replacement, fsync and interrupted-write recovery reuse the existing
store infrastructure. Existing config and status grants retain their
original bounds and schemas.

The caller must authenticate administrators, reload trusted enrollment
under the shared enrollment lock and coordinate live revocation with the
future supervisor. The registry alone neither revokes live packets nor
authorizes any D-Bus or launcher operation. No new permission API is
exposed. A failed read or write must be treated as denial by consumers.
The new store is not yet wired to the lifecycle manager. Tests cover
persistence, stale enrollment, invalid writes, revocation, interrupted
writes and unsafe files. CI and runtime verification remain pending.
