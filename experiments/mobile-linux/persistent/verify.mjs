import { spawn } from "node:child_process";
import { randomBytes } from "node:crypto";
import { mkdtemp, open, realpath, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { hashFile } from "../build-executor.mjs";
import {
  diskLimit,
  kernelLimit,
  persistentQemuArguments,
  requireArtifact,
} from "./qemu.mjs";

const outputLimit = 4 * 1024 * 1024;

// Serial getty may reset the terminal immediately before the stop marker.
// Accept only the observed terminal-reset prefix, not arbitrary text or escapes.
const terminalReset = "\x1b[!p\x1b]104\x07\x1b[?7h\x1b[6n\x1b[32766;32766H\x1b[6n";
export function classifyPersistentBoot(
  output,
  { boot, token, kernelRelease, exitCode },
) {
  const lines = output
    .split(/\r?\n/u)
    .slice(0, -1)
    .map((line) => line.trimEnd());
  if (
    exitCode !== 0 ||
    lines.some((line) => /Kernel panic - not syncing:/u.test(line))
  )
    return false;
  if (boot === "bootstrap") {
    const marker = lines.indexOf("REA_BOOTSTRAP_OK");
    return (
      marker >= 0 &&
      !lines.includes("REA_BOOTSTRAP_FAILED") &&
      lines.findIndex((line) => line.endsWith('reboot: Power down')) > marker
    );
  }
  if (!["write", "read"].includes(boot)) return false;
  const event =
    boot === "write" ? "REA_PERSISTENCE_WRITTEN" : "REA_PERSISTENCE_OK";
  const shutdown =
    boot === "write" ? /reboot: Restarting system$/u : /reboot: Power down$/u;
  const system = lines.indexOf(`REA_SYSTEM_OK ${token} ${kernelRelease}`);
  const persistence = lines.indexOf(`${event} ${token}`);
  const stop = lines.findIndex((line) =>
    line === "REA_SERVICE_STOPPED" || line === terminalReset + "REA_SERVICE_STOPPED",
  );
  return (
    system >= 0 &&
    system < persistence &&
    persistence < stop &&
    lines.findIndex((line) => shutdown.test(line)) > stop
  );
}

export async function bootAndCapture(options, logPath) {
  const chunks = [];
  let size = 0;
  let failed;
  const args = persistentQemuArguments(options);
  const file = await open(logPath, "wx", 0o600);
  let writes = Promise.resolve();
  const result = await new Promise((resolve) => {
    const child = spawn("qemu-system-aarch64", args, {
      stdio: ["ignore", "pipe", "pipe"],
      detached: true,
    });
    const stop = (reason) => {
      failed = reason;
      if (child.pid) {
        try {
          process.kill(-child.pid, "SIGKILL");
        } catch (error) {
          if (error.code !== "ESRCH") child.kill("SIGKILL");
        }
      }
    };
    const timeout = setTimeout(
      () => stop("QEMU timed out"),
      options.boot === "bootstrap" ? 900_000 : 150_000,
    );
    function capture(chunk) {
      if (failed) return;
      if (size + chunk.length > outputLimit)
        return stop("QEMU output limit exceeded");
      size += chunk.length;
      chunks.push(chunk);
      writes = writes
        .then(() => file.writeFile(chunk))
        .catch((error) => stop(error.message));
    }
    child.stdout.on("data", capture);
    child.stderr.on("data", capture);
    child.once("error", (error) => {
      failed = error.message;
    });
    child.once("close", (code, signal) => {
      clearTimeout(timeout);
      resolve({ exit_code: code, signal });
    });
  });
  await writes;
  await file.close();
  const output = Buffer.concat(chunks);
  return {
    ...result,
    failure: failed ?? null,
    serial_sha256: await hashFile(logPath, outputLimit),
    accepted:
      !failed &&
      classifyPersistentBoot(output.toString(), {
        ...options,
        exitCode: result.exit_code,
      }),
  };
}

export async function verifyPersistence({
  kernel,
  disk,
  outputRoot,
  kernelRelease,
  approved,
}) {
  if (approved !== true)
    throw new Error("Explicit approval required to write the acceptance disk");
  const options = {
    kernel,
    disk,
    kernelRelease,
    token: randomBytes(16).toString("hex"),
  };
  persistentQemuArguments({ ...options, boot: "write" });
  await requireArtifact(kernel, kernelLimit);
  await requireArtifact(disk, diskLimit);
  const work = await mkdtemp(
    join(await realpath(outputRoot), "rea-persistence-"),
  );
  const report = {
    schema_version: 1,
    status: "running",
    target: "qemu-arm64-virt-persistent",
    kernel_release: kernelRelease,
    kernel_sha256: await hashFile(kernel, kernelLimit),
    disk_before_sha256: await hashFile(disk, diskLimit),
    token: options.token,
    boots: [],
  };
  const persist = () =>
    writeFile(
      join(work, "persistence-report.json"),
      JSON.stringify(report, null, 2) + "\n",
      { mode: 0o600 },
    );
  await persist();
  try {
    for (const phase of ["write", "read"]) {
      const log = join(work, phase + "-serial.log");
      const result = await bootAndCapture({ ...options, boot: phase }, log);
      report.boots.push({
        phase,
        serial_log: phase + "-serial.log",
        ...result,
      });
      await persist();
      if (!result.accepted)
        throw new Error(`Persistence ${phase} boot failed, inspect ${log}`);
    }
    report.disk_after_sha256 = await hashFile(disk, diskLimit);
    report.status = "persistence_verified";
    await persist();
    return { work, report };
  } catch (error) {
    report.status = "failed";
    report.failure = error.message;
    await persist();
    throw error;
  }
}
