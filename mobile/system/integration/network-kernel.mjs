import { createBuildPlan, checkEffectiveConfig, networkRequirements } from "../../../experiments/mobile-linux/build-plan.mjs";
export { networkRequirements };
export function networkKernelPlan(input) {
  if (input?.target !== "qemu-arm64-virt-persistent")
    throw new TypeError("Persistent ARM64 target required");
  return createBuildPlan({...input, target:"qemu-arm64-virt-network-fixture"});
}
export function checkNetworkKernel(input, config) {
  return checkEffectiveConfig(networkKernelPlan(input), config);
}
