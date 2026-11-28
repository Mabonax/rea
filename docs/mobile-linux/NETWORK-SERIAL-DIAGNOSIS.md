# Network runtime checkpoint — serial marker diagnosis

Run 46176220300 (artifact 15275604327) passed all three archive signature
checks, compiled the network kernel, bootstrapped Debian, and ran both
persistent-system boots. The read serial log contains the exact
REA_SYSTEM_OK and REA_PERSISTENCE_OK markers and a clean kernel poweroff.
The shutdown probe marker was immediately preceded by a serial terminal
reset sequence emitted during getty shutdown. The classifier rejected
the line, so the pipeline stopped before the network fixture.

The classifier now accepts the exact observed reset sequence immediately
before the exact shutdown marker, while retaining ordered markers, token,
kernel identity, complete lines, zero exit code and panic rejection.
Arbitrary text prefixes and altered markers still fail. Regression coverage
uses the captured sequence; CI also retains bootstrap and persistence
reports. The network fixture remains unverified until the corrected
workflow completes. No application networking permission is enabled.

Kernel Image SHA-256 from the failed pipeline:
da37f3af80ee4a2e00a665e1e4c9b370ae4a498219f0d7b1cd2fd6f4dcc192c0.
