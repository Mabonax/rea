import test from "node:test";
import assert from "node:assert/strict";
import { graphicalArguments } from "./launch.mjs";

test("Y7-class profile preserves offline ARM64 boot and adds virtual input", () => {
  const args = graphicalArguments("/tmp/Image", "/tmp/rootfs.ext4", "y7-class");
  for (const [key, value] of [["-machine","virt"],["-m","3072M"],["-display","gtk"],["-nic","none"],["-monitor","none"]])
    assert.equal(args[args.indexOf(key)+1], value);
  assert.ok(args.includes("virtio-gpu-device,xres=720,yres=1520"));
  assert.ok(args.includes("virtio-tablet-device"));
  assert.ok(args.includes("virtio-keyboard-device"));
  assert.ok(!args.includes("-netdev"));
});

test("unknown profiles are rejected; compact is default", () => {
  assert.throws(() => graphicalArguments("/tmp/Image","/tmp/rootfs.ext4","unknown"));
  assert.ok(graphicalArguments("/tmp/Image","/tmp/rootfs.ext4").includes("1024M"));
});
