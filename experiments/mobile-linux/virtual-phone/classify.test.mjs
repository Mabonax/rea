import test from "node:test";
import assert from "node:assert/strict";
import { classifyGraphics } from "./classify.mjs";
const lines = ["REA_GRAPHICS_DRM_OK","REA_GRAPHICS_WAYLAND_OK","REA_GRAPHICS_INPUT_ADVERTISED","REA_GRAPHICS_STOPPED","[ 123] reboot: Power down"];
const log = lines.join("\n")+"\n";
test("ordered complete evidence",()=>assert.equal(classifyGraphics(log,0),true));
test("missing and reordered evidence",()=>{
  assert.equal(classifyGraphics(lines.slice(1).join("\n")+"\n",0),false);
  assert.equal(classifyGraphics([...lines].reverse().join("\n")+"\n",0),false);
});
test("duplicate, failure, panic and nonzero exit rejected",()=>{
  assert.equal(classifyGraphics(lines[0]+"\n"+log,0),false);
  assert.equal(classifyGraphics(log+"REA_GRAPHICS_FAILED input\n",0),false);
  assert.equal(classifyGraphics(log+"Kernel panic - not syncing: error\n",0),false);
  assert.equal(classifyGraphics(log,1),false);
});
test("incomplete shutdown rejected",()=>assert.equal(classifyGraphics(log.trimEnd(),0),false));
