# Phase 22.18 — fixture resource governance

The offline cgroup hierarchy requires cpu, memory and pids controllers.
Each created session group receives a 128 MiB memory limit, zero swap,
half of one CPU equivalent (50 ms per 100 ms period), and a 32-task
limit. Values are read back before launching the supervisor or the
containment probe. The runtime gate requires
REA_ENROLLED_RESOURCE_LIMITS_OK after successful containment cleanup.

These are fixture engineering defaults, not production application
quotas. This checks configuration readback, not resource exhaustion
behaviour. Storage I/O governance is not implemented; it requires
device-aware policy. The launcher PID interpolation defect from the
prior commit is corrected. Kernel prerequisites and full runtime
verification remain required.
