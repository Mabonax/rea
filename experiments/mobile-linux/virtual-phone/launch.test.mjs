import { test } from "node:test";
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { phoneArguments, graphicsRequirements } from "./launch.mjs";
import { checkEffectiveConfig } from "../build-plan.mjs";
const kernel = resolve("Image"), disk = resolve("disk,fixture.ext4");
test("offline graphical ARM64 launch with disposable disk", () => {
  const args = phoneArguments({kernel, disk});
  assert.equal(args[args.indexOf("-display")+1], "gtk");
  assert.equal(args[args.indexOf("-nic")+1], "none");
  assert.equal(args[args.indexOf("-machine")+1], "virt");
  assert.ok(args.includes("virtio-mmio.force-legacy=false"));
  assert.ok(args.includes("virtio-gpu-pci,xres=720,yres=1280"));
  assert.ok(args.includes("virtio-tablet-pci"));
  assert.ok(args.includes("virtio-keyboard-pci"));
  assert.ok(args.includes("file="+disk.replaceAll(",", ",,")+",format=raw,if=none,id=rea-root,snapshot=on"));
  assert.ok(!args.includes("-blockdev"));
  assert.ok(!args.includes("-netdev"));
});
test("SDL option and invalid input rejection", () => {
  assert.ok(phoneArguments({kernel,disk,display:"sdl"}).includes("sdl"));
  assert.throws(() => phoneArguments({kernel,disk,display:"vnc"}));
  assert.throws(() => phoneArguments({kernel,disk,memory:0}));
});
test("graphics requirements fail closed", () => {
  const config = Object.entries(graphicsRequirements).map(([k,v]) => k+"="+v).join("\n");
  assert.equal(checkEffectiveConfig({configuration:graphicsRequirements},config).status,"requirements_met");
  assert.equal(checkEffectiveConfig({configuration:graphicsRequirements},config.replace("CONFIG_DRM_VIRTIO_GPU=y","CONFIG_DRM_VIRTIO_GPU=m")).status,"requirements_unmet");
});
