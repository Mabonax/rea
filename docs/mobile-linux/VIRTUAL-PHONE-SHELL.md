# VP-05.1 REA mobile home screen

The virtual-phone profile installs GTK4/PyGObject and a fullscreen Wayland
application running as rea. The interactive launcher adds rea.shell=1.
Acceptance boots omit this flag, preserving the previous compositor tests.

The initial home screen contains a live local clock, eight launcher tiles,
home navigation, read-only home-directory listing, actual kernel/architecture
and storage information, and an offline notice. Terminal, messaging, phone,
server and security are explicitly unavailable placeholders. This is a
fullscreen application on Weston, not yet a compositor-level mobile shell
or a security boundary. No fake battery or network measurements are shown.

Rebuild the guest using the virtual-phone profile and launch as documented
in VIRTUAL-PHONE-WAYLAND.md. GTK4, Weston, ARM64 boot and the UI have not
been runtime tested in this environment. No screenshot is claimed.
