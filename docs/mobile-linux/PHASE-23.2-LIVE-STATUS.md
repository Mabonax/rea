# Phase 23.2c — owner-published status

The single-threaded Service remains owned by the main thread. D-Bus
receives a small synchronized read-only snapshot of the real state and
optional telemetry, published after startup and during shutdown. No
Rc-based supervisor is moved across threads. GetStatus preserves its
existing (string, boolean) signature; networking is always false.
GetTelemetry returns seven unsigned 64-bit counters in this order:
active sessions, quarantined sessions, authorization requests,
authorization denials, activation failures, recovery attempts,
recovery failures. It denies nonadministrators and returns NotSupported
when telemetry is disabled. Kernel resource samples are not exposed.

The staged bus policy permits this additional exact method for rea-admin.
No session mutation or registry access is exposed. Snapshots are published
at lifecycle transitions only; future mutating requests must publish
after each operation. Tests cover snapshot transitions and administrator
authorization. Compilation, real bus tests and ARM64 regression are
pending. No automatic installation or production networking is enabled.
