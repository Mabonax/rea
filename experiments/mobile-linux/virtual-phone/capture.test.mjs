import test from 'node:test';
import assert from 'node:assert/strict';
import {capture} from './capture.mjs';
test('captures output and exit',async()=>{const r=await capture(process.execPath,['-e','console.log("ready");process.exitCode=3']);assert.equal(r.code,3);assert.equal(r.output.toString(),'ready\n');assert.equal(r.failure,null);});
test('bounded timeout',async()=>{const r=await capture(process.execPath,['-e','setInterval(()=>{},1000)'],{timeoutMs:100});assert.equal(r.failure,'timeout');});
test('bounded output',async()=>{const r=await capture(process.execPath,['-e','console.log("x".repeat(10000))'],{maxBytes:100});assert.equal(r.failure,'output limit');assert.ok(r.output.length<=100);});
test('missing executable',async()=>{const r=await capture('/nonexistent/rea-qemu',[]);assert.ok(r.failure);assert.notEqual(r.code,0);});
