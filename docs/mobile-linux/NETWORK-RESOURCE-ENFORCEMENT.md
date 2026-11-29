# Phase 22.19 — bounded resource enforcement probes

The disposable guest runs three independent, journal-bound cgroups.
The CPU probe spins for two seconds and requires an increase in
cpu.stat nr_throttled. The task probe attempts at most forty threads
under the 32-task ceiling and requires an increase in pids.events max.
The memory probe touches at most 192 MiB in a group capped at 128 MiB
with no swap, and requires SIGKILL status and a local oom_kill counter
increase. The external recovery parent remains outside each group.
Each probe has a 15-second timeout and two-second kill grace. Recovery
must succeed before its marker is emitted.

The acceptance gate now requires twenty ordered markers. This is test
code, not a production resource policy. No host stress test was run.
Rust formatting, compilation, shell syntax and ARM64 runtime acceptance
are outstanding; latest visible GitHub Actions runs predate Phase 22.
