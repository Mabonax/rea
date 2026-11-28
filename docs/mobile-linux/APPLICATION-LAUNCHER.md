# Trusted application launcher

The development launcher starts a registered program as its enrolled Unix
account. A trusted operator in the REA guest performs installation and
lifecycle operations. The application D-Bus API exposes no launch capability.

```sh
rea-enroll-app add reader
rea-appctl install reader /absolute/root-controlled/program
rea-appctl start reader
rea-appctl stop reader
```

Installation takes a bounded regular executable owned by root, with canonical
ancestry that excludes symlinks and group- or world-writable directories.
The launcher stops a running instance before atomically replacing its
managed program. Programs belong to an enrollment generation and are
readable and executable by their application group. An enrollment replacement
requires a new registration. Removing an enrollment first stops its service. Its program and persistent
state move into a root-only retirement directory, leaving any replacement
enrollment with a fresh state directory.

The systemd template takes only an application ID. A fixed unprivileged
launcher checks the enrollment record, compares its UID with the current
process, and executes the registered program with no caller-supplied arguments.
It validates identity and registration before startup. The service has a
private state directory, a read-only system tree, no capabilities, no new
privilege, a system call filter, a separate network namespace, Unix-only
sockets, and memory and task limits. The pathname system bus stays reachable,
and authorization still uses the sender UID.

The existing ARM64 integration uses trusted test programs in a disposable
image. It checks program registration, launch without a grant, distinct
application state, UID, network namespace, seccomp, capability bounds,
de-enrollment, rejection of stale registrations, and launch after reboot.
The operator remains responsible for executable provenance and for running
applications through the launcher. Processes already assigned to the same UID
share its application permissions. This is a development process boundary.
