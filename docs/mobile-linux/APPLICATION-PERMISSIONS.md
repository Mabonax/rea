# Application enrollment and grants

Phase 18 adds one testable permission, `app.status.read`. It returns the
caller's enrolled name and changes no operating system state. Existing public
reads and administrator-only configuration changes retain their Phase 17
behavior.

A trusted guest root operator provisions each application with
`rea-enroll-app add ID`. This creates a dedicated locked, non-login Linux
account named `rea-app-ID` and an enrollment record under
`/etc/rea-core/apps`. IDs start with a lowercase ASCII letter, contain only
lowercase ASCII letters, digits and hyphens, and are at most 20 bytes.
The service admits at most 32 enrollments. A launcher or service unit must
run the application under its assigned account. The application supplies
no identity in its request.

The service resolves the D-Bus unique sender to its UID. It rejects unknown,
duplicate or privileged UIDs and unsafe enrollment files. Permissions are
checked on every call. A grant binds the application name, UID and enrollment
generation. Removing an enrollment denies subsequent calls. The locked Unix
account is reserved, and re-enrollment generates a fresh generation without
inheriting past grants.

The existing local administrator can list, grant and revoke via D-Bus:

```sh
rea-mobile --json app list
rea-mobile app grant reader app.status.read
rea-mobile app revoke reader app.status.read
```

The enrolled process uses `rea-mobile app status`. Privileged policy mutations
are checked independently from application operations. Grants persist in the
daemon's private state directory using its exclusive writer and atomic update
path. An unreadable or malformed grant file denies covered operations.
Journald records fixed grant, revoke and denial events.

| D-Bus method on org.realinux.Mobile1.Core | Input                           | Output                                                 |
| ----------------------------------------- | ------------------------------- | ------------------------------------------------------ |
| ListApplications                          | Empty                           | Array of (application ID, UID, status-read permission) |
| SetApplicationPermission                  | Application ID, action, boolean | Empty                                                  |
| GetApplicationStatus                      | Empty                           | Application ID                                         |

Processes sharing an application UID share its authority. The trusted root
operator controls account creation, enrollment, and process assignment.
Revocation governs subsequent calls and cannot undo work already authorized.
Automatic application launch, per-process containment, interactive polkit
delegation, and production network or cryptographic capabilities remain future
work. The existing ARM64 integration checks enrollment, cross-UID isolation,
grant and revoke, re-enrollment, journald, and reboot persistence on a
disposable derivative.

See the [trusted application launcher](APPLICATION-LAUNCHER.md) for root-managed registration and startup.
