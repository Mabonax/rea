import { createBuildPlan, checkEffectiveConfig } from "../../../experiments/mobile-linux/build-plan.mjs";
import { createHash } from "node:crypto";
export const networkRequirements = Object.freeze({
  CONFIG_VETH: "y",
  CONFIG_NET_NS: "y",
  CONFIG_INET: "y",
  CONFIG_IPV6: "y",
  CONFIG_NETFILTER: "y",
  CONFIG_NETFILTER_ADVANCED: "y",
  CONFIG_NF_CONNTRACK: "y",
  CONFIG_NF_TABLES: "y",
  CONFIG_NF_TABLES_INET: "y",
  CONFIG_NFT_CT: "y",
});
export function networkKernelPlan(input) {
  if (input?.target !== "qemu-arm64-virt-persistent")
    throw new TypeError("Persistent ARM64 target required");
  const plan = createBuildPlan(input);
  const configuration = {...plan.configuration, ...networkRequirements};
  const fragment = Object.keys(configuration).sort().map(k => k+"="+configuration[k]).join("\n")+"\n";
  return {...plan, configuration, fragment, fragment_sha256: createHash("sha256").update(fragment).digest("hex"),
    validation_lane: "isolated_network_fixture"};
}
export function checkNetworkKernel(input, config) {
  return checkEffectiveConfig(networkKernelPlan(input), config);
}
