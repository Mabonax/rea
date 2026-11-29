# Phase 22.3 — offline grant administration

The root-only guest script rea-networkctl supports grant ID IPV4 PORT and
revoke ID. It serializes operations with the existing enrollment lock,
derives UID and generation from the current enrollment, restricts addresses
to 10.77.20.2–254, and writes one root-only record per application via
same-filesystem atomic rename. Revocation removes the record, not live
network resources. No production application can activate networking.

The script is not installed in the guest build yet. The /etc/rea-core
directory mode assumption (0755) and root-only grant directory (0700)
must be checked against the guest assembly before installation. Future
integration must verify grant/revoke and de-enrollment under the lock,
including persistence and live supervisor isolation. No runtime test
result is claimed.
