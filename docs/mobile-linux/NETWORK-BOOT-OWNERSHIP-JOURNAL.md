# Phase 22.16 — boot-scoped fixture ownership journal

The parent writes a root-only atomic intent record before each fixture
session or injected resource-owner run. The record identifies the
boot, session, enrolled UID/generation and fixed resource names.
Recovery checks the record under the fixture lock and removes it only
after verifying empty namespaces and the baseline interface count.
A mismatched session must fail without consuming the record.
The runtime gate requires REA_ENROLLED_JOURNAL_OK.

The journal lives in /run and survives child process failure, not guest
reboot or power loss. It is not a production durable journal or a
general-purpose resource owner. The fixed fixture scope and trusted
parent remain essential. Live occupants are quarantined. Explicit
recovery error checks avoid relying on shell errexit within conditions.
No compilation, shell syntax or runtime success is claimed.
