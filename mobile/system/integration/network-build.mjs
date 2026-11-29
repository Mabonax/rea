import { executeKernelBuild } from "../../../experiments/mobile-linux/build-executor.mjs";
import {
  bootstrapForeign,
  assemblePersistentSystem,
} from "../../../experiments/mobile-linux/persistent/build.mjs";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import {
  mkdtemp,
  realpath,
  readFile,
  mkdir,
  writeFile,
  copyFile,
} from "node:fs/promises";
import { join, isAbsolute } from "node:path";
import { fileURLToPath } from "node:url";
import { hashFile } from "../../../experiments/mobile-linux/build-executor.mjs";
import {
  checkEffectiveConfig,
  createBuildPlan,
} from "../../../experiments/mobile-linux/build-plan.mjs";
const run = promisify(execFile);
async function buildSessionFixture(work, rules) {
  await mkdir(rules);
  const policyRoot = fileURLToPath(new URL("../", import.meta.url));
  for (const mode of ["allow", "stale"]) {
    const generated = await run(
      "cargo",
      [
        "run",
        "--locked",
        "--quiet",
        "-p",
        "rea-policy",
        "--example",
        "network_fixture_rules",
        "--",
        mode,
        "42001",
      ],
      { cwd: policyRoot, timeout: 300000, maxBuffer: 16384 },
    );
    await writeFile(join(rules, mode + ".nft"), generated.stdout, {
      flag: "wx",
      mode: 0o600,
    });
  }
  await run(
    "cargo",
    [
      "build",
      "--locked",
      "--release",
      "--target",
      "aarch64-unknown-linux-gnu",
      "-p",
      "rea-policy",
      "--example",
      "enrolled_network_session",
    ],
    { cwd: policyRoot, timeout: 300000, maxBuffer: 1024 * 1024 },
  );
  const metadata = await run(
    "cargo",
    ["metadata", "--locked", "--no-deps", "--format-version", "1"],
    { cwd: policyRoot, timeout: 30000 },
  );
  const binary = join(
    JSON.parse(metadata.stdout).target_directory,
    "aarch64-unknown-linux-gnu/release/examples/enrolled_network_session",
  );
  const staged = join(rules, "enrolled_network_session");
  await copyFile(binary, staged);
  const elf = await run("aarch64-linux-gnu-readelf", [
    "-h",
    "-l",
    "-d",
    staged,
  ]);
  if (
    !/Machine:\s+AArch64/u.test(elf.stdout) ||
    /INTERP|\(NEEDED\)/u.test(elf.stdout)
  )
    throw new Error("Expected static ARM64 session executable");
  await writeFile(join(work, "enrolled-session-elf.log"), elf.stdout);
  return hashFile(staged, 32 * 1024 * 1024);
}

async function buildGuest(options) {
  await mkdir(options.work);
  await bootstrapForeign({
    work: options.work,
    keyring: options.keyring,
    profile: "network-fixture",
  });
  const built = await assemblePersistentSystem(options);
  const staged = join(options.work, "Image");
  await copyFile(options.kernel, staged);
  if ((await hashFile(staged)) !== options.kernelSha256)
    throw new Error("Guest kernel copy mismatch");
  return built.acceptance;
}

async function main() {
  const [flag, inputPath, source, archive, keyring, output, ...extra] =
    process.argv.slice(2);
  if (
    flag !== "--execute" ||
    extra.length ||
    ![inputPath, source, archive, keyring, output].every(
      (p) => typeof p === "string" && isAbsolute(p),
    )
  )
    throw new Error(
      "Usage: network-build.mjs --execute INPUT SOURCE ARCHIVE KEYRING OUTPUT_ROOT",
    );
  const input = JSON.parse(await readFile(inputPath, "utf8"));
  if (input.target !== "qemu-arm64-virt-network-fixture")
    throw new Error("Network fixture target required");
  const plan = createBuildPlan(input);
  const work = await mkdtemp(
    join(await realpath(output), "rea-network-build-"),
  );
  console.log(work);
  const report = {
    schema_version: 1,
    status: "running",
    target: plan.target,
    completed: [],
  };
  const save = () =>
    writeFile(
      join(work, "pipeline-report.json"),
      JSON.stringify(report, null, 2) + "\n",
    );
  await save();
  try {
    const rules = join(work, "rules");
    report.enrolled_session_sha256 = await buildSessionFixture(work, rules);
    report.completed.push(
      "application_rules_compiled",
      "enrolled_session_compiled",
    );
    await save();
    const kernel = await executeKernelBuild(input, {
      approved: true,
      kernelSource: source,
      kernelArchive: archive,
      outputRoot: work,
    });
    const image = join(kernel.work, kernel.manifest.artifacts.Image.path);
    const out = join(kernel.work, "out");
    const config = await readFile(join(out, ".config"), "utf8");
    if (checkEffectiveConfig(plan, config).status !== "requirements_met")
      throw new Error("Network kernel requirements unmet");
    const release = (
      await readFile(join(out, "include/config/kernel.release"), "utf8")
    ).trim();
    report.completed.push("kernel_compiled");
    report.kernel = kernel.manifest;
    await save();
    const guest = join(work, "guest");
    report.persistence = await buildGuest({
      work: guest,
      keyring,
      kernel: image,
      kernelOutput: out,
      kernelRelease: release,
      kernelSha256: kernel.manifest.artifacts.Image.sha256,
      capacity: 2048,
    });
    report.completed.push("guest_built");
    await save();
    const script = fileURLToPath(
      new URL("./network-boot.mjs", import.meta.url),
    );
    const result = await run(
      process.execPath,
      [script, "--execute", guest, work, rules],
      { timeout: 300000, maxBuffer: 1024 * 1024 },
    );
    await writeFile(
      join(work, "network-runner.log"),
      result.stdout + result.stderr,
    );
    report.completed.push(
      "network_fixture_passed",
      "synthetic_uid_fixture_passed",
      "enrolled_session_fixture_passed",
    );
    report.status = "fixture_runtime_verified";
  } catch (e) {
    report.status = "failed";
    report.failure = e.message;
    throw e;
  } finally {
    await save();
  }
}
main().catch((e) => {
  console.error(e.message);
  process.exitCode = 1;
});
