# Phase 22.10 — enrolled lifecycle runtime gate

The network build cross-compiles the enrolled_network_session example
with the pinned static ARM64 target, records its SHA-256 and ELF header,
and stages it with the real enrollment and network grant scripts into
the disposable guest. The runner independently checks the ELF and hash.
All ten ordered markers and clean shutdown are required. The existing
synthetic UID packet tests remain mandatory.

The standalone runner's rules directory must now also contain the
static enrolled_network_session executable. The build orchestrator
provides it automatically. The new lifecycle fixture does not exercise
enrolled application TCP packets or production launch. No successful
compile, lint, or guest run is claimed for this commit.
