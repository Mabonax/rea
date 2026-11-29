# Phase 23.1 native network daemon

`rea-networkd` is an offline service foundation for REA Mobile Linux. It is a
native Rust workspace member with the existing pinned toolchain. It adds no init
unit, privileged helper, public IPC socket, packet forwarding or host network
configuration. The release backend refuses every activation operation.

## Run it

```sh
rea-networkd --version
rea-networkd --check-config
rea-networkd --check-config --config ./networkd.json
rea-networkd --offline
```

`--offline` blocks while waiting for SIGINT or SIGTERM.
Use an unprivileged account. The configuration loader opens regular files
with final-component symlink protection. It accepts schema 1 JSON up to 4 KiB and
rejects unknown fields, duplicate fields, invalid bounds and production mode.

| Configuration key                  | Default |
| ---------------------------------- | ------- |
| `schema_version`                   | 1       |
| `production_networking_enabled`    | false   |
| `maximum_sessions`                 | 16      |
| `maximum_sessions_per_application` | 2       |
| `authorization_recheck_ms`         | 1000    |
| `activation_timeout_ms`            | 5000    |
| `shutdown_timeout_ms`              | 10000   |
| `recovery_timeout_ms`              | 5000    |
| `telemetry_enabled`                | true    |
| `audit_enabled`                    | true    |

The overall capacity range is 1–64. Per-application capacity is at least one
and at most the overall capacity. Timing intervals accept 10–60,000 ms.
Timeouts are cooperative deadlines for trusted synchronous drivers. The offline
executable never schedules session work because it accepts no external requests.

## Ownership, policy and lifecycle

The service serializes calls. It validates configuration and runs its
startup recovery contract before entering `ReadyOffline`. An initialization
failure leads to `Failed` or `Quarantined`. Shutdown first stops admission,
then asks each owned supervisor to revoke or retry emergency isolation.
Unresolved ownership remains in quarantine and consumes capacity.

A session has a boot identifier, a per-instance random identifier and monotonic
sequence, creation time, a snapshot of the enrollment-bound permission, a
resource policy reference, one backend supervisor and structured failure
information. The registry orders lookups by session ID. Exact duplicates and
requests from a new enrollment generation with unresolved prior ownership are
rejected. Verified closure removes ownership. Quarantine preserves ownership,
even after independent link isolation and process-stop checks succeed.

The crate reuses `rea-policy` for enrollment, grants, endpoint/action checks,
firewall rule compilation, lifecycle transitions and emergency outcomes.
Request validation and admission precede the Phase 22 supervisor. That
supervisor remains the authority on preparation, firewall installation,
activation, revocation, cleanup and quarantine. Its registry lookup repeats
before each activation step. A trusted integration can drive scheduled
rechecks using `recheck_due`.

The host registry adapter reads the fixed enrollment and grant stores under
the root-owned enrollment lock. It refuses unsafe metadata or lock contention,
and compares the request with the current record and opaque trusted caller UID.
A request contains no UID field. Phase 23.1 provides no public constructor for a
trusted caller identity and the executable leaves the host registry dormant.
The test-only backend records operations, injects deterministic faults and
models resource ownership, independent isolation and process termination.
It is absent from release builds.

## Recovery and observability

Startup discovery and reconciliation use a boot-scoped recovery interface.
The release implementation owns no kernel state or persistent records.
The test implementation covers permission loss, partial preparation, policy
or cleanup failure, supervisor loss and repeated quarantine recovery. The
Phase 22 supervisor still requires verified resource removal to report closure.

The daemon streams bounded JSON records using `rea-audit`. Records may include
a session identifier and validated application identifier. The service holds
no event history. Internal telemetry reports session and authorization counts,
activation and recovery failures, and a typed resource sample with explicit
unavailable, simulated or measured provenance. The executable reports no
kernel measurements and exposes no public monitoring surface.

## Verification and next integration

Pinned validation passed 64 mobile Node tests, 30 Rust tests and 5 native
REA tests. The Rust total includes 11 new service and executable tests. The
static ARM64 daemon passed version, configuration, offline readiness and
SIGTERM shutdown checks under QEMU user emulation.

The isolated Phase 22 ARM64 guest passed all 23 markers and five resource
counters. The external fixture confirmed link isolation 430 ms after its
pre-SIGKILL timestamp. The guest powered off cleanly and passed the ext4
check. Two diagnostic attempts reached the resource checks and expired
while waiting for crash setup. The fixture now allows up to 60 seconds for
readiness while keeping the live socket, SIGKILL, isolation and cleanup
requirements. Build logs, digests and runtime evidence are kept in the local
Phase 23.1 evidence directory.

Phase 23.2 can construct caller identity inside a trusted D-Bus adapter only
after resolving OS credentials for the unique bus sender. The adapter must
recheck current enrollment and permissions using the service policy path,
enforce ownership on termination, and keep all session operations serialized.
Persistent reboot recovery, privilege separation of a future kernel driver,
packet transport and physical-device validation remain deferred.
