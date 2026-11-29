# Phase 22.22 — actual supervisor crash fixture

The enrolled Rust executable accepts an explicit disposable crash mode.
It activates the same checked session and establishes the same TCP echo,
then publishes its own PID to a root-only readiness file. The external
parent verifies the PID belongs to the journal-bound cgroup and observes
an established TCP socket in the client namespace before sending SIGKILL
to its direct child. It requires status 137 and invokes external
network-first cgroup recovery, then revokes the temporary grant.

The gate adds REA_ENROLLED_CRASH_LIVE_FLOW and
REA_ENROLLED_SUPERVISOR_CRASH_RECOVERED. The test verifies pre-crash
connectivity and post-recovery resource absence, not uninterrupted
packet denial during the interval between supervisor death and isolation.
No production crash service, reboot recovery, or passed runtime result
is claimed. Compilation, lint, shell and ARM64 runtime checks remain open.
