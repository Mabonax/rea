import { spawn } from "node:child_process";
import { readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { requireArtifact, diskLimit, kernelLimit, persistentQemuArguments } from "../persistent/qemu.mjs";
import { checkEffectiveConfig, graphicsRequirements } from "../build-plan.mjs";
export { graphicsRequirements };



export function phoneArguments({kernel, disk, memory = 2048, display = "gtk", acceptance = false}) {
  if (!["gtk", "sdl"].includes(display)) throw new TypeError("Unsupported display");
  if (typeof acceptance !== "boolean") throw new TypeError("Invalid acceptance flag");
  const args = persistentQemuArguments({kernel, disk, memory, network: "off"});
  args[args.indexOf("-display") + 1] = display;
  args[args.indexOf("-append") + 1] += " rea.virtual-phone=1";
  if (acceptance) args[args.indexOf("-append") + 1] += " rea.graphics-accept=1";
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
