import test from "node:test";
import assert from "node:assert/strict";
import {classifyIntegrated} from "./classify.mjs";
const markers=["REA_GRAPHICS_DRM_OK","REA_GRAPHICS_WAYLAND_OK","REA_GRAPHICS_INPUT_ADVERTISED","REA_GRAPHICS_INPUT_READY","REA_GRAPHICS_INPUT_DELIVERED","REA_GRAPHICS_STOPPED","reboot: Power down"];
const log=items=>items.join("\n")+"\n";
test("integrated complete",()=>assert.equal(classifyIntegrated(log(markers),0),true));
test("missing delivery",()=>assert.equal(classifyIntegrated(log(markers.filter(x=>!x.endsWith("DELIVERED"))),0),false));
test("duplicate readiness",()=>assert.equal(classifyIntegrated(log([markers[3],...markers]),0),false));
test("delivery out of order",()=>assert.equal(classifyIntegrated(log([...markers.slice(0,3),markers[4],markers[3],...markers.slice(5)]),0),false));
