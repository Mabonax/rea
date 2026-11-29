# Phase 21.2 — UID-bound application network fixture

Phase 20 runtime acceptance passed at d9e51b8, run 46184455396.
The test-only Rust example now emits the actual policy compiler's rules
for a numeric, non-root fixture identity. The guest script tests two
different unprivileged UIDs sharing a namespace, with no capabilities
or supplementary groups and no-new-privileges enabled. Only UID 42001
should reach the listening server. An atomic table replacement using
a stale-generation grant must then block UID 42001.

These are synthetic application identities, not actual registry enrollments.
The script is not installed into the production guest or launcher.
The next integration step stages compiler output and the script into
a disposable network guest and runs it under the existing offline QEMU
acceptance runner. The existing runtime workflow is unchanged here.
No runtime result for this new fixture is claimed.
