import { execFile } from "node:child_process";
import { createWriteStream } from "node:fs";
import {
  chmod,
  copyFile,
  lstat,
  mkdir,
  mkdtemp,
  open,
  readFile,
  readdir,
  realpath,
  writeFile,
} from "node:fs/promises";
import { isAbsolute, join, resolve } from "node:path";
import { finished } from "node:stream/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import { promisify } from "node:util";
import { hashFile } from "../build-executor.mjs";
import { bootAndCapture, verifyPersistence } from "./verify.mjs";
import { diskLimit, kernelLimit, requireArtifact } from "./qemu.mjs";

const runFile = promisify(execFile);
const asset = (name) => fileURLToPath(new URL(name, import.meta.url));
const mib = 1024 * 1024;
export const debianMirror = "https://deb.debian.org/debian";
const include = "systemd-sysv,dbus,iproute2,ca-certificates,sudo,kmod,udev";

export function validateDiskCapacity(mibCapacity) {
  if (
    !Number.isInteger(mibCapacity) ||
    mibCapacity < 768 ||
    mibCapacity > diskLimit / mib
  ) {
    throw new TypeError(
      "Disk capacity must be an integer between 768 and 8192 MiB",
    );
  }
  return mibCapacity * mib;
}

function validateMirror(mirror) {
  if (
    mirror !== debianMirror &&
    !/^https:\/\/snapshot\.debian\.org\/archive\/debian\/[0-9]{8}T[0-9]{6}Z$/u.test(
      mirror,
    )
  ) {
    throw new TypeError(
      "Use the Debian archive or a timestamped Debian snapshot",
    );
  }
}

async function logged(
  command,
  args,
  logPath,
  { timeout = 90_000, env = process.env } = {},
) {
  const log = createWriteStream(logPath, { flags: "wx", mode: 0o600 });
  const flushed = finished(log);
  try {
    const child = execFile(command, args, { timeout, maxBuffer: 8 * mib, env });
    child.stdout.pipe(log, { end: false });
    child.stderr.pipe(log, { end: false });
    const code = await new Promise((resolve, reject) => {
      child.once("error", reject);
      child.once("close", resolve);
    });
    if (code !== 0)
      throw new Error(
        command + " failed (exit " + code + "), inspect " + logPath,
      );
  } finally {
    log.end();
    await flushed;
  }
}

// Debootstrap's dependency resolver does not expand all of the GTK
// introspection dependencies or select a D-Bus session provider.
const profilePackages = {
  baseline: [],
  "network-fixture": ["nftables", "python3"],
  "virtual-phone": [
    "weston",
    "libgl1-mesa-dri",
    "librsvg2-common",
    "libpam-systemd",
    "libinput10",
    "fonts-dejavu-core",
    "wayland-utils",
    "python3",
    "python3-gi",
    "gir1.2-gtk-4.0",
    "gir1.2-freedesktop",
    "dbus-user-session",
    "foot",
  ],
};

export async function bootstrapForeign({
  work,
  keyring,
  mirror = debianMirror,
  cache,
  profile = "baseline",
}) {
  if (!["baseline", "network-fixture", "virtual-phone"].includes(profile)) throw new TypeError("Invalid bootstrap profile");
  validateMirror(mirror);
  await requireArtifact(await realpath(keyring), 8 * mib);
  const root = join(work, "foreign-root");
  await mkdir(root, { mode: 0o755 });
  await mkdir(join(root, "etc"));
  await writeFile(join(root, "etc/fstab"), "/dev/vda / ext4 defaults 0 1\n", {
    flag: "wx",
  });
  const args = [
    process.env.REA_DEBOOTSTRAP ?? "debootstrap",
    "--arch=arm64",
    "--variant=minbase",
    "--foreign",
    "--force-check-sig",
    "--keyring=" + keyring,
    "--include=" + [include, ...profilePackages[profile]].join(","),
  ];
  if (cache) {
    if (!isAbsolute(cache) || !(await lstat(cache)).isDirectory())
      throw new TypeError("Invalid Debian package cache");
    args.push("--cache-dir=" + cache);
  }
  await logged(
    "fakeroot",
    ["-s", join(work, "fakeroot.state"), ...args, "trixie", root, mirror],
    join(work, "foreign.log"),
    {
      timeout: 1_800_000,
      env: { ...process.env, TAR_OPTIONS: "--no-same-owner" },
    },
  );
  await chmod(root, 0o755);
  return root;
}

