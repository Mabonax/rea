import test from "node:test";
import assert from "node:assert/strict";
import { classifyNetworkBoot, resourceEvidence } from "./network-boot.mjs";
const markers = [
  "REA_NETWORK_ENDPOINT_OK",
  "REA_NETWORK_ESTABLISHED_REVOKED",
  "REA_NETWORK_NEW_CONNECTION_REVOKED",
  "REA_NETWORK_FIXTURE_OK",
  "REA_APP_NETWORK_UID_OK",
  "REA_APP_NETWORK_STALE_OK",
  "REA_APP_NETWORK_FIXTURE_OK",
  "REA_ENROLLED_PACKET_UID_OK",
  "REA_ENROLLED_SESSION_RUNNING",
  "REA_ENROLLED_FLOWS_REVOKED",
  "REA_ENROLLED_SESSION_REVOKED",
  "REA_ENROLLED_SESSION_FIXTURE_OK",
  "REA_ENROLLED_RECOVERY_OK",
  "REA_ENROLLED_OWNER_CRASH_RECOVERED",
  "REA_ENROLLED_JOURNAL_OK",
  "REA_ENROLLED_CGROUP_OK",
  "REA_ENROLLED_RESOURCE_LIMITS_OK",
  "REA_ENROLLED_CPU_THROTTLED",
  "REA_ENROLLED_PIDS_DENIED",
  "REA_ENROLLED_MEMORY_OOM_OK",
  "REA_ENROLLED_IO_ACCOUNTING_OK",
  "REA_ENROLLED_CRASH_LIVE_FLOW",
  "REA_ENROLLED_SUPERVISOR_CRASH_RECOVERED",
];
const counters = [
  "REA_RESOURCE_COUNTER cpu 0 5",
  "REA_RESOURCE_COUNTER pids 0 1",
  "REA_RESOURCE_COUNTER memory 0 1",
  "REA_RESOURCE_COUNTER io_write 0 4194304",
  "REA_RESOURCE_COUNTER io_read 0 4194304",
];
const serial = [
  ...markers.flatMap((marker) => {
    const index = [
      "REA_ENROLLED_CPU_THROTTLED",
      "REA_ENROLLED_PIDS_DENIED",
      "REA_ENROLLED_MEMORY_OOM_OK",
    ].indexOf(marker);
    if (index >= 0) return [counters[index], marker];
    if (marker === "REA_ENROLLED_IO_ACCOUNTING_OK")
      return [...counters.slice(3), marker];
    if (marker === "REA_ENROLLED_CRASH_LIVE_FLOW")
      return [marker, "REA_CRASH_ISOLATION_UPTIME 12.00 12.03"];
    return [marker];
  }),
  "[ 12.3] reboot: Power down",
  "",
].join("\n");
test("requires all three fixtures and clean shutdown", () => {
  assert.equal(classifyNetworkBoot(serial, 0).accepted, true);
  for (const marker of markers)
    assert.equal(
      classifyNetworkBoot(serial.replace(marker, "missing"), 0).accepted,
      false,
    );
  assert.equal(classifyNetworkBoot(serial, 1).accepted, false);
  assert.equal(
    classifyNetworkBoot(
      serial.replace("[ 12.3] reboot: Power down", "text reboot: Power down"),
      0,
    ).accepted,
    false,
  );
  assert.equal(classifyNetworkBoot(serial, 0, "timeout").accepted, false);
  assert.equal(
    classifyNetworkBoot(serial + "REA_NETWORK_FAILED\n", 0).accepted,
    false,
  );
  assert.equal(
    classifyNetworkBoot(
      serial
        .replace(markers[4], markers[5])
        .replace(
          markers[5] + "\n" + markers[5],
          markers[5] + "\n" + markers[4],
        ),
      0,
    ).accepted,
    false,
  );
});

test("requires ordered positive safe-integer resource counter evidence", () => {
  const evidence = resourceEvidence(counters);
  assert.deepEqual(evidence, {
    cpu: { before: 0, after: 5, delta: 5 },
    pids: { before: 0, after: 1, delta: 1 },
    memory: { before: 0, after: 1, delta: 1 },
    io_write: { before: 0, after: 4194304, delta: 4194304 },
    io_read: { before: 0, after: 4194304, delta: 4194304 },
  });
  for (const invalid of [
    counters.slice(1),
    [...counters.slice(0, 4), "REA_RESOURCE_COUNTER io_read 0 1"],
    [...counters, counters[0]],
    [...counters].reverse(),
    [counters[0].replace("0 5", "5 5"), ...counters.slice(1)],
    [counters[0].replace("0 5", "0 9007199254740992"), ...counters.slice(1)],
    [counters[0] + " trailing", ...counters.slice(1)],
  ])
    assert.equal(resourceEvidence(invalid), null);
  assert.equal(
    classifyNetworkBoot(serial.replace(counters[0], "missing"), 0).accepted,
    false,
  );
});

test("rejects duplicate markers and telemetry after its acceptance marker", () => {
  assert.equal(
    classifyNetworkBoot(
      serial.replace(markers[0], markers[0] + "\n" + markers[0]),
      0,
    ).accepted,
    false,
  );
  assert.equal(
    classifyNetworkBoot(
      serial.replace(
        counters[0] + "\nREA_ENROLLED_CPU_THROTTLED",
        "REA_ENROLLED_CPU_THROTTLED\n" + counters[0],
      ),
      0,
    ).accepted,
    false,
  );
  assert.equal(
    classifyNetworkBoot(
      serial.replace(
        "REA_ENROLLED_CPU_THROTTLED\n" + counters[1],
        counters[1] + "\nREA_ENROLLED_CPU_THROTTLED",
      ),
      0,
    ).accepted,
    false,
  );
});

test("rejects malformed evidence even when valid records are present", () => {
  for (const line of [
    markers[0] + " trailing",
    " " + markers[0],
    " " + counters[0],
    "REA_NETWORK_ENDPOINT_0K",
    "REA_ENROLLED_RECOVERY_QUARANTINED",
  ]) {
    assert.equal(classifyNetworkBoot(serial + line + "\n", 0).accepted, false);
  }
  assert.equal(
    classifyNetworkBoot(serial + counters[0] + " trailing", 0).accepted,
    false,
  );
});

test("requires bounded, ordered guest uptime evidence after the live flow", () => {
  const timing = "REA_CRASH_ISOLATION_UPTIME 12.00 12.03";
  assert.equal(classifyNetworkBoot(serial, 0).crash_isolation_ms, 30);
  for (const invalid of [
    "",
    timing + "\n" + timing,
    timing.replace("12.03", "11.99"),
  ]) {
    assert.equal(
      classifyNetworkBoot(serial.replace(timing, invalid), 0).accepted,
      false,
    );
  }
});
