# Phase 22.5 — registry-backed supervisor adapter

The supervisor now has a concrete authorization adapter that reloads
both trusted registries for each authorization call, using the bound
application ID and UID. Lifecycle revalidation compares the entire
original enrollment and grant, including generation and endpoint.
A missing or malformed registry or revoked record fails authorization.

Kernel operations remain delegated to a session-bound SessionDriver.
The caller must hold the existing enrollment lock across supervisor
operations. No production driver, live launcher or network activation
is provided. The next slice must implement and verify a disposable
Linux guest driver with independently verifiable isolation and cleanup.
CI and runtime verification remain pending.
