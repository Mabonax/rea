# Phase 22.6 — disposable Linux transport

Adds a concrete transport primitive for a single isolated namespace
pair. Commands use absolute executables, fixed arguments, timeouts and
a cleared environment. The client link stays down until compiler rules
are installed and three default-drop chains are observed. Cleanup
disconnects before deleting owned namespaces. The caller must hold the
fixture lock and stop/reap all namespace processes before cleanup.

This is not a complete SessionDriver: process ownership, server-side
policy, full rule readback, partial failure recovery, and integration
with the supervisor remain outstanding. It is not installed or invoked
by the production launcher. No runtime or compile result is claimed.
