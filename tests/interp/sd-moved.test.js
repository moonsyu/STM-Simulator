import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {sdPrograms,sdTrace} from './sd-trace.mjs';

// hal-storage.js and sdcard.js moved to Rust (rust/stm-core/src/interp/halsd.rs, sdcard.rs; feature 62): what each program
// does, and what is on the card after it, is compared with the traces the JavaScript code left.
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/sd-traces-1.63.71.json',import.meta.url),'utf8')).traces;
for(const [id,make,ms]of sdPrograms())test('the SD card works as before the move: '+id,()=>{assert.ok(was[id],'recorded');assert.deepEqual(JSON.parse(JSON.stringify(sdTrace(make,ms))),was[id]);});
test('the recorded SD programs cover files, folders, blocks and refusals',()=>{
 const all=Object.values(was);assert.equal(all.length,sdPrograms().length);assert.equal(all.filter(t=>t.error).length,11);
 const results=new Set(all.flatMap(t=>(t.output??[]).map(l=>/^(?:open|read|write|unlink|rename|stat|mkdir|mkfs|mount|readdir|opendir|close|truncate) (\d+)$/.exec(l)?.[1]).filter(Boolean)));
 for(const code of ['0','3','4','5','6','7','8','9','12'])assert.ok(results.has(code),'FRESULT '+code);
});
