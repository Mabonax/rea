# Phase 22.8 — supervisor fixture session driver

FixtureSession implements SessionDriver and owns its transport and immutable
grant. It accepts only the offline fixture endpoint. The firewall installation
step compares the supervisor's compiled rules to the bound grant. Revocation
flushes both client allow chains in one nft transaction and checks the
remaining default-drop policy, with independent link disconnection and
owned process termination available to the supervisor.

This driver runs a fixed sleep probe, not an enrolled application binary.
No packet server or acceptance harness invokes it yet. Callers must hold
both locks and explicitly drive cleanup; crash recovery and partial-command
failure ownership are not solved. The production launcher is unchanged.
Compile and ARM64 runtime verification remain pending.
