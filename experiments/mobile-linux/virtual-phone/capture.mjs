import { spawn } from 'node:child_process';
export function capture(command,args,{timeoutMs=180000,maxBytes=4*1024*1024,env,onOutput}={}) {
  return new Promise(resolve => {
    const chunks=[]; let size=0, failure=null;
    const child=spawn(command,args,{stdio:['ignore','pipe','pipe'],shell:false,env});
    const stop=reason=>{ if(!failure) failure=reason; child.kill('SIGKILL'); };
    const timer=setTimeout(()=>stop('timeout'),timeoutMs);
    const collect=chunk=>{ if(failure)return; if(size+chunk.length>maxBytes)return stop('output limit'); size+=chunk.length; chunks.push(chunk); try { onOutput?.(Buffer.concat(chunks).toString()); } catch(error) { stop(error.message); } };
    child.stdout.on('data',collect); child.stderr.on('data',collect);
    child.once('error',error=>{failure=error.message;});
    child.once('close',(code,signal)=>{clearTimeout(timer);resolve({code,signal,failure,output:Buffer.concat(chunks)});});
  });
}
