# Broker acceptance evidence

The positive-control CI step must run as nonroot and explicitly select the library test target. Shell pipefail preserves cargo failure across tee. The log must contain the exact successful test name and a summary reporting one passed, zero failed, zero ignored. A successful cargo invocation with zero matching tests cannot satisfy this gate. Preserve the log even when the step fails. This change is a CI configuration correction, not executed verification. The actual multi-UID guest, D-Bus containment and ARM64 runtime gates remain open.