export async function createExt4Disk({
  work,
  root,
  capacity = 1024,
  fakerootState,
}) {
  const size = validateDiskCapacity(capacity);
  if (
    !isAbsolute(work) ||
    !isAbsolute(root) ||
    !(await lstat(root)).isDirectory()
  ) {
    throw new TypeError("Expected absolute output and root tree directories");
  }
  const disk = join(work, "rootfs.ext4");
  const handle = await open(disk, "wx", 0o600);
  try {
    await handle.truncate(size);
  } finally {
    await handle.close();
  }
  await logged(
    "fakeroot",
    [
      ...(fakerootState ? ["-i", fakerootState] : []),
      "mke2fs",
      "-q",
      "-F",
      "-t",
      "ext4",
      "-L",
      "rea-root",
      "-d",
      root,
      disk,
    ],
    join(work, "mkfs.log"),
  );
  if ((await requireArtifact(disk, diskLimit)).size !== size)
    throw new Error("Unexpected ext4 disk capacity");
  await logged("e2fsck", ["-f", "-n", disk], join(work, "fsck-initial.log"));
  return disk;
}

async function installGuestFiles(root, profile) {
  const usr = join(root, "usr");
  if ((await realpath(usr)) !== usr)
    throw new Error("Unexpected Debian usr location");
  const local = join(usr, "local");
  await mkdir(local, { recursive: true });
  if ((await realpath(local)) !== local)
    throw new Error("Unexpected Debian usr/local location");
  for (const [source, dest, mode] of [
    ["bootstrap-guest.sh", "sbin/rea-bootstrap", 0o755],
    ["acceptance-guest.sh", "libexec/rea-persistence", 0o755],
    ["rea-persistence.service", "share/rea/rea-persistence.service", 0o644],
    ["rea-stop-probe.service", "share/rea/rea-stop-probe.service", 0o644],
    ...(profile === "virtual-phone" ? [
      ["../virtual-phone/rea-virtual-phone.service", "share/rea/rea-virtual-phone.service", 0o644],
      ["../virtual-phone/weston.ini", "share/rea/weston.ini", 0o644],
      ["../virtual-phone/seatd.conf", "share/rea/seatd.conf", 0o644],
      ["../virtual-phone/rea-shell.py", "libexec/rea-shell.py", 0o644],
      ["../virtual-phone/notifications.py", "libexec/notifications.py", 0o644],
      ["../virtual-phone/preferences.py", "libexec/preferences.py", 0o644],
      ["../virtual-phone/app_registry.py", "libexec/app_registry.py", 0o644],
      ["../virtual-phone/shell_data.py", "libexec/shell_data.py", 0o644],
      ["../virtual-phone/rea-shell.css", "share/rea/rea-shell.css", 0o644],
      ["../virtual-phone/rea-shell.service", "share/rea/rea-shell.service", 0o644],
      ["../virtual-phone/accept-graphics.sh", "libexec/rea-accept-graphics", 0o755],
      ["../virtual-phone/input_probe.py", "libexec/rea-input-probe.py", 0o644],
      ["../virtual-phone/rea-graphics-acceptance.service", "share/rea/rea-graphics-acceptance.service", 0o644],
    ] : []),
  ]) {
    const path = join(local, dest);
    const parent = resolve(path, "..");
    await mkdir(parent, { recursive: true });
    if ((await realpath(parent)) !== parent)
      throw new Error("Unexpected guest asset directory");
    const contents = await readFile(asset(source));
    await writeFile(path, contents, { flag: "wx", mode });
  }
}

