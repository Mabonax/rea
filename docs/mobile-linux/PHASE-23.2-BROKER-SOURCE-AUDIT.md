# Phase 23.2e.3e — source audit increment

Restrict the integrated exchange explicitly to AF_UNIX as well as
SOCK_SEQPACKET. Remove the connection-only inspection path from normal
builds; it remains available solely to unit tests. Add a counting test
registry to the inherited-connection regression so registry access
would be observable if reached.

The counting test is an additional negative assertion, not complete
proof of credential mismatch: reserved UIDs also deny before registry
access. A positive control under an actual enrolled nonreserved UID
and distinct-process tests remain necessary. Audit of ancillary descriptor
types and real D-Bus guest verification also remain open.

No Rust compiler was available for this source audit. Do not interpret
these changes as executed verification. No privileged listener, service
installation or network activation is introduced.
