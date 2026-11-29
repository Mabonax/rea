# Phase 22.15 — bounded fixture execution and owner crash acceptance

The parent bounds the enrolled session executable with a 90-second
timeout and five-second kill grace. After a separate injected namespace
owner has enabled the two fixture links, the parent forcibly terminates
that direct child, waits for its exit, reacquires the fixture lock,
disconnects both links, and verifies removal of the empty namespaces.

The runtime gate requires REA_ENROLLED_OWNER_CRASH_RECOVERED. This is
an injected resource owner, not the real Rust supervisor with active
TCP clients. The test does not establish safe termination of arbitrary
descendants or recovery after guest reboot. Live namespace occupants
remain quarantined. No persistent session journal is implemented.
Compilation, shell syntax and ARM64 runtime verification are pending.
