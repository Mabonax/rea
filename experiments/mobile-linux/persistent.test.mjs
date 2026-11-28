import test from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtemp, mkdir, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createBuildPlan, checkEffectiveConfig } from "./build-plan.mjs";
import {
  assemblePersistentSystem,
  createExt4Disk,
  validateDiskCapacity,
} from "./persistent/build.mjs";
import {
  persistentQemuArguments,
  requireArtifact,
} from "./persistent/qemu.mjs";
import { classifyPersistentBoot } from "./persistent/verify.mjs";
import { hashFile } from "./build-executor.mjs";

const kernelRelease = "6.12.0";
const token = "a".repeat(32);
const pinned = { revision: "a".repeat(40), archive_sha256: "b".repeat(64) };
const kernel = "/tmp/Image";
const disk = "/tmp/root,fs.ext4";

test("persistent plan mandates built-in filesystem, virtual device and systemd options", () => {
  const base = {
    schema_version: 1,
    jobs: 4,
    virtio_extras: false,
    kernel: pinned,
  };
  const old = createBuildPlan({
    ...base,
    target: "qemu-arm64-virt",
    busybox: pinned,
  });
  const plan = createBuildPlan({
    ...base,
    target: "qemu-arm64-virt-persistent",
  });
  for (const option of [
    "EXT4_FS",
    "VIRTIO_BLK",
    "VIRTIO_MMIO",
    "DEVTMPFS_MOUNT",
    "PROC_FS",
    "SYSFS",
    "TMPFS",
    "CGROUPS",
    "USER_NS",
    "UNIX",
    "VIRTIO_NET",
  ]) {
    assert.equal(plan.configuration["CONFIG_" + option], "y");
  }
  assert.equal(old.configuration.CONFIG_EXT4_FS, undefined);
  assert.equal(old.boot.memory_mib, 512);
  assert.equal(plan.boot.memory_mib, 1024);
  assert.equal(
    checkEffectiveConfig(plan, plan.fragment).status,
    "requirements_met",
  );
  assert.deepEqual(
    checkEffectiveConfig(
      plan,
      plan.fragment.replace("CONFIG_EXT4_FS=y", "CONFIG_EXT4_FS=m"),
    ).mismatches,
    [{ key: "CONFIG_EXT4_FS", expected: "y", actual: "m" }],
  );
  assert.throws(
    () => createBuildPlan({ ...base, target: "physical" }),
    /Invalid pinned/,
  );
});

test("persistent QEMU disables networking by default and restricts the opt-in profile", () => {
  const args = persistentQemuArguments({ kernel, disk });
  assert.equal(args[args.indexOf("-nic") + 1], "none");
  assert.equal(args[args.indexOf("-m") + 1], "1024M");
  assert.equal(JSON.parse(args[args.indexOf("-blockdev") + 1]).filename, disk);
  assert.match(args.at(-1), /root=\/dev\/vda rootfstype=ext4/u);
  assert.ok(!args.includes("-initrd"));
  const network = persistentQemuArguments({
    kernel,
    disk,
    memory: 1536,
    network: "restricted",
  });
  assert.ok(network.includes("user,id=rea-net,restrict=on"));
  assert.ok(network.includes("virtio-net-device,netdev=rea-net"));
  for (const invalid of [
    { memory: 4097 },
    { disk: "relative" },
    { network: "public" },
    { boot: "read", token: "wrong" },
    { boot: "provision", network: "restricted" },
  ]) {
    assert.throws(
      () => persistentQemuArguments({ kernel, disk, ...invalid }),
      TypeError,
    );
  }
});

