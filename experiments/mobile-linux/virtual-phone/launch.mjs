import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { requireArtifact, diskLimit, kernelLimit, persistentQemuArguments } from "../persistent/qemu.mjs";
import { checkEffectiveConfig } from "../build-plan.mjs";

export const graphicsRequirements = Object.freeze({
  CONFIG_DRM: "y",
  CONFIG_DRM_VIRTIO_GPU: "y",
  CONFIG_INPUT: "y",
  CONFIG_INPUT_EVDEV: "y",
  CONFIG_VIRTIO_INPUT: "y",
  CONFIG_VT: "y",
  CONFIG_VT_CONSOLE: "y",
  CONFIG_DRM_FBDEV_EMULATION: "y",
});

export function phoneArguments({kernel, disk, memory = 2048, display = "gtk"}) {
  if (!["gtk", "sdl"].includes(display)) throw new TypeError("Unsupported display");
  const args = persistentQemuArguments({kernel, disk, memory, network: "off"});
  args[args.indexOf("-display") + 1] = display;
  args.push("-device", "virtio-gpu-device", "-device", "virtio-tablet-device",
    "-device", "virtio-keyboard-device");
  // A disposable raw-disk snapshot: no changes to the supplied base disk.
  const start = args.indexOf("-blockdev");
  args.splice(start, 4, "-drive",
    "file=" + disk.replaceAll(",", ",,") + ",format=raw,if=none,id=rea-root,snapshot=on");
  return args;
}

async function main() {
  const [directory, display = "gtk", ...extra] = process.argv.slice(2);
  if (!directory || extra.length) throw new Error("Usage: node launch.mjs BUNDLE [gtk|sdl]");
  const kernel = join(resolve(directory), "Image");
  const disk = join(resolve(directory), "rootfs.ext4");
  const config = join(resolve(directory), "effective.config");
  await requireArtifact(kernel, kernelLimit);
  await requireArtifact(disk, diskLimit);
  await requireArtifact(config, 8 * 1024 * 1024);
  const check = checkEffectiveConfig({configuration: graphicsRequirements}, await readFile(config, "utf8"));
  if (check.status !== "requirements_met")
    throw new Error("Graphics kernel requirements unmet: " + JSON.stringify(check.mismatches));
  const child = spawn("qemu-system-aarch64", phoneArguments({kernel, disk, display}), {stdio: "inherit"});
  child.once("error", error => { console.error(error.message); process.exitCode = 1; });
  child.once("exit", code => { process.exitCode = code ?? 1; });
}
if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href)
  main().catch(error => { console.error(error.message); process.exitCode = 1; });
