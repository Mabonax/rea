# Phase 22.14 — external disposable guest recovery guard

The guest wrapper establishes an empty fixture scope, runs the session
executable, and independently acquires the fixture lock after it exits.
It disconnects both known namespace links before inspecting occupants,
refuses to delete namespaces with live processes, and verifies the
empty namespace set and original interface count. Failed acceptance
remains failed regardless of recovery outcome.

An abandoned empty namespace pair with enabled links is injected after
normal acceptance. The gate requires REA_ENROLLED_RECOVERY_OK.
This is not a persistent session journal or a process-tree watchdog.
Live orphan occupants are isolated and quarantined, not killed by
unverified numeric PID. A hung supervisor, guest crash, or production
restart requires further work. No production network access is enabled.
Compilation and runtime verification remain pending.
