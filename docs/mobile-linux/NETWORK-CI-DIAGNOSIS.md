# Network runtime CI failure — 28 November 2026

Run 46168655105, artifact 15273079686, contains guest/foreign.log:
E: unrecognized or invalid option --force-check-sig

The pipeline report confirms the pinned Linux kernel compiled and effective
configuration requirements were met. The Image SHA-256 is
bae42f2c38e94675d2dab7cabda29af0980180a8a519e1c9de68f5894f8391c3.
No guest bootstrap or firewall runtime was reached.

The Ubuntu runner's debootstrap lacks the required signature-enforcement
option. The workflow now retrieves debootstrap from signed Debian trixie
package indexes, extracts it without installing it into the host system,
checks the flag and suite script before compiling, and records its package
version and SHA-256. The existing mandatory signature flag is retained.
No unsigned bootstrap fallback is introduced. The Debian archive keyring
must already trust the trixie signing keys; failure is intentional otherwise.
This fix is pending CI execution.
