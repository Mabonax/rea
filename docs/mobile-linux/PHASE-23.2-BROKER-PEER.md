# Phase 23.2e.2 — direct Linux peer credentials

The broker can inspect a request using SO_PEERCRED on a UnixStream.
It rejects failed credential retrieval, unexpected credential lengths,
invalid PID and invalid UID; existing broker policy excludes root,
administrator and daemon identities. No UID is taken from request data.

SO_PEERCRED identifies the connection-time peer, not the writer of every
message. Connected descriptors can be inherited or transferred; this
contract does not prevent delegation by descriptor passing. The future
server must accept its own connections and read the request from the
same connection. Before production use, evaluate per-message credentials
and descriptor delegation, and revalidate authorization at execution.
Never accept a forwarded UID or arbitrary descriptor as proof of identity.

The socket-pair test compares kernel credentials to the process UID and
checks denial of a different enrolled UID. A separate-process multi-UID
test is still required. No listener, framing, root service or networking
activation is introduced. Compilation and test execution remain pending.
