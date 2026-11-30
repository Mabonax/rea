# Phase 23.2b — offline service ownership templates

The guest policy reserves org.realinux.Mobile1.Network for the dedicated
rea-networkd account and permits only rea-admin to invoke the two
read-only methods or introspect their interface. The daemon independently
checks the administrator UID through bus credentials. These rules
assume the normal Debian system-bus policy and trusted root.

The accompanying systemd unit runs as rea-networkd, with no capabilities,
AF_UNIX-only sockets, private network namespace, read-only system files,
and resource ceilings. It clears DBUS_SYSTEM_BUS_ADDRESS and reads
REA_ADMIN_UID from trusted /etc/default/rea-networkd. No Install section
or D-Bus activation file is provided.

These are staged templates, not an installed service. The current guest
installer and package payload remain unchanged. A subsequent isolated
acceptance harness must provision the locked service account, install
the policy and unit plus a checksummed binary, set the administrator
UID in root-owned configuration, and verify bus ownership, method
authorization, hardening and shutdown. Do not copy the policy into the
host system bus. Do not enable production networking.

The daemon still exposes a fixed offline status rather than live session
state. Compilation and real bus-policy enforcement remain unverified.
