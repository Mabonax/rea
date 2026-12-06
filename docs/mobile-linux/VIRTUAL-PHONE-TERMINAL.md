# VP-05.3 native Wayland terminal

The virtual-phone image installs foot, a native Wayland terminal emulator.
The Terminal tile opens a session-management page with Open terminal and
End terminal session. Foot starts a real interactive Bash session in the
rea user's home directory, without loading Bash profile or rc files.
The shell refuses root launches, uses fixed argv without shell interpolation,
and permits one tracked terminal process at a time. Closing the terminal
or typing exit ends the session; the home screen polls process status.
End session sends TERM to foot, then KILL after three seconds if necessary.
The shell also terminates the tracked process on orderly shutdown.

This is an external Wayland window, not an embedded terminal widget.
Weston window switching, keyboard focus and terminal rendering must be
tested in the real guest. Terminating foot does not guarantee termination
of detached shell descendants; the systemd service cgroup is the outer
lifecycle boundary on service stop. The terminal runs with ordinary rea
permissions and is not a separate application sandbox. No sudo or network
permissions are granted by this feature.

Rebuild the virtual-phone profile before launching. Package availability,
GTK interaction and live shell execution are not verified in this change.
