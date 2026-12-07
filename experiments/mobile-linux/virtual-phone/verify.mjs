import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { fileURLToPath } from "node:url";
import { tmpdir } from "node:os";
import { rm, mkdtemp, readFile, realpath, writeFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { phoneArguments, phoneEnvironment, graphicsRequirements } from "./launch.mjs";
import { classifyIntegrated } from "./classify.mjs";
import { capture } from "./capture.mjs";
import { requireArtifact, diskLimit, kernelLimit } from "../persistent/qemu.mjs";
import { checkEffectiveConfig } from "../build-plan.mjs";
import { hashFile } from "../build-executor.mjs";

async function main() {
  const [bundle, output, display = "gtk", ...extra] = process.argv.slice(2);
  if (!bundle || !output || extra.length || !["gtk","sdl"].includes(display))
    throw new Error("Usage: node verify.mjs BUNDLE EVIDENCE_DIRECTORY [gtk|sdl]");
  const kernel = join(resolve(bundle),"Image"), disk = join(resolve(bundle),"rootfs.ext4");
  const config = join(resolve(bundle),"effective.config");
  await requireArtifact(kernel,kernelLimit);
  await requireArtifact(disk,diskLimit);
  await requireArtifact(config,8*1024*1024);
  const checked=checkEffectiveConfig({configuration:graphicsRequirements},await readFile(config,"utf8"));
  if (checked.status !== "requirements_met") throw new Error("Graphics kernel requirements unmet");
  const work=await mkdtemp(join(await realpath(output),"rea-graphics-"));
  console.log(work);
  const report={schema_version:1,status:"running",kernel_sha256:await hashFile(kernel,kernelLimit),
    config_sha256:checked.configuration_sha256,disk_before_sha256:await hashFile(disk,diskLimit)};
  const save=()=>writeFile(join(work,"report.json"),JSON.stringify(report,null,2)+"\n",{mode:0o600});
  await save();
  let socketDir, interaction, pointerProbe;
  try {
    socketDir=await mkdtemp(join(tmpdir(),"rea-qmp-"));
    const qmpSocket=join(socketDir,"qmp.sock");
    const screen=join(work,"screen.ppm");
    const result=await capture("qemu-system-aarch64",phoneArguments({kernel,disk,display,acceptance:true,inputAcceptance:true,qmpSocket}),{
      env: phoneEnvironment(socketDir),
      onOutput(output) {
        if (!pointerProbe && /(?:^|\n)REA_GRAPHICS_POINTER_PROBE\r?\n/u.test(output)) {
          pointerProbe=promisify(execFile)("python3",[fileURLToPath(new URL("./interact.py",import.meta.url)),qmpSocket,"--prime-pointer"],{timeout:12000,maxBuffer:65536}).then(()=>({ok:true})).catch(error=>({ok:false,error:error.message}));
        }
        if (!interaction && /(?:^|\n)REA_GRAPHICS_INPUT_READY\r?\n/u.test(output)) {
          interaction=promisify(execFile)("python3",[fileURLToPath(new URL("./interact.py",import.meta.url)),qmpSocket,screen],{timeout:25000,maxBuffer:65536}).then(({stdout})=>({ok:true,screen:JSON.parse(stdout)})).catch(error=>({ok:false,error:error.message}));
        }
      }
    });
    const action=interaction ? await interaction : {ok:false,error:"Input readiness marker absent"};
    report.interaction=action;
    report.pointer_probe=pointerProbe ? await pointerProbe : {ok:false,error:"Pointer probe marker absent"};
    const log=join(work,"serial.log");
    await writeFile(log,result.output,{flag:"wx",mode:0o600});
    report.serial_sha256=await hashFile(log,4*1024*1024);
    report.exit_code=result.code;
    report.signal=result.signal;
    report.failure=result.failure;
    report.disk_after_sha256=await hashFile(disk,diskLimit);
    if(report.disk_after_sha256!==report.disk_before_sha256) throw new Error("Base disk changed");
    if(result.failure || !classifyIntegrated(result.output.toString(),result.code)) throw new Error(result.failure || "Graphical readiness markers rejected");
    if(!report.pointer_probe.ok) throw new Error(report.pointer_probe.error);
    if(!action.ok || !action.screen.nonuniform) throw new Error(action.error || "Uniform display");
    report.screen_sha256=await hashFile(screen,64*1024*1024);
    report.status="graphical_kernel_input_verified";
  } catch(error) {
    report.status="failed";
    report.failure=error.message;
    process.exitCode=1;
  } finally { if(socketDir) await rm(socketDir,{recursive:true,force:true}); await save(); }
  console.log(JSON.stringify(report,null,2));
}
main().catch(error=>{console.error(error.message);process.exitCode=1;});
