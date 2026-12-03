# Distinct-UID kernel credential probe

Executed on 2026-12-03 in a disposable Linux 6.18.64 container. Both
UID/GID 65534 and UID/GID 1 produced matching SO_PEERCRED and
SCM_CREDENTIALS tuples including the actual child PID. SO_PASSCRED was
enabled on the listener before connection. The children were launched
with setpriv, cleared supplementary groups and no-new-privs.

Reproduce ONLY inside an isolated disposable test guest/container as root:
python3 mobile/system/integration/broker-multiuid-probe.py

Requires Linux, setpriv and /usr/bin/python3. Fixed UIDs are diagnostic
identities, not REA enrollments. The temporary Unix listener is not a
privileged REA broker; it only exchanges a constant diagnostic message.
No registry, service configuration, external network or user accounts
are changed. This establishes kernel identity separation, not application
authorization or Rust broker correctness. ARM64 guest testing, native Rust
compilation and D-Bus containment remain required.
