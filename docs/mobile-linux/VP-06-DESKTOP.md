# REA virtual mobile desktop

The design layer is a GTK stylesheet with palette and surface tokens, focus
states and dark, light and high-contrast variants. The application registry
owns labels, categories and availability. A scrollable drawer uses the registry
for filtering and launching, and the dock uses the same entries. Existing
Files and Settings pages are owned by the shell. Foot is an independent Wayland
client started and reaped by the shell's existing explicit child handle.

Theme selection writes a bounded, atomically replaced XDG preference file.
The default launcher deliberately discards writes when the VM closes. A
persistent development overlay and wallpaper, favourite and device preferences
remain separate work. There is no credential storage in this implementation.

The app-local keyboard enters text only into the application search field.
The tested Weston 14 session advertised `zwp_input_method_v1` and
`zwp_text_input_manager_v1`. It did not advertise text-input v3,
input-method v2 or virtual-keyboard v1. Evaluate Weston’s own input panel
for compatible clients, then make a protocol matrix using Squeekboard,
Maliit, GTK and Foot before selecting a system-wide backend.
[Weston source](https://github.com/wayland-mirror/weston/blob/main/README.md)

The installed Weston desktop session is configured with locking disabled,
and the tested registry did not advertise `ext_session_lock_manager_v1`.
A future lock must own compositor surfaces and input during authentication.
Integrate PAM through a minimal trusted component, then verify independent
Wayland clients, VT switching, session restart and recovery before making
a security claim. This increment provides no lock-screen control.
[Wayland session-lock specification](https://gitlab.freedesktop.org/wayland/wayland-protocols/-/blob/main/staging/ext-session-lock/ext-session-lock-v1.xml)

Notifications use the shell's session bus. The server accepts bounded plain
text, holds up to 32 active items and associates replacements and client
dismissals with the authenticated unique bus sender. Display names are
client-provided labels. Shell users can dismiss entries and suppress unread
indicators with Do Not Disturb. Persistent history, expiry, notification
categories, lock-screen privacy, and clients outside the shell's session bus
remain follow-up work. Client-provided actions are ignored.
[Desktop Notifications specification](https://specifications.freedesktop.org/notification/latest/)

## Security foundation integration

Keep the shell unprivileged. Use an approved typed client that queries
`rea-core` for enrollment-scoped status and delegates networking to
`rea-networkd` only when the foundation authorizes its activation. The
receiving service must resolve a D-Bus peer's credentials and enrollment
generation from trusted records and check each permission. Never translate
drawer IDs into account identities or let UI state authorize access.

Have an approved service own process isolation and resource limits. Expose
typed application and session IDs, bounded audit events and read-only
telemetry with explicit provenance. Keep device identity material and
authentication secrets in a native secure-storage service. Stage the
interfaces independently from the UI and test unauthorized peers, stale
generations, cancellation and quarantine before enabling a privileged feature.
