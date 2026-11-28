# REA Linux Mobile service threat model

The local administrator, kernel, systemd, system bus, and build inputs form the
trusted base. The system bus attaches the unique sender identity and resolves
its Unix UID. The daemon treats identity claims in message payloads as untrusted.
Application processes, IPC arguments, and persistent configuration bytes cross
trust boundaries. The QEMU guest is a development target.

- Unprivileged callers may read deliberately public host facts. They cannot
  modify service configuration or impersonate the owning service. The system
  bus reserves name ownership to the service account. Mutations independently
  resolve the sender UID through the bus and compare it to the administrator
  UID set by the root-owned installer. Unknown privileged actions are denied.
- A compromised process under the administrator's UID inherits that UID's
  authority. Identity finer than a dedicated application UID, interactive polkit authorization and
  administrator credential lifecycle are future work. Root controls the guest
  and can replace the service, bus policy and journal.
- The daemon has a dedicated account with no capabilities. Its writable
  application state is limited to systemd-managed directories. Sensitive
  operations in later phases require distinct service identities and narrowly
  scoped helpers with their own caller checks.
- Config keys are schema identifiers, not paths. State reads reject symlinks,
  non-regular files and oversized records. A private directory, exclusive
  writer lock and atomic replacement protect normal operation. Corrupt state
  fails closed and is preserved for offline administrator recovery. A process
  already running as the daemon's UID can tamper with its own state.
- Bounded requests, state reads, D-Bus message limits, journald rate limits
  and systemd resource ceilings reduce resource exhaustion. Public calls
  can still consume local bus capacity. The system bus and kernel remain
  shared resources.
- Audit events record fixed action and result identifiers without caller
  payloads or secrets. Ordinary local journald records are readable subject
  to Linux permissions and can be altered by a trusted administrator.
  Systemd manages journal storage, rotation and access. Production key
  storage, application containment and remote audit retention are out of scope.
