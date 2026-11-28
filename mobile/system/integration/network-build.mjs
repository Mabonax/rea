import { executeKernelBuild } from "../../../experiments/mobile-linux/build-executor.mjs";
import { bootstrapForeign, assemblePersistentSystem } from "../../../experiments/mobile-linux/persistent/build.mjs";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { mkdtemp, realpath, readFile, mkdir, writeFile, copyFile } from "node:fs/promises";
import { join, isAbsolute } from "node:path";
import { fileURLToPath } from "node:url";
import { hashFile } from "../../../experiments/mobile-linux/build-executor.mjs";
import { checkEffectiveConfig, createBuildPlan } from "../../../experiments/mobile-linux/build-plan.mjs";
const run = promisify(execFile);
async function main(){
 const [flag,inputPath,source,archive,keyring,output,...extra]=process.argv.slice(2);
 if(flag!=="--execute"||extra.length||![inputPath,source,archive,keyring,output].every(p=>typeof p==="string"&&isAbsolute(p)))throw new Error("Usage: network-build.mjs --execute INPUT SOURCE ARCHIVE KEYRING OUTPUT_ROOT");
 const input=JSON.parse(await readFile(inputPath,"utf8"));
 if(input.target!=="qemu-arm64-virt-network-fixture")throw new Error("Network fixture target required");
 const plan=createBuildPlan(input);
 const work=await mkdtemp(join(await realpath(output),"rea-network-build-"));
 console.log(work);
 const report={schema_version:1,status:"running",target:plan.target,completed:[]};
 const save=()=>writeFile(join(work,"pipeline-report.json"),JSON.stringify(report,null,2)+"\n");
 await save();
 try{
  const kernel=await executeKernelBuild(input,{approved:true,kernelSource:source,kernelArchive:archive,outputRoot:work});
  const image=join(kernel.work,kernel.manifest.artifacts.Image.path);
  const out=join(kernel.work,"out");
  const config=await readFile(join(out,".config"),"utf8");
  if(checkEffectiveConfig(plan,config).status!=="requirements_met")throw new Error("Network kernel requirements unmet");
  const release=(await readFile(join(out,"include/config/kernel.release"),"utf8")).trim();
  report.completed.push("kernel_compiled");report.kernel=kernel.manifest;await save();
  const guest=join(work,"guest");await mkdir(guest);
  await bootstrapForeign({work:guest,keyring,profile:"network-fixture"});
  const built=await assemblePersistentSystem({work:guest,keyring,kernel:image,kernelOutput:out,kernelRelease:release,kernelSha256:kernel.manifest.artifacts.Image.sha256,capacity:2048});
  report.persistence=built.acceptance;
  await copyFile(image,join(guest,"Image"));
  if(await hashFile(join(guest,"Image"))!==kernel.manifest.artifacts.Image.sha256)throw new Error("Guest kernel copy mismatch");
  report.completed.push("guest_built");await save();
  const script=fileURLToPath(new URL("./network-boot.mjs",import.meta.url));
  const result=await run(process.execPath,[script,"--execute",guest,work],{timeout:240000,maxBuffer:1024*1024});
  await writeFile(join(work,"network-runner.log"),result.stdout+result.stderr);
  report.completed.push("network_fixture_passed");report.status="fixture_runtime_verified";
 }catch(e){report.status="failed";report.failure=e.message;throw e;}finally{await save();}
}
main().catch(e=>{console.error(e.message);process.exitCode=1;});
