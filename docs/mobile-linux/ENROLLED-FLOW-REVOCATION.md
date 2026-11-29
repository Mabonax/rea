# Phase 22.12 — enrolled TCP revocation boundary

A test-only SessionDriver decorator keeps the TCP server and a fixed
unprivileged client alive across the supervisor's BlockTraffic step.
The client exchanges an echo before revocation, then attempts another
exchange on the established socket and a new connection after the
atomic firewall update, before link-down. Both must time out. The
decorator releases both owned processes before namespace cleanup.
A separate evidence flag prevents successful closure alone from
satisfying packet acceptance. The ordered runtime gate requires a
twelfth marker, REA_ENROLLED_FLOWS_REVOKED.

This remains a disposable guest fixture. Compilation, formatting,
and runtime execution are pending; no production launcher changes.