async function installModuleIndex(root, work, kernelRelease, kernelOutput) {
  if (
    !/^[a-zA-Z0-9_.+-]{1,64}$/u.test(kernelRelease) ||
    ["..", "."].includes(kernelRelease) ||
    !isAbsolute(kernelOutput)
  ) {
    throw new TypeError(
      "Expected a kernel output tree and a valid kernel release",
    );
  }
  const base = join(root, "usr/lib");
  if ((await realpath(base)) !== base)
    throw new Error("Unexpected Debian usr/lib location");
  const modules = join(base, "modules");
  await mkdir(modules, { recursive: true });
  if ((await realpath(modules)) !== modules)
    throw new Error("Unexpected guest modules directory");
  const release = join(modules, kernelRelease);
  await mkdir(release);
  const hashes = {};
  for (const file of ["modules.builtin", "modules.builtin.modinfo"]) {
    const source = join(kernelOutput, file);
    await requireArtifact(source, 8 * mib);
    await copyFile(source, join(release, file));
    hashes[file] = await hashFile(join(release, file), 8 * mib);
  }
  // The Image build includes the built-ins but does not ship loadable modules.
  await writeFile(join(release, "modules.order"), "", { flag: "wx" });
  await logged("depmod", ["-b", root, kernelRelease], join(work, "depmod.log"));
  return hashes;
}

async function packageProvenance(root, work, keyring) {
  const lists = join(root, "var/lib/apt/lists");
  const releases = (await readdir(lists)).filter((name) =>
    name.endsWith("_dists_trixie_InRelease"),
  );
  if (releases.length !== 1)
    throw new Error("Expected one signed Debian archive Release");
  const release = join(work, "debian-trixie.InRelease");
  await copyFile(join(lists, releases[0]), release);
  await logged(
    "gpgv",
    ["--keyring", keyring, release],
    join(work, "release-signature.log"),
  );
  const archives = join(root, "var/cache/apt/archives");
  const names = (await readdir(archives))
    .filter((name) => name.endsWith(".deb"))
    .sort();
  if (!names.length || names.length > 512)
    throw new Error("Unexpected Debian bootstrap package count");
  const packages = [];
  for (const name of names) {
    const path = join(archives, name);
    packages.push({ archive: name, sha256: await hashFile(path, 128 * mib) });
  }
  return { release_sha256: await hashFile(release, mib), packages };
}

