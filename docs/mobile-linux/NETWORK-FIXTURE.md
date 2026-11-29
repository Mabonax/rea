# Phase 20.2 — isolated network enforcement fixture

The fixture is an opt-in test script for a disposable offline ARM64 REA guest.
It refuses ordinary hosts, guests without rea.network-fixture=1 on the kernel
command line, and guests with additional root-namespace interfaces, named
network namespaces or default routes. It requires iproute2, nftables and
Python 3 installed from verified Debian repositories, plus kernel support for
veth, network namespaces, nftables inet chains and connection tracking.
The current persistent kernel configuration must be inspected; modules are
not assumed present. Build a separate kernel profile if necessary.

Run as trusted guest root on a disposable derivative, never on the verified
seed. Boot with no virtual NIC, add rea.network-fixture=1, stage the script
and run sh network-fixture.sh. No integration with the application launcher
is introduced. Both test processes are root-owned fixtures; they are not
enrolled applications. The only pair of links exists inside two named
namespaces, with no gateway or external interface. Default-drop rules are
installed before links are enabled. The server listens on two ports; the
client should reach 8443 and time out on 8444. The fixture atomically replaces the client output policy and checks that
traffic on an established connection stops and a new connection times out. The script cleans up its own
namespaces and checks the root namespace remains offline.

This is a test fixture, not a network permission backend. No application
grant, D-Bus method, DNS service, VPN or production firewall is enabled.
The root operator and host remain trusted. Kernel/guest runtime verification
is pending. A successful shell syntax check alone does not demonstrate
network enforcement.
