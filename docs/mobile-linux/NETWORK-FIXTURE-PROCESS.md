# Phase 22.7 — fixed process ownership and server isolation

The disposable transport installs default-drop rules on both sides and
accepts only the fixture endpoint 10.77.20.2:8443. It can start a fixed
non-forking sleep probe with the exact bound enrollment identity and
no capabilities, supplementary groups or privilege escalation. It
checks procfs credentials and network namespace identity before
acknowledging the probe. The owned Child is retained until reaped.
Cleanup refuses to delete namespaces containing remaining processes.

This is not an arbitrary application launcher, packet probe or complete
SessionDriver. The caller must hold the fixture lock and explicitly
clean up on all failure paths; crash recovery, full rule readback and
partial command failure ownership remain open. No production networking
is enabled. Compilation and guest runtime verification remain pending.
