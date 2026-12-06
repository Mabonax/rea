import test from 'node:test';
import assert from 'node:assert/strict';
import {capture} from './capture.mjs';
test('readiness detected across output chunks', async()=>{
  let seen=false;
  const result=await capture(process.execPath,['-e',"process.stdout.write('REA_GRAPHICS_INPUT_');setTimeout(()=>console.log('READY'),100)"],{onOutput(output){if(output.includes('REA_GRAPHICS_INPUT_READY\n'))seen=true;}});
  assert.equal(result.code,0); assert.equal(result.failure,null); assert.equal(seen,true);
});
test('observer failure stops process',async()=>{
  const result=await capture(process.execPath,['-e',"console.log('ready');setInterval(()=>{},1000)"],{onOutput(){throw new Error('observer failure');},timeoutMs:3000});
  assert.equal(result.failure,'observer failure'); assert.equal(result.signal,'SIGKILL');
});