export async function assemblePersistentSystem({
  work,
  keyring,
  kernel,
  kernelOutput,
  kernelRelease,
  kernelSha256,
  capacity = 1024,
  mirror = debianMirror,
  profile = "baseline",
}) {
  if (!["baseline", "virtual-phone"].includes(profile)) throw new TypeError("Invalid assembly profile");
  if (profile === "virtual-phone" && capacity < 4096) throw new TypeError("Virtual phone requires at least 4096 MiB disk");
  validateMirror(mirror);
  validateDiskCapacity(capacity);
  await requireArtifact(kernel, kernelLimit);
  if ((await hashFile(kernel, kernelLimit)) !== kernelSha256)
    throw new Error("Kernel digest mismatch");
  const root = join(work, "foreign-root");
  const provenance = await packageProvenance(root, work, keyring);
  await installGuestFiles(root, profile);
  const moduleIndex = await installModuleIndex(
    root,
    work,
    kernelRelease,
    kernelOutput,
  );
  const disk = await createExt4Disk({
    work,
    root,
    capacity,
    fakerootState: join(work, "fakeroot.state"),
  });
  const bootstrap = await bootAndCapture(
    { kernel, disk, boot: "bootstrap" },
    join(work, "bootstrap-serial.log"),
  );
  await writeFile(
    join(work, "bootstrap-report.json"),
    JSON.stringify(bootstrap, null, 2) + "\n",
    { flag: "wx" },
  );
  if (!bootstrap.accepted)
    throw new Error(
      "Debian ARM64 guest bootstrap failed, inspect bootstrap-serial.log",
    );
  await logged("e2fsck", ["-f", "-n", disk], join(work, "fsck-final.log"));
  const diskHash = await hashFile(disk, diskLimit);
  const { stdout: status } = await runFile(
    "debugfs",
    ["-R", "cat /var/lib/dpkg/status", disk],
    { maxBuffer: 4 * mib },
  );
  if (!/^Package: systemd$/mu.test(status))
    throw new Error("Missing configured Debian systemd package");
  await writeFile(join(work, "debian-package-status"), status, { flag: "wx" });
  const manifest = {
    schema_version: 1,
    target: profile === "virtual-phone" ? "qemu-arm64-virt-graphics" : "qemu-arm64-virt-persistent",
    status: "disk_built",
    userspace: {
      distribution: "Debian",
      release: "13",
      suite: "trixie",
      architecture: "arm64",
      mirror,
      ...provenance,
    },
    kernel: {
      release: kernelRelease,
      sha256: kernelSha256,
      builtin_index: moduleIndex,
    },
    disk: { format: "raw/ext4", capacity_mib: capacity, sha256: diskHash },
  };
  await writeFile(
    join(work, "build-manifest.json"),
    JSON.stringify(manifest, null, 2) + "\n",
    { flag: "wx" },
  );
  const testDisk = join(work, "acceptance.ext4");
  await logged(
    "cp",
    ["--reflink=auto", "--sparse=always", "--no-clobber", disk, testDisk],
    join(work, "clone.log"),
  );
  if ((await hashFile(testDisk, diskLimit)) !== diskHash)
    throw new Error("Acceptance disk digest mismatch");
  const acceptance = await verifyPersistence({
    kernel,
    disk: testDisk,
    outputRoot: work,
    kernelRelease,
    approved: true,
  });
  if ((await hashFile(disk, diskLimit)) !== diskHash)
    throw new Error("Base disk changed during acceptance");
  await logged(
    "e2fsck",
    ["-f", "-n", testDisk],
    join(work, "fsck-acceptance.log"),
  );
  return { work, manifest, acceptance };
}

async function cli() {
  const [
    flag,
    outputRoot,
    kernel,
    kernelOutput,
    kernelRelease,
    kernelSha256,
    keyring,
    capacity = "1024",
    mirror = debianMirror,
    profile = "baseline",
    ...extra
  ] = process.argv.slice(2);
  if (
    flag !== "--execute" ||
    extra.length ||
    ![outputRoot, kernel, kernelOutput, keyring].every(
      (path) => typeof path === "string" && isAbsolute(path),
    )
  ) {
    throw new Error(
      "Usage: node build.mjs --execute OUTPUT_ROOT IMAGE KERNEL_OUTPUT KERNEL_RELEASE IMAGE_SHA256 DEBIAN_KEYRING [CAPACITY_MIB [MIRROR [baseline|virtual-phone]]]",
    );
  }
  validateDiskCapacity(Number(capacity));
  if (!["baseline", "virtual-phone"].includes(profile) || (profile === "virtual-phone" && Number(capacity) < 4096)) throw new TypeError("Invalid assembly profile or disk capacity");
  validateMirror(mirror);
  const work = await mkdtemp(join(await realpath(outputRoot), "rea-debian-"));
  console.log(work);
  await bootstrapForeign({
    work,
    keyring,
    mirror,
    cache: process.env.REA_DEBIAN_CACHE,
    profile,
  });
  console.log(
    JSON.stringify(
      await assemblePersistentSystem({
        work,
        keyring,
        kernel,
        kernelOutput,
        kernelRelease,
        kernelSha256,
        capacity: Number(capacity),
        mirror,
        profile,
      }),
      null,
      2,
    ),
  );
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href
) {
  cli().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
