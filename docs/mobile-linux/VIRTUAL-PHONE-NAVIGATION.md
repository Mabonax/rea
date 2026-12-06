# VP-05.4 mobile navigation

The fullscreen shell now provides Back, Home and Recent controls, a quick
settings view with a session-local high contrast toggle, and a bounded
recently opened view list. Back returns from quick settings/recent views
to the prior screen or moves up a folder in Files. Recent reopens internal
views; it is not a compositor task switcher and does not focus external
Foot windows. High contrast changes only shell CSS, not system settings.
Network status is informational, not a radio control. No global on-screen
keyboard or real touch gesture recognition is included.

Rebuild the virtual-phone guest to install the updated shell. No runtime
tests were executed; GTK layout, contrast and navigation need guest testing.
