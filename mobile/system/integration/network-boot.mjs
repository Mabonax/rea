import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { mkdtemp, realpath, readFile, writeFile, open } from "node:fs/promises";
import { join, isAbsolute } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn } from "node:child_process";
import { hashFile } from "../../../experiments/mobile-linux/build-executor.mjs";
import {
  requireArtifact,
  diskLimit,
  kernelLimit,
  persistentQemuArguments,
} from "../../../experiments/mobile-linux/persistent/qemu.mjs";

const exec = promisify(execFile);
const asset = (name) => fileURLToPath(new URL(name, import.meta.url));
const maxLog = 4 * 1024 * 1024;
function quote(path) {
  if (/[\r\n"\\]/u.test(path)) throw new Error("Unsupported debugfs path");
  return '"' + path + '"';
}
async function stage(disk, source, target) {
  for (const op of [
    `write ${quote(source)} ${target}`,
    `set_inode_field ${target} uid 0`,
    `set_inode_field ${target} gid 0`,
    `set_inode_field ${target} mode 0100755`,
  ]) {
    const { stderr } = await exec("debugfs", ["-w", "-R", op, disk]);
    if (stderr.trim().split("\n").length !== 1) throw new Error(stderr.trim());
  }
}
// Strict, bounded serial evidence. Never treat arbitrary log text as counters.
export function resourceEvidence(lines) {
  const evidence = {};
  const expected = ["cpu", "pids", "memory", "io_write", "io_read"];
  for (const line of lines) {
    if (!line.trimStart().startsWith("REA_RESOURCE_COUNTER")) continue;
    const match =
      /^REA_RESOURCE_COUNTER (cpu|pids|memory|io_write|io_read) ([0-9]{1,16}) ([0-9]{1,16})$/u.exec(
        line,
      );
    if (!match) return null;
    const [, name, first, last] = match;
    const before = Number(first),
      after = Number(last);
    if (
      name !== expected[Object.keys(evidence).length] ||
      !Number.isSafeInteger(before) ||
      !Number.isSafeInteger(after) ||
      after <= before
    )
      return null;
    if (name.startsWith("io_") && after - before < 4194304) return null;
    evidence[name] = { before, after, delta: after - before };
  }
  return expected.every((name) => Object.hasOwn(evidence, name))
    ? evidence
    : null;
}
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
export function classifyNetworkBoot(serial, code, failure = null) {
  const lines = serial.split(/\r?\n/u);
  const indexes = markers.map((marker) => lines.indexOf(marker));
  const marker = indexes.at(-1);
  const ordered = indexes.every(
    (index, i) =>
      index >= 0 &&
      lines.lastIndexOf(markers[i]) === index &&
      (i === 0 || index > indexes[i - 1]),
  );
  const malformedMarker = lines.some(
    (line) =>
      /^REA_(?:NETWORK|APP_NETWORK|ENROLLED)_/u.test(line.trimStart()) &&
      !markers.includes(line),
  );
  const resources = resourceEvidence(lines);
  const counterMarkers = [
    "REA_ENROLLED_CPU_THROTTLED",
    "REA_ENROLLED_PIDS_DENIED",
    "REA_ENROLLED_MEMORY_OOM_OK",
    "REA_ENROLLED_IO_ACCOUNTING_OK",
    "REA_ENROLLED_IO_ACCOUNTING_OK",
  ];
  const counterNames = ["cpu", "pids", "memory", "io_write", "io_read"];
  const counterOrder = counterNames.every((name, i) => {
    const index = lines.findIndex((line) =>
      line.startsWith("REA_RESOURCE_COUNTER " + name + " "),
    );
    const previous =
      i === 0
        ? lines.indexOf("REA_ENROLLED_RESOURCE_LIMITS_OK")
        : i === 4
          ? lines.findIndex((line) =>
              line.startsWith("REA_RESOURCE_COUNTER io_write "),
            )
          : lines.indexOf(counterMarkers[i - 1]);
    return index > previous && index < lines.indexOf(counterMarkers[i]);
  });
  const crashStart = lines.indexOf("REA_ENROLLED_CRASH_LIVE_FLOW");
  const timings = lines.filter((line) =>
    line.trimStart().startsWith("REA_CRASH_ISOLATION_UPTIME"),
  );
  const timing =
    timings.length === 1 &&
    /^REA_CRASH_ISOLATION_UPTIME ([0-9]{1,8}\.[0-9]{2}) ([0-9]{1,8}\.[0-9]{2})$/u.exec(
      timings[0],
    );
  const timingIndex = lines.indexOf(timings[0]);
  const crashIsolationMs =
    timing &&
    timingIndex > crashStart &&
    timingIndex < marker &&
    Number(timing[2]) >= Number(timing[1])
      ? Math.round((Number(timing[2]) - Number(timing[1])) * 1000)
      : null;
  const poweroff = lines.findIndex((line) =>
    /^\[\s*[0-9]+\.[0-9]+\] reboot: Power down$/u.test(line),
  );
  return {
    accepted:
      code === 0 &&
      !failure &&
      resources !== null &&
      counterOrder &&
      ordered &&
      !malformedMarker &&
      crashIsolationMs !== null &&
      poweroff > marker &&
      !lines.some((line) => /Kernel panic - not syncing:/u.test(line)),
    exit_code: code,
    failure,
    resource_counters: resources,
    crash_isolation_ms: crashIsolationMs,
    marker_observed: marker >= 0,
    observed_markers: markers.filter((_, i) => indexes[i] >= 0),
    graceful_poweroff_observed: poweroff > marker && marker >= 0,
  };
}
async function boot(kernel, disk, logPath) {
  const args = persistentQemuArguments({ kernel, disk, network: "off" });
  args[args.length - 1] += " init=/rea-network-init rea.network-fixture=1";
  const log = await open(logPath, "wx", 0o600);
  const chunks = [];
  let bytes = 0,
    failure = null;
  try {
    const code = await new Promise((resolve) => {
      const child = spawn("qemu-system-aarch64", args, {
        stdio: ["ignore", "pipe", "pipe"],
      });
      const stop = (reason) => {
        failure = reason;
        child.kill("SIGKILL");
      };
      const timer = setTimeout(() => stop("QEMU timeout"), 240000);
      const capture = (chunk) => {
        if (failure) return;
        bytes += chunk.length;
        if (bytes > maxLog) return stop("Serial output limit exceeded");
        chunks.push(chunk);
      };
      child.stdout.on("data", capture);
      child.stderr.on("data", capture);
      child.once("error", (err) => {
        failure = err.message;
      });
      child.once("close", (code) => {
        clearTimeout(timer);
        resolve(code);
      });
    });
    const data = Buffer.concat(chunks);
    await log.writeFile(data);
    return classifyNetworkBoot(data.toString(), code, failure);
  } finally {
    await log.close();
  }
}
async function stageNetworkFixture(disk, rules, report) {
  await stage(disk, asset("./network-fixture.sh"), "/rea-network-fixture");
  await stage(disk, asset("./network-init.sh"), "/rea-network-init");
  await stage(
    disk,
    asset("./application-network-fixture.sh"),
    "/rea-application-network-fixture",
  );
  report.rules_sha256 = {};
  for (const mode of ["allow", "stale"]) {
    const path = join(rules, mode + ".nft");
    await requireArtifact(path, 16384);
    report.rules_sha256[mode] = await hashFile(path, 16384);
    await stage(disk, path, "/rea-app-" + mode + ".nft");
  }
  const session = join(rules, "enrolled_network_session");
  await requireArtifact(session, 32 * 1024 * 1024);
  const elf = await exec("aarch64-linux-gnu-readelf", [
    "-h",
    "-l",
    "-d",
    session,
  ]);
  if (
    !/Machine:\s+AArch64/u.test(elf.stdout) ||
    /INTERP|\(NEEDED\)/u.test(elf.stdout)
  )
    throw new Error("Expected static ARM64 session executable");
  report.enrolled_session_sha256 = await hashFile(session, 32 * 1024 * 1024);
  await stage(disk, session, "/rea-enrolled-network-session");
  for (const [source, target] of [
    ["./enrolled-network-session.sh", "/rea-enrolled-network-session.sh"],
    ["../guest/rea-enroll-app", "/rea-enroll-app"],
    ["../guest/rea-networkctl", "/rea-networkctl"],
  ])
    await stage(disk, asset(source), target);
}
async function main() {
  const [flag, baseline, output, rules, ...extra] = process.argv.slice(2);
  if (
    flag !== "--execute" ||
    extra.length ||
    ![baseline, output, rules].every(
      (p) => typeof p === "string" && isAbsolute(p),
    )
  )
    throw new Error(
      "Usage: network-boot.mjs --execute PREPARED_PACKAGE OUTPUT_ROOT RULES_DIRECTORY",
    );
  const kernel = join(baseline, "Image"),
    source = join(baseline, "rootfs.ext4");
  await requireArtifact(kernel, kernelLimit);
  await requireArtifact(source, diskLimit);
  const manifest = JSON.parse(
    await readFile(join(baseline, "build-manifest.json"), "utf8"),
  );
  const kernelHash = await hashFile(kernel, kernelLimit);
  const diskHash = await hashFile(source, diskLimit);
  if (
    kernelHash !== manifest.kernel.sha256 ||
    diskHash !== manifest.disk.sha256
  )
    throw new Error("Baseline artifact digest mismatch");
  const work = await mkdtemp(join(await realpath(output), "rea-network-"));
  console.log(work);
  const report = {
    schema_version: 1,
    status: "running",
    kernel_sha256: kernelHash,
    seed_disk_sha256: diskHash,
    network: "off",
    application_enforcement: "not_tested",
  };
  const save = () =>
    writeFile(
      join(work, "network-report.json"),
      JSON.stringify(report, null, 2) + "\n",
    );
  await save();
  try {
    const disk = join(work, "trial.ext4");
    await exec("cp", ["--reflink=auto", "--sparse=always", source, disk]);
    if ((await hashFile(disk, diskLimit)) !== diskHash)
      throw new Error("Trial copy digest mismatch");
    await stageNetworkFixture(disk, rules, report);
    const log = join(work, "serial.log");
    report.boot = await boot(kernel, disk, log);
    report.serial_sha256 = await hashFile(log, maxLog);
    if (!report.boot.accepted)
      throw new Error("Network fixture runtime failed; inspect serial.log");
    const fsck = await exec("e2fsck", ["-f", "-n", disk]);
    await writeFile(join(work, "fsck.log"), fsck.stdout + fsck.stderr);
    if (
      (await hashFile(source, diskLimit)) !== diskHash ||
      (await hashFile(kernel, kernelLimit)) !== kernelHash
    )
      throw new Error("Protected artifact changed");
    report.status = "fixture_runtime_verified";
    report.application_enforcement =
      "synthetic_uid_packets_and_enrolled_session_lifecycle_verified";
  } catch (err) {
    report.status = "failed";
    report.failure = err.message;
    throw err;
  } finally {
    await save();
  }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === process.argv[1]) {
  main().catch((err) => {
    console.error(err.message);
    process.exitCode = 1;
  });
}
