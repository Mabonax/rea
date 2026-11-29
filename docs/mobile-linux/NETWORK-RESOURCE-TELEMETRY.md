# Phase 22.20 — resource acceptance telemetry

The guest emits three structured counter records (CPU throttle events,
task-limit denials, local OOM kills), each carrying before and after
values. The host parses exact ordered records, rejects malformed,
duplicate, unsafe integer or non-increasing values, and stores the
counter values and deltas in network-report.json under
boot.resource_counters. All twenty existing markers remain mandatory;
missing telemetry prevents acceptance.

These counters measure the bounded acceptance workload, not continuous
production monitoring or live smartphone telemetry. Compile, shell
syntax, Node test execution and ARM64 runtime verification remain pending.
