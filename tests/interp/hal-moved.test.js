import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {halPrograms,halTrace} from './hal-trace.mjs';

// Parts of hal.js moved to Rust (rust/stm-core/src/interp/halcore.rs; feature 62): what each program does is compared
// with the traces the JavaScript adapter left.
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/hal-traces-1.63.72.json',import.meta.url),'utf8')).traces;
for(const [id,make,ms,typed]of halPrograms())test('the HAL runs as before the move: '+id,()=>{assert.ok(was[id],'recorded');assert.deepEqual(JSON.parse(JSON.stringify(halTrace(make,ms,typed))),was[id]);});
test('the recorded HAL programs: every program named bad is refused, the others run',()=>{
 for(const [id,t]of Object.entries(was))assert.equal(!!t.error,id.startsWith('bad '),id);
 assert.equal(Object.keys(was).length,halPrograms().length);
});
