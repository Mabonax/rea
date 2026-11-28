# REA Linux Mobile system services v0.3

The Rust workspace under `mobile/system` builds the guest OS service layer.
The repository's existing TypeScript REA runtime serves reverse-engineering
workflows. The two runtimes share repository ownership and have separate build
graphs, binaries, execution environments and interfaces.

| Crate      | Responsibility                                                         |
| ---------- | ---------------------------------------------------------------------- |
| rea-common | Protocol constants and versioned D-Bus response types                  |
| rea-config | Schema, bounded file IO, migration, writer lock and atomic replacement |
| rea-policy | Actions and decisions over already-verified local credentials          |
| rea-audit  | Fixed structured events to systemd's journal stream                    |
| rea-core   | System facts, policy enforcement, state coordination and D-Bus server  |
| rea-client | D-Bus client for other guest applications                              |
| rea-cli    | Operator CLI, installed as `rea-mobile`                                |

See the [threat model](SERVICE-THREAT-MODEL.md) for trust boundaries.

## Versioned system bus API

The well-known name is `org.realinux.Mobile1`, the object is
`/org/realinux/Mobile1`, and the interface is `org.realinux.Mobile1.Core`.
The `1` identifies the protocol major version. The service version comes
from Cargo and is independent of that protocol identifier.

| Method             | Input                       | Output                                                                                                                                                                                     |
| ------------------ | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `GetSystemInfo`    | None                        | Struct `(ssssuttttt)` for OS label, kernel release, architecture, CPU identifier, visible CPU count, total and available KiB of RAM, total and available bytes on root, and uptime seconds |
| `GetVersion`       | None                        | String                                                                                                                                                                                     |
| `GetHealth`        | None                        | Struct `(ss)` for `ready` or `degraded` and config status `ok` or `unavailable`                                                                                                            |
| `ListCapabilities` | None                        | Array of strings                                                                                                                                                                           |
| `GetConfig`        | Key string                  | Value string                                                                                                                                                                               |
| `SetConfig`        | Key string and value string | Empty reply on success                                                                                                                                                                     |
| `GetAuditStatus`   | None                        | Boolean and sink string                                                                                                                                                                    |

Public reads require a local system bus connection. The system bus enforces
well-known name ownership. For writes, the daemon asks the bus for the unique
sender's Unix UID and compares it to the root-provisioned `rea-admin` UID.
Applications cannot supply a UID, role, command, path, or privilege override.
The application and internal authorization categories default to denial.
Linux permissions protect unit files, policy, the administrator mapping and
daemon state. Polkit is a future addition for interactive authorization and
per-action delegation.

Errors use the `org.freedesktop.DBus.Error` namespace. `InvalidArgs` covers
wrong signatures or malformed and oversized values. `NotSupported` covers
unknown keys. `AccessDenied` covers unauthorized or read-only changes.
`IOError` covers unavailable metrics or unavailable state. `Failed` covers an
internal synchronization failure. Bus routing can separately report errors
such as `ServiceUnknown` or `UnknownMethod`.

The only writable key is the public `system.label`. It accepts 1–128 UTF-8
bytes, excluding control characters and surrounding whitespace. The key
length is limited to 64 bytes. `schema.version` is read-only. Default labels,
schema migration, malformed-state detection, and exclusive writes are owned
by `rea-config`. An interrupted pre-rename write leaves the current file
intact. A failure after rename can make durability indeterminate, so callers
should reread state after an IO error. Corrupt active records remain on disk
for offline administrator recovery.

## Operation

```sh
rea-mobile --json system info
rea-mobile system health
rea-mobile system version
rea-mobile service list
rea-mobile service status
rea-mobile config get system.label
rea-mobile config set system.label 'REA development unit'
rea-mobile audit status
```

The CLI uses the same system bus policy as any other client. The systemd unit
runs as `rea-core` with no capabilities, restricted address families and system
calls, resource limits, explicit writable state, and bounded crash restarts.
It has no runtime directory requirement. The documented administrator can
use the v0.2 offline provisioning mechanism to unlock a local account.

The daemon emits JSON journal messages with `event_id`, `event_schema`, and
`component`. Events cover startup, shutdown, authorization, state changes,
failures and degraded health. Malformed frames rejected before dispatch belong
to the D-Bus transport. Request values and UIDs are excluded from daemon events.
A trusted operator can read `journalctl -u rea-core.service -o cat`. Standard
journald ACLs, rate limits, retention and rotation apply.

Rust 1.95.0 is pinned for the development and CI build, and 1.95 is the current
workspace MSRV. The static AArch64 GNU binaries use the existing
`aarch64-linux-gnu-gcc` linker and need no guest dynamic loader or libraries.
Static glibc introduces applicable redistribution obligations. The prototype
package is for local use.

Run the integration separately from CI using the verified v0.2 package:

```sh
cd mobile/system
cargo build --release --locked --target aarch64-unknown-linux-gnu
node integration/run.mjs --execute /absolute/v0.2-package \
  /absolute/aarch64-unknown-linux-gnu/release /absolute/existing-output-parent
```

The runner verifies the v0.2 kernel and disk, copies the disk, installs into
the copy in an offline guest, verifies the installed ELF bytes, and runs the
two-boot acceptance on a derivative with temporary test fixtures.

## Future service contracts

These channels are design boundaries and are absent from capability discovery.

| Service  | Proposed boundary and prerequisites                                                                                   |
| -------- | --------------------------------------------------------------------------------------------------------------------- |
| Identity | Local account/device registration and ownership checks, backed by explicit enrollment and Keystore                    |
| Keystore | Opaque key handles and narrowly authorized sign/decrypt operations, backed by reviewed platform cryptography          |
| Connect  | Network session and route intents, with narrowly scoped network helpers and Firewall coordination                     |
| Firewall | Reviewed filtering rules and audit events, using a helper scoped to network administration                            |
| Server   | Service publication and lifecycle requests, constrained by application identity and Firewall                          |
| Vault    | Storage unlock and sealed access requests, using Keystore and separate mount authority                                |
| Messages | Message queue and delivery state tied to Identity and Connect, using reviewed encryption libraries                    |
| Talk     | Call signaling and audio permission boundaries tied to Identity, Connect and the future application permission broker |

A privilege-separation review and trusted application launcher should precede
the first privileged subsystem.

See [application enrollment and grants](APPLICATION-PERMISSIONS.md) for the Phase 18 API extension.
