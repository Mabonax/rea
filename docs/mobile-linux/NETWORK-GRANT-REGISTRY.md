# Phase 22.1 — trusted network grant reader

Based on f60221f7d, preserving the supervisor's backend ownership and
offline launcher. One endpoint per application, stored as a root-owned
regular single-link file named by application ID in a trusted directory.
Record format: UID GENERATION IPV4 PORT connect-tcp. The reader bounds
record size and count, refuses symlinks and writable metadata, rejects
malformed snapshots, and checks exact current enrollment and verified UID.
The caller must hold the enrollment lock and provide a trusted directory
with root-controlled ancestry. Missing storage is an error. No grant
writer, privileged backend, IPC or launcher integration is enabled here.
Tests cover parsing and absent enrollment; runtime acceptance is pending.
