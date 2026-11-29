# Phase 21.1 — policy-to-firewall compiler

Phase 20 acceptance passed at d9e51b8 in GitHub Actions run 46184455396.
Evidence artifact: https://github.com/Mabonax/rea/actions/runs/46184455396/artifacts/15279363876

The Rust policy engine now renders a complete inet nftables ruleset for a
fresh dedicated fixture namespace. The output chain permits only the
authorized socket UID, exact IPv4 address and TCP destination port. Input
allows matching established responses. All three base chains default to
drop; missing, invalid or stale grants produce a deny-only ruleset.
Rendering is pure and has no authority to mutate the system. Callers must
validate current enrollment from the trusted registry, install the table
before linking the namespace, and handle atomic replacement and cleanup.

The existing launcher remains offline. This compiler does not persist
grants, launch applications, or execute nft. The new rule text is unit
tested but has not been tested against the guest kernel. Next: use the
compiled rules in a dedicated enrolled non-root application fixture,
test UID separation and stale generation rejection, then design the
privileged lifecycle and revocation boundary. Do not use this table as
a host firewall.
