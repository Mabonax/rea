# Isolated D-Bus policy probe

A temporary D-Bus 1.16.2 instance with a permissive baseline and the
staged REA method rules mapped to diagnostic accounts was exercised on
Linux 6.18.64 on 2026-12-03. A mock service owned the name under UID 1.
UID 2 received replies to GetStatus, GetCapabilities, GetTelemetry and
GetMyNetworkStatus. UID 65534 received AccessDenied for the first three
and a reply to GetMyNetworkStatus. All eight observed method outcomes
matched the bus-layer policy. The application method is intentionally
available at the bus layer; actual enrollment and reserved UID checks
belong to the Rust service.

The committed harness reproduces the experiment using the staged XML
rather than a manually copied configuration. Run only in a disposable
root Linux guest/container with the diagnostic accounts daemon=1,
bin=2 and nobody=65534, Python 3, libdbus, dbus-daemon, dbus-send and setpriv.

    python3 mobile/system/integration/dbus-policy-probe.py

The committed harness has not itself been executed. The observed results
are from an equivalent temporary manually assembled experiment.
Unauthorized name ownership, wrong object path/interface, actual Rust
service decisions, unique-name routing, target ARM64 guest and systemd
containment remain open gates. No host system bus or registry is changed.
