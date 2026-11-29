# Phase 22.4 — offline guest grant administration acceptance

The existing guest installer establishes /etc/rea-core at 0755 and now
installs rea-networkctl and a root-only 0700 grant directory. The
checksummed installer payload includes the new utility. De-enrollment
removes the matching grant while holding the same enrollment lock,
without recursively acquiring the lock. The existing offline launcher
unit remains unchanged.

The write boot tests root-only administration, invalid endpoints,
replacement, idempotent revoke, and de-enrollment removal. The read
boot checks the exact current-generation record survived reboot and
then revokes it. Both new serial markers are required by the runner.
This is storage and administration acceptance, not packet enforcement.
The privileged backend is not implemented. Existing released images
are not modified. Runtime verification of this commit is pending.
