# Network CI archive trust correction

Run 46174300288 (artifact 15275701129) compiled the kernel and completed
foreign Debian extraction using debootstrap 1.0.141. Independent gpgv
verification failed with exit 2: a good Debian bookworm signature
(4CB50190207B4758A3F73A796ED0E7B82643E131) was present but the runner
keyring lacked B8E5F13176D2A7A75220028078DBA3BC47EF2265 and
41587F7DB8C774BCCF131416762F67A0B2C39DE4.

The new workflow obtains debian-archive-keyring alongside debootstrap via
the existing authenticated APT index and extracts both without installing
them onto the host. The existing host keyring authenticates the initial
APT retrieval; this is a trust-chain update, not unauthenticated key
import. Before expensive compilation, gpgv must accept the retrieved
Trixie InRelease with the updated keyring. Package versions, hashes and
signature logs are retained. The updated keyring is passed to both
debootstrap and the independent provenance verifier. No signature checks
are skipped. If the original trust anchor or updated keyring cannot
verify the archive, the build fails.

Observed kernel Image digest in run 46174300288:
61d0464be2bc5f17261334bef2a5f61e1efc9226740fa9424cbcc864aed9706e.
Guest boot and network enforcement were not reached. The correction
requires another CI run; no runtime acceptance is claimed.
