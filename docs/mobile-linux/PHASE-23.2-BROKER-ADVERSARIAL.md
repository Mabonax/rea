# Phase 23.2e.3d — adversarial transport tests

Add regression tests for SCM_RIGHTS rejection and descriptor cleanup
(using EOF on a separate socket pair as a lifetime witness), a stalled
client bounded by the receive timeout, and a different process writing
a valid record on an inherited sequenced-packet connection. The latter
must be denied by the complete exchange. The child has the same UID
as the test process; actual distinct enrolled UIDs remain a guest gate.

Tests are committed, not executed. The inherited-descriptor test may
need adjustment on environments with unusual process credential
semantics. No listener is installed. Before introducing a privileged
executable, run formatting, clippy, all workspace tests, and ARM64
regressions. Production networking remains disabled.
