import test from "node:test";
import assert from "node:assert/strict";
import { createBuildPlan } from "../../../experiments/mobile-linux/build-plan.mjs";
import { networkKernelPlan, checkNetworkKernel } from "./network-kernel.mjs";
const input={schema_version:1,target:"qemu-arm64-virt-persistent",kernel:{revision:"a".repeat(40),archive_sha256:"b".repeat(64)},jobs:2,virtio_extras:false};
test("network fixture requires built-in drivers without altering baseline plan",()=>{
 const p=networkKernelPlan(input);
 assert.deepEqual(p,createBuildPlan({...input,target:"qemu-arm64-virt-network-fixture"}));
 assert.equal(createBuildPlan(input).configuration.CONFIG_VETH,undefined);
 assert.equal(p.configuration.CONFIG_EXT4_FS,"y");
 assert.equal(p.configuration.CONFIG_NF_TABLES_INET,"y");
 assert.equal(p.configuration.CONFIG_VETH,"y");
 assert.equal(p.boot.network,"disabled");
 assert.equal(checkNetworkKernel(input,p.fragment).status,"requirements_met");
 const result=checkNetworkKernel(input,p.fragment.replace("CONFIG_VETH=y","CONFIG_VETH=m"));
 assert.equal(result.status,"requirements_unmet");
 assert.ok(result.mismatches.some(x=>x.key==="CONFIG_VETH"));
});
test("rejects nonpersistent target",()=>{
 assert.throws(()=>networkKernelPlan({...input,target:"qemu-arm64-virt"}));
});
