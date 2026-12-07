import { tmpdir } from "node:os";
import { once } from "node:events";
import { spawn } from "node:child_process";
import { readFile, lstat, mkdtemp, rm } from "node:fs/promises";
import { join, resolve, dirname, isAbsolute } from "node:path";
import { pathToFileURL } from "node:url";
import { requireArtifact, diskLimit, kernelLimit, persistentQemuArguments } from "../persistent/qemu.mjs";
import { checkEffectiveConfig, graphicsRequirements } from "../build-plan.mjs";
export { graphicsRequirements };

export function phoneEnvironment(snapshotDirectory) {
  return { ...process.env, TMPDIR: snapshotDirectory };
}



export function phoneArguments({kernel, disk, memory = 2048, display = "gtk", acceptance = false, inputAcceptance = false, qmpSocket}) {
  if (!["gtk", "sdl"].includes(display)) throw new TypeError("Unsupported display");
  if (typeof inputAcceptance !== "boolean" || (inputAcceptance && !acceptance)) throw new TypeError("Invalid input acceptance flag");
  if (typeof acceptance !== "boolean") throw new TypeError("Invalid acceptance flag");
  const args = persistentQemuArguments({kernel, disk, memory, network: "off"});
  args[args.indexOf("-display") + 1] = display;
  args[args.indexOf("-append") + 1] += " rea.virtual-phone=1";
  if (acceptance) args[args.indexOf("-append") + 1] += " rea.graphics-accept=1";
  else args[args.indexOf("-append") + 1] += " rea.shell=1";
  if (inputAcceptance) args[args.indexOf("-append") + 1] += " rea.graphics-input=1";
  // GPU and input require the modern VirtIO MMIO transport.
  args.push("-global", "virtio-mmio.force-legacy=false");
  args.push("-device", "virtio-gpu-pci,xres=720,yres=1280", "-device", "virtio-tablet-pci",
    "-device", "virtio-keyboard-pci");
  // A disposable raw-disk snapshot: no changes to the supplied base disk.
  const start = args.indexOf("-blockdev");
  args.splice(start, 4, "-drive",
    "file=" + disk.replaceAll(",", ",,") + ",format=raw,if=none,id=rea-root,snapshot=on");
  if (qmpSocket !== undefined) {
    if (typeof qmpSocket !== "string" || !isAbsolute(qmpSocket) || !/^\/[a-zA-Z0-9_./-]+$/u.test(qmpSocket) || Buffer.byteLength(qmpSocket) > 100) throw new TypeError("Invalid QMP socket path");
    args.push("-qmp", "unix:" + qmpSocket + ",server=on,wait=off");
  }
  return args;
}

async function main() {
  const [directory, display = "gtk", qmpSocket, ...extra] = process.argv.slice(2);
  if (!directory || extra.length) throw new Error("Usage: node launch.mjs BUNDLE [gtk|sdl [QMP_SOCKET]]");
  const kernel = join(resolve(directory), "Image");
  const disk = join(resolve(directory), "rootfs.ext4");
  const config = join(resolve(directory), "effective.config");
  await requireArtifact(kernel, kernelLimit);
  await requireArtifact(disk, diskLimit);
  await requireArtifact(config, 8 * 1024 * 1024);
  const check = checkEffectiveConfig({configuration: graphicsRequirements}, await readFile(config, "utf8"));
  if (check.status !== "requirements_met")
    throw new Error("Graphics kernel requirements unmet: " + JSON.stringify(check.mismatches));
  if (qmpSocket !== undefined) {
    const parent = await lstat(dirname(qmpSocket));
    if (!parent.isDirectory() || parent.uid !== process.getuid() || (parent.mode & 0o077) !== 0) throw new Error("QMP requires a private user-owned directory");
    try { await lstat(qmpSocket); throw new Error("QMP socket already exists"); } catch (error) { if (error.code !== "ENOENT") throw error; }
  }
  const snapshotDirectory = await mkdtemp(join(tmpdir(), "rea-phone-disk-"));
  try {
    const args = phoneArguments({kernel, disk, display, qmpSocket});
    const child = spawn("qemu-system-aarch64", args, {
      stdio: "inherit",
      env: phoneEnvironment(snapshotDirectory),
    });
    const [code] = await once(child, "close");
    process.exitCode = code ?? 1;
  } finally {
    await rm(snapshotDirectory, {recursive: true, force: true});
  }
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href)
  main().catch(error => { console.error(error.message); process.exitCode = 1; });