test("boot report requires identity, matching phase, complete markers and clean shutdown", () => {
  const opts = { boot: "read", token, kernelRelease, exitCode: 0 };
  const serial = `REA_SYSTEM_OK ${token} ${kernelRelease}\r\nREA_PERSISTENCE_OK ${token}\r\nREA_SERVICE_STOPPED\r\n[ 12.3] reboot: Power down\r\n`;
  const bootstrap = "REA_BOOTSTRAP_OK\n[   10.0] reboot: Power down\n";
  assert.equal(
    classifyPersistentBoot(bootstrap, { boot: "bootstrap", exitCode: 0 }),
    true,
  );
  assert.equal(
    classifyPersistentBoot("REA_BOOTSTRAP_OK\n", {
      boot: "bootstrap",
      exitCode: 0,
    }),
    false,
  );
  assert.equal(classifyPersistentBoot(serial, opts), true);
  assert.equal(classifyPersistentBoot(serial.trimEnd(), opts), false);
  assert.equal(classifyPersistentBoot(serial, { ...opts, exitCode: 1 }), false);
  assert.equal(
    classifyPersistentBoot(serial, { ...opts, boot: "write" }),
    false,
  );
  assert.equal(
    classifyPersistentBoot(serial, { ...opts, token: "b".repeat(32) }),
    false,
  );
  assert.equal(
    classifyPersistentBoot(serial + "Kernel panic - not syncing: test\n", opts),
    false,
  );
  assert.equal(
    classifyPersistentBoot(
      serial.replace("REA_SERVICE_STOPPED", "xREA_SERVICE_STOPPED"),
      opts,
    ),
    false,
  );
});

test("persistent storage rejects invalid bounds and unsafe artifacts", async () => {
  for (const invalid of [0, 767, 8193, "1024", 1024.5])
    assert.throws(() => validateDiskCapacity(invalid), TypeError);
  assert.equal(validateDiskCapacity(8192), 8 * 1024 ** 3);
  const work = await mkdtemp(join(tmpdir(), "rea-storage-safety-"));
  try {
    const original = join(work, "original");
    const alias = join(work, "alias");
    await writeFile(original, "payload");
    await symlink(original, alias);
    await assert.rejects(requireArtifact(alias, 1024), /regular artifact/u);
    await assert.rejects(requireArtifact(original, 2), /regular artifact/u);
    await assert.rejects(hashFile(alias));
    await assert.rejects(
      assemblePersistentSystem({
        work,
        kernel: original,
        kernelSha256: "0".repeat(64),
      }),
      /Kernel digest mismatch/u,
    );
  } finally {
    await rm(work, { recursive: true, force: true });
  }
});

const diskTools = ["fakeroot", "mke2fs", "e2fsck", "debugfs"].every(
  (command) =>
    spawnSync("sh", ["-c", 'command -v "$1"', "sh", command]).status === 0,
);
test(
  "storage generator creates a checked ext4 image and refuses to overwrite it",
  { skip: !diskTools && "requires e2fsprogs and fakeroot" },
  async () => {
    const work = await mkdtemp(join(tmpdir(), "rea-storage-fixture-"));
    try {
      const root = join(work, "guest");
      await mkdir(root);
      await writeFile(join(root, "test-file"), "REA storage fixture\n");
      const image = await createExt4Disk({ work, root, capacity: 768 });
      assert.equal(
        (await requireArtifact(image, 768 * 1024 ** 2)).size,
        768 * 1024 ** 2,
      );
      const contents = spawnSync("debugfs", ["-R", "cat /test-file", image], {
        encoding: "utf8",
      });
      assert.equal(contents.stdout, "REA storage fixture\n");
      await assert.rejects(createExt4Disk({ work, root, capacity: 768 }), {
        code: "EEXIST",
      });
    } finally {
      await rm(work, { recursive: true, force: true });
    }
  },
);

test("persistence accepts observed serial getty reset only before exact stop marker", () => {
  const opts = { boot: "read", token, kernelRelease, exitCode: 0 };
  const prefix = "\x1b[!p\x1b]104\x07\x1b[?7h\x1b[6n\x1b[32766;32766H\x1b[6n";
  const serial = `REA_SYSTEM_OK ${token} ${kernelRelease}\r\nREA_PERSISTENCE_OK ${token}\r\n${prefix}REA_SERVICE_STOPPED\r\n[ 21.862760] reboot: Power down\r\n`;
  assert.equal(classifyPersistentBoot(serial, opts), true);
  assert.equal(classifyPersistentBoot(serial.replace(prefix, "untrusted "), opts), false);
  assert.equal(classifyPersistentBoot(serial.replace("REA_SERVICE_STOPPED", "REA_SERVICE_STOPPED_EXTRA"), opts), false);
  assert.equal(classifyPersistentBoot(serial.replace(prefix, prefix + "x"), opts), false);
  assert.equal(classifyPersistentBoot(serial, {...opts, exitCode: 1}), false);
});
