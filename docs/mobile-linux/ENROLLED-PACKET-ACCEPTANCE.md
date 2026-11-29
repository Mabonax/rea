# Phase 22.11 — enrolled UID packet fixture

After supervisor activation, the example starts a fixed Python TCP
server inside the owned server namespace, verifies a listening socket,
and runs bounded unprivileged TCP probes under both actual enrolled UIDs.
Only the granted UID may receive the expected payload. The other UID
must time out. The server is owned and reaped before supervisor cleanup.
A packet test failure triggers session revocation. The runtime gate
requires REA_ENROLLED_PACKET_UID_OK in addition to the previous markers.

This tests enrolled UID connectivity, not established-flow revocation
for the enrolled session: the packet probes finish before permission
removal. Phase 21 synthetic established-flow tests remain mandatory.
No production networking is enabled. Compilation and runtime verification
are pending; the latest Actions listing did not expose new runs.
