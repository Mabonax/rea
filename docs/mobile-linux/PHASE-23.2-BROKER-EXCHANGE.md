# Phase 23.2e.3c — bounded authenticated exchange

The transport consumes one directly accepted SOCK_SEQPACKET descriptor,
compares connection PID/UID/GID with the kernel message credentials,
parses the same received record and invokes the read-only broker.
Read and write socket timeouts are one second each; these are syscall
timeouts, not a hard end-to-end deadline including registry filesystem IO.
No listener is created. The future listener must enable SO_PASSCRED
before clients can queue records, own the accepted socket, and never
accept a descriptor forwarded by a client. No credential mismatch or
invalid request can yield GrantMatches. Invalid ancillary data or receive
failure closes the connection without a response. The response is one
record and the owned descriptor is dropped. No network activation occurs.

Two socket-pair tests exercise malformed request denial and missing
credentials. Cross-process, descriptor-transfer and valid grant tests
remain required. Compilation and runtime verification are pending.
