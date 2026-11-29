# Phase 21.4 — application network lifecycle contract

A pure Rust state machine now orders disconnected namespace preparation,
firewall installation, link enablement and unprivileged launch. The caller
must revalidate the current registry identity and grant before each forward
operation under a shared lifecycle/enrollment lock. Revocation and failed
setup enter the isolation path. Failed firewall revocation requires an
independent link-disable attempt. Closure requires verified link isolation,
process stop and resource removal. Failed isolation or cleanup quarantines
the session and requires an external emergency supervisor; quarantine is
not proof of isolation and must not permit reuse or restart.

This is a planning contract, not an actual privileged supervisor. Step
acknowledgements are trusted inputs, not kernel attestation. No systemd
or network changes occur, no grants are persisted, and no production
application gains access. The future supervisor must implement fail-safe
emergency process termination and link teardown even on quarantine,
and verify actual state, including partial setup and crash recovery.
Tests cover ordering, authorization loss and failure transitions.
Phase 20 runtime remains verified; Phase 21 guest acceptance is pending.
