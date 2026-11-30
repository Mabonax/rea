# Phase 23.2e.1 — authorization broker contract

The broker is a library contract, not a privileged process yet. It reuses
HostRegistry and the existing exact enrollment/endpoint policy. The
opaque TrustedCaller cannot be constructed from public request fields.
Root, administrator, daemon and invalid UIDs are excluded. Results are
GrantMatches, Denied or Unavailable; none is an activation token.

The existing registry lock is held during registry loading. A match is
an observation only, and cannot authorize a later network operation.
The future executor must revalidate while holding the administrative
lock across the protected operation. No registry permissions are changed.

The test registry exercises exact identity, endpoint, generation, reserved
UIDs and unavailable storage. Production transport must authenticate the
original application directly, not accept forwarded UID assertions.
No new executable, IPC listener, grant writer or kernel operations exist.
Compilation and runtime verification remain pending.
