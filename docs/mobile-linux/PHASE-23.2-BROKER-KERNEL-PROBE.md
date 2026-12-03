# Broker kernel semantics probe

Run as an unprivileged Linux account with Python 3, /proc and a kernel supporting
SO_PASSPIDFD (Linux 6.5+):

```sh
python3 mobile/system/integration/broker-kernel-probe.py
```

This standalone diagnostic does not run the Rust implementation, install a service,
alter a registry or open a network interface. It exercises the kernel primitives
on Unix socket pairs, including an inherited connection across a fork and an
intentionally truncated control buffer.

Measured on 2026-12-03 in a separate Linux 6.18.64 execution environment using
`runuser -u nobody -- /usr/bin/python3 /tmp/rea-kernel-probe/probe.py`:

```json
{
  "kernel": "6.18.64",
  "uid": 65534,
  "scope": "kernel semantics only",
  "checks": {
    "original_credentials_match": true,
    "inherited_descriptor_pid_differs": true,
    "oversize_flag": true,
    "truncated_rights_cloexec_and_eof": true,
    "pidfd_delivery_and_close": true
  }
}
```

The probe uses explicit Linux UAPI values 76 (SO_PASSPIDFD) and 4 (SCM_PIDFD).
The truncated-rights test confirms that delivered descriptors have CLOEXEC
and that closing them releases the socket lifetime after the kernel discards
excess rights. It does not prove the Rust receiver closes these descriptors.
The pidfd test verifies delivery, fdinfo type evidence, CLOEXEC and explicit
close; it is not a leak test of the Rust rejection path.

The actual target Linux 6.12 ARM64 guest, Rust workspace, separate enrolled
UIDs, protected registry, D-Bus containment and full runtime acceptance remain
unverified. No production activation is introduced. This probe is diagnostic
evidence, not a substitute for the existing engineering acceptance gates.
