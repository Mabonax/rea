# D-Bus adversarial policy verification

On 2026-12-03, a disposable Linux 6.18.64 container ran an isolated D-Bus
experiment using the staged REA rules (copied into the temporary fixture,
with diagnostic account substitutions daemon=1, bin=2, nobody=65534).
The mock service did not implement any Rust application authorization.

All 18 assertions passed in that experiment:
- Two unauthorized RequestName attempts before the legitimate owner started.
- For each of the two destination forms (well-known and unique connection
  name), and each of the two callers (UID 2 and 65534), four method calls:
  GetStatus, wrong-path GetMyNetworkStatus, wrong-interface
  GetMyNetworkStatus, and correctly addressed GetMyNetworkStatus.
- Status was allowed only for UID 2. Correctly addressed application status
  was allowed at the bus layer for both callers. Wrong paths/interfaces
  returned AccessDenied in all cases.

The bus emitted a warning that its file descriptor limit could not be
raised to 65536 in the container. This did not prevent the 18 assertions
from completing. No system bus configuration or registry was modified.

The updated reusable probe adds these adversarial cases to the original
method matrix, yielding 26 expected assertions. Run it with Python 3 inside
a disposable root Linux guest/container:

    python3 mobile/system/integration/dbus-policy-probe.py

The exact revised repository harness has not yet been executed; the measured
18 results come from the separate experiment described above. The permissive
baseline is diagnostic only. Real Rust service enrollment enforcement,
actual guest bus policy, systemd containment and ARM64 verification remain
outstanding. No production networking is enabled.
