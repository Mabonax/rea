import { execFile, spawn } from "node:child_process";
import { constants } from "node:fs";
import {
  copyFile,
  lstat,
  mkdir,
  mkdtemp,
  open,
  readFile,
  realpath,
  writeFile,
} from "node:fs/promises";
import { isAbsolute, join } from "node:path";
import { fileURLToPath } from "node:url";
import { promisify } from "node:util";
import { hashFile } from "../../../experiments/mobile-linux/build-executor.mjs";
import {
  diskLimit,
  kernelLimit,
  persistentQemuArguments,
  requireArtifact,
} from "../../../experiments/mobile-linux/persistent/qemu.mjs";

const run = promisify(execFile);
const assets = (name) => fileURLToPath(new URL(name, import.meta.url));
const logLimit = 4 * 1024 * 1024;
const guestFiles = [
  "install.sh",
  "rea-enroll-app",
  "rea-networkctl",
  "rea-appctl",
  "rea-app-run",
  "rea-app@.service",
  "rea-core.service",
  "org.realinux.Mobile1.conf",
  "config.schema.json",
];

function quoted(path) {
  if (/[\r\n"\\]/u.test(path)) throw new Error("Unsupported debugfs path");
  return '"' + path + '"';
}

async function writeGuest(disk, source, destination, mode = "0100644") {
  for (const operation of [
    `write ${quoted(source)} ${destination}`,
    `set_inode_field ${destination} uid 0`,
    `set_inode_field ${destination} gid 0`,
    `set_inode_field ${destination} mode ${mode}`,
  ]) {
    const { stderr } = await run("debugfs", ["-w", "-R", operation, disk]);
    if (stderr.trim().split("\n").length !== 1) throw new Error(stderr.trim());
  }
}

async function verifyFs(disk, log) {
  const { stdout, stderr } = await run("e2fsck", ["-f", "-n", disk]);
  await writeFile(log, stdout + stderr, { flag: "wx" });
}

async function boot(kernel, disk, command, serialLog, markers, shutdown) {
  const args = persistentQemuArguments({ kernel, disk });
  args[args.length - 1] += " " + command;
  const log = await open(serialLog, "wx", 0o600);
  const chunks = [];
  let size = 0;
  let failure = null;
  let writes = Promise.resolve();
  try {
    const exitCode = await new Promise((settle) => {
      const child = spawn("qemu-system-aarch64", args, {
        stdio: ["ignore", "pipe", "pipe"],
      });
      function stop(reason) {
        failure = reason;
        child.kill("SIGKILL");
      }
      const timeout = setTimeout(() => stop("QEMU timed out"), 150_000);
      function capture(chunk) {
        if (failure) return;
        size += chunk.length;
        if (size > logLimit) return stop("QEMU output limit exceeded");
        chunks.push(chunk);
        writes = writes
          .then(() => log.writeFile(chunk))
          .catch((error) => stop(error.message));
      }
      child.stdout.on("data", capture);
      child.stderr.on("data", capture);
      child.once("error", (error) => {
        failure = error.message;
      });
      child.once("close", (code) => {
        clearTimeout(timeout);
        settle(code);
      });
    });
    await writes;
    const lines = Buffer.concat(chunks).toString().split(/\r?\n/u).slice(0, -1);
    const expected = markers.map((marker) => lines.indexOf(marker));
    const power = lines.findIndex((line) =>
      line.endsWith("reboot: " + shutdown),
    );
    const accepted =
      exitCode === 0 &&
      !failure &&
      !lines.some((line) =>
        /Kernel panic - not syncing:|^REA_PHASE17_FAILED /u.test(line),
      ) &&
      expected.every(
        (index, i) =>
          index >= 0 && index < power && (i === 0 || index > expected[i - 1]),
      );
    return {
      accepted,
      exit_code: exitCode,
      failure,
      serial_sha256: await hashFile(serialLog, logLimit),
      markers,
    };
  } finally {
    await log.close();
  }
}

async function main() {
  const [flag, baseline, binaries, output, ...extra] = process.argv.slice(2);
  if (
    flag !== "--execute" ||
    extra.length ||
    ![baseline, binaries, output].every(
      (p) => typeof p === "string" && isAbsolute(p),
    )
  ) {
    throw new Error(
      "Usage: node run.mjs --execute V02_PACKAGE ARM64_BIN_DIR OUTPUT_PARENT (absolute paths)",
    );
  }
  const kernel = join(baseline, "Image");
  const sourceDisk = join(baseline, "rootfs.ext4");
  const previous = JSON.parse(
    await readFile(join(baseline, "build-manifest.json"), "utf8"),
  );
  await requireArtifact(kernel, kernelLimit);
  await requireArtifact(sourceDisk, diskLimit);
  const kernelHash = await hashFile(kernel, kernelLimit);
  if (
    previous.kernel.release !== "6.12.0" ||
    kernelHash !== previous.kernel.sha256 ||
    (await hashFile(sourceDisk, diskLimit)) !== previous.disk.sha256
  )
    throw new Error("Unverified v0.2 base");
  const work = await mkdtemp(join(await realpath(output), "rea-phase17-"));
  console.log(work);
  const report = {
    schema_version: 1,
    status: "running",
    kernel_sha256: kernelHash,
    baseline_disk_sha256: previous.disk.sha256,
    binaries: {},
    boots: [],
  };
  const save = () =>
    writeFile(
      join(work, "runtime-report.json"),
      JSON.stringify(report, null, 2) + "\n",
      { mode: 0o600 },
    );
  await save();
  try {
    const seed = join(work, "rootfs.ext4");
    await run("cp", ["--reflink=auto", "--sparse=always", sourceDisk, seed]);
    const stage = join(work, "payload");
    await mkdir(stage, { mode: 0o700 });
    for (const name of ["rea-core", "rea-mobile"]) {
      const source = join(binaries, name);
      const metadata = await lstat(source);
      if (
        !metadata.isFile() ||
        metadata.size < 1 ||
        metadata.size > 32 * 1024 * 1024
      ) {
        throw new Error("Expected a bounded Cargo binary: " + source);
      }
      const staged = join(stage, name);
      await copyFile(source, staged, constants.COPYFILE_EXCL);
      const { stdout } = await run("aarch64-linux-gnu-readelf", [
        "-h",
        "-l",
        "-d",
        staged,
      ]);
      if (
        !/Machine:\s+AArch64/u.test(stdout) ||
        /INTERP|\(NEEDED\)/u.test(stdout)
      ) {
        throw new Error(name + " is not a static AArch64 ELF");
      }
      await writeFile(join(work, name + "-elf.log"), stdout);
      report.binaries[name] = await hashFile(staged, 32 * 1024 * 1024);
    }
    for (const name of guestFiles)
      await copyFile(assets("../guest/" + name), join(stage, name));
    const files = [...Object.keys(report.binaries), ...guestFiles];
    const sums = await Promise.all(
      files.map(
        async (name) => `${await hashFile(join(stage, name))}  ${name}`,
      ),
    );
    await writeFile(join(stage, "SHA256SUMS"), sums.join("\n") + "\n");
    const payload = join(work, "install.tar");
    await run("tar", ["-cf", payload, "-C", stage, "SHA256SUMS", ...files]);
    await writeGuest(seed, payload, "/rea-phase17.tar");
    await writeGuest(
      seed,
      assets("../guest/install-init.sh"),
      "/rea-phase17-init",
      "0100755",
    );
    const install = await boot(
      kernel,
      seed,
      "init=/rea-phase17-init rea.install=1",
      join(work, "install-serial.log"),
      ["REA_PHASE17_INSTALL_OK"],
      "Power down",
    );
    report.boots.push({ phase: "install", ...install });
    await save();
    if (!install.accepted) throw new Error("Guest installation failed");
    await verifyFs(seed, join(work, "seed-fsck.log"));
    const machine = await run("debugfs", ["-R", "cat /etc/machine-id", seed]);
    if (machine.stdout.trim() !== "uninitialized")
      throw new Error("Packaged disk contains a machine identity");
    for (const [name, guestPath] of [
      ["rea-core", "/usr/local/sbin/rea-core"],
      ["rea-mobile", "/usr/local/bin/rea-mobile"],
    ]) {
      const extracted = join(work, "installed-" + name);
      await run("debugfs", [
        "-R",
        `dump ${guestPath} ${quoted(extracted)}`,
        seed,
      ]);
      if ((await hashFile(extracted)) !== report.binaries[name])
        throw new Error("Installed ELF digest mismatch: " + name);
    }
    report.seed_disk_sha256 = await hashFile(seed, diskLimit);
    const trial = join(work, "trial.ext4");
    await run("cp", ["--reflink=auto", "--sparse=always", seed, trial]);
    await writeGuest(
      trial,
      assets("./check.sh"),
      "/usr/local/libexec/rea-phase17-check",
      "0100755",
    );
    await writeGuest(
      trial,
      assets("./check.service"),
      "/etc/systemd/system/rea-phase17-check.service",
    );
    const { stderr } = await run("debugfs", [
      "-w",
      "-R",
      "symlink /etc/systemd/system/multi-user.target.wants/rea-phase17-check.service ../rea-phase17-check.service",
      trial,
    ]);
    if (stderr.trim().split("\n").length !== 1) throw new Error(stderr.trim());
    for (const [phase, markers, shutdown] of [
      [
        "write",
        [
          "REA_PHASE17_SERVICE_OK",
          "REA_PHASE17_SECURITY_OK",
          "REA_APP_PERMISSIONS_OK",
          "REA_NETWORK_GRANTS_OK",
          "REA_LAUNCHER_OK",
          "REA_PHASE17_WRITTEN",
        ],
        "Restarting system",
      ],
      [
        "read",
        [
          "REA_PHASE17_SERVICE_OK",
          "REA_NETWORK_GRANTS_PERSISTED",
          "REA_LAUNCHER_PERSISTED",
          "REA_APP_PERMISSIONS_PERSISTED",
          "REA_PHASE17_PERSISTED_AND_STOPPED",
        ],
        "Power down",
      ],
    ]) {
      const result = await boot(
        kernel,
        trial,
        "rea.phase17=1 rea.stage=" + phase,
        join(work, phase + "-serial.log"),
        markers,
        shutdown,
      );
      report.boots.push({ phase, ...result });
      await save();
      if (!result.accepted)
        throw new Error("Guest acceptance failed: " + phase);
    }
    await verifyFs(trial, join(work, "trial-fsck.log"));
    if (
      (await hashFile(seed, diskLimit)) !== report.seed_disk_sha256 ||
      (await hashFile(sourceDisk, diskLimit)) !== previous.disk.sha256
    )
      throw new Error("A protected seed changed");
    report.status = "runtime_verified";
  } catch (error) {
    report.status = "failed";
    report.failure = error.message;
    throw error;
  } finally {
    await save();
  }
}

main().catch((error) => {
  console.error(error.message);
  process.exitCode = 1;
});
