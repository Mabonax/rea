# Phase 20.5 — established-flow revocation acceptance

The disposable fixture now keeps a TCP connection open, performs a successful
round trip, synchronizes with the root controller, atomically flushes both
default-drop client chains and attempts another round trip on the same
socket. A receive timeout is required, followed by a separate denied new
connection. The runner requires ordered serial markers for each stage.
This tests packet blocking, not TCP socket destruction or application
grant revocation. The fixture is still root-controlled and no launcher
or production networking settings are changed. Runtime verification is
pending; static CI does not establish enforcement.
