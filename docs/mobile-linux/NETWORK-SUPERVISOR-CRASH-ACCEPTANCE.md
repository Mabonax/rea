# Phase 22.22 — actual supervisor crash fixture

The enrolled Rust executable accepts an explicit disposable crash mode.
It activates the same checked session and establishes the same TCP echo,
then publishes its own PID to a root-only readiness file. The external
parent verifies the PID belongs to the journal-bound cgroup and observes
an established TCP socket in the client namespace before sending SIGKILL
to its direct child. It requires status 137 and invokes external
network-first cgroup recovery, then revokes the temporary grant.
The Rust supervisor checks the established client's credentials, capability
sets, NoNewPrivileges, network namespace and cgroup membership. The parent
records guest uptime just before sending SIGKILL and after confirming both
namespaces have no links up. The runtime report records the elapsed interval
in milliseconds at the granularity of the guest's /proc/uptime clock.

The gate adds REA_ENROLLED_CRASH_LIVE_FLOW and
REA_ENROLLED_SUPERVISOR_CRASH_RECOVERED. The test observes pre-crash
connectivity and confirms link isolation and resource cleanup after the crash.
Packet behavior between those observations and production or reboot recovery
are outside the fixture coverage.
