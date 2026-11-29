import { spawn } from "node:child_process";
import { copyFile, mkdtemp, chmod, rm } from "node:fs/promises";
import { constants } from "node:fs";
import { join, resolve } from "node:path";
import { tmpdir } from "node:os";
import { pathToFileURL } from "node:url";
import { persistentQemuArguments, requireArtifact, kernelLimit, diskLimit } from "../../experiments/mobile-linux/persistent/qemu.mjs";

export const profiles = Object.freeze({
  compact: Object.freeze({ memory: 1024, width: 720, height: 1280 }),
  "y7-class": Object.freeze({ memory: 3072, width: 720, height: 1520 }),
});

export function graphicalArguments(kernel, disk, profile = "compact") {
  if (!Object.hasOwn(profiles, profile)) throw new Error("Unknown profile");
  const { memory, width, height } = profiles[profile];
  const args = persistentQemuArguments({ kernel, disk, memory, network: "off" });
  args[args.indexOf("-display") + 1] = "gtk";
  args.push("-device", `virtio-gpu-device,xres=${width},yres=${height}`,
    "-device", "virtio-tablet-device", "-device", "virtio-keyboard-device");
  return args;
}

async function main() {
  const [approval, directory, profile = "compact", ...extra] = process.argv.slice(2);
  if (approval !== "--execute" || !directory || extra.length || !Object.hasOwn(profiles, profile))
    throw new Error("Usage: node mobile/emulator/launch.mjs --execute VERIFIED_PACKAGE [compact|y7-class]");
  if (process.platform !== "linux" || process.getuid?.() === 0)
    throw new Error("Use an unprivileged Linux desktop account");
  const source = resolve(directory);
  const kernel = join(source, "Image");
  const disk = join(source, "rootfs.ext4");
  await requireArtifact(kernel, kernelLimit);
  await requireArtifact(disk, diskLimit);
  const work = await mkdtemp(join(tmpdir(), "rea-emulator-"));
  try {
    const k = join(work, "Image"), d = join(work, "rootfs.ext4");
    await copyFile(kernel, k, constants.COPYFILE_EXCL);
    await copyFile(disk, d, constants.COPYFILE_EXCL);
    await chmod(k, 0o400);
    await chmod(d, 0o600);
    await requireArtifact(k, kernelLimit);
    await requireArtifact(d, diskLimit);
    const code = await new Promise((done, reject) => {
      const child = spawn("qemu-system-aarch64", graphicalArguments(k, d, profile),
        { stdio: "inherit", shell: false, cwd: work });
      const stop = () => child.kill("SIGTERM");
      process.once("SIGINT", stop);
      process.once("SIGTERM", stop);
      const cleanup = () => {
        process.removeListener("SIGINT", stop);
        process.removeListener("SIGTERM", stop);
      };
      child.once("error", error => { cleanup(); reject(error); });
      child.once("close", status => { cleanup(); done(status ?? 1); });
    });
    process.exitCode = code;
  } finally {
    await rm(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  main().catch(error => { console.error(error.message); process.exitCode = 1; });
}
