import { spawn } from "node:child_process";
import { lstat } from "node:fs/promises";
import { isAbsolute, join, resolve } from "node:path";
import { pathToFileURL } from "node:url";

const mib = 1024 * 1024;
export const diskLimit = 8192 * mib;
export const kernelLimit = 128 * mib;

export async function requireArtifact(path, max) {
  if (typeof path !== "string" || !isAbsolute(path))
    throw new TypeError("Expected absolute artifact path");
  const stats = await lstat(path);
  if (
    !stats.isFile() ||
    stats.nlink !== 1 ||
    stats.size < 1 ||
    stats.size > max
  ) {
    throw new Error("Expected bounded, single-link regular artifact: " + path);
  }
  return stats;
}

export function persistentQemuArguments({
  kernel,
  disk,
  memory = 1024,
  network = "off",
  boot = "normal",
  token,
  kernelRelease,
}) {
  if (
    !Number.isInteger(memory) ||
    memory < 512 ||
    memory > 4096 ||
    !["off", "restricted"].includes(network) ||
    !["normal", "bootstrap", "provision", "write", "read"].includes(boot)
  ) {
    throw new TypeError("Invalid persistent QEMU options");
  }
  const accepting = boot === "write" || boot === "read";
  if (boot !== "normal" && network !== "off")
    throw new TypeError("Maintenance boots require networking off");
  if (
    accepting &&
    (!/^[0-9a-f]{32}$/u.test(token ?? "") ||
      !/^[a-zA-Z0-9_.+-]{1,64}$/u.test(kernelRelease ?? ""))
  )
    throw new TypeError("Invalid acceptance boot identity");
  if (
    ![kernel, disk].every(
      (path) =>
        typeof path === "string" && isAbsolute(path) && !path.includes("\0"),
    )
  ) {
    throw new TypeError("Expected absolute kernel and disk paths");
  }
  const extra =
    boot === "bootstrap"
      ? " init=/usr/local/sbin/rea-bootstrap"
      : boot === "provision"
        ? " init=/bin/sh"
        : accepting
          ? ` rea.accept=1 rea.phase=${boot} rea.token=${token} rea.kernel=${kernelRelease}`
          : "";
  return [
    "-machine",
    "virt",
    "-cpu",
    "cortex-a57",
    "-smp",
    "2",
    "-m",
    memory + "M",
    "-accel",
    "tcg",
    "-display",
    "none",
    "-serial",
    "stdio",
    "-monitor",
    "none",
    ...(network === "off"
      ? ["-nic", "none"]
      : [
          "-netdev",
          "user,id=rea-net,restrict=on",
          "-device",
          "virtio-net-device,netdev=rea-net",
        ]),
    "-blockdev",
    JSON.stringify({ driver: "file", filename: disk, "node-name": "rea-file" }),
    "-blockdev",
    "driver=raw,file=rea-file,node-name=rea-root",
    "-device",
    "virtio-blk-device,drive=rea-root",
    "-no-reboot",
    "-kernel",
    kernel,
    "-append",
    "console=ttyAMA0 root=/dev/vda rootfstype=ext4 rootwait rw panic=1" + extra,
  ];
}

async function launch() {
  const [directory, memory = "1024", mode = "off", ...extra] =
    process.argv.slice(2);
  if (
    !directory ||
    extra.length ||
    !["off", "restricted", "provision"].includes(mode)
  ) {
    throw new Error(
      "Usage: node qemu.mjs DIRECTORY [MEMORY_MIB [off|restricted|provision]]",
    );
  }
  const kernel = join(resolve(directory), "Image");
  const disk = join(resolve(directory), "rootfs.ext4");
  await requireArtifact(kernel, kernelLimit);
  await requireArtifact(disk, diskLimit);
  const child = spawn(
    "qemu-system-aarch64",
    persistentQemuArguments({
      kernel,
      disk,
      memory: Number(memory),
      network: mode === "restricted" ? mode : "off",
      boot: mode === "provision" ? mode : "normal",
    }),
    { stdio: "inherit" },
  );
  child.once("error", (error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
  child.once("exit", (code) => {
    process.exitCode = code ?? 1;
  });
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href
) {
  launch().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
