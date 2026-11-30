# Phase 23.2d — application-scoped offline status

GetMyNetworkStatus takes no identity argument. It resolves the unique
D-Bus sender's Unix UID, rejects root, admin, daemon and unknown identities,
and loads the public root-owned enrollment registry to find only that UID.
It returns (application ID, "grant_unavailable", false). The final boolean
is effective network activation availability, not a grant decision.
The bus policy permits this single method to ordinary local clients;
the method denies unenrolled callers. Administrator methods stay restricted.

The registry observation is not locked and may race enrollment changes.
It is only informational and never authorizes sessions. The existing
root-only grant directory and enrollment lock retain their permissions.
The unprivileged network daemon has no privileged broker yet; actual
grant inspection and authorization require a separate trusted design.
Do not widen grant permissions to make IPC work. No session activation,
production networking or automatic installation is enabled.
Compilation and real system-bus acceptance remain pending.
