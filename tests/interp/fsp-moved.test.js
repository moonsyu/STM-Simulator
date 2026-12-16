import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {fspPrograms,fspTrace} from './fsp-trace.mjs';

// Parts of the FSP adapter moved to Rust (rust/stm-core/src/interp/fsp; feature 62): what each program does is compared
// with the traces the JavaScript adapter left.
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/fsp-traces-1.63.75.json',import.meta.url),'utf8')).traces;
for(const p of fspPrograms())test('an FSP project runs as before the move: '+p.id,()=>{assert.ok(was[p.id],'recorded');assert.deepEqual(fspTrace(p),was[p.id]);});
test('the recorded FSP programs: every program named bad is refused',()=>{
 for(const [id,t]of Object.entries(was))if(id.startsWith('bad '))assert.ok(t.error,id);
 assert.equal(Object.keys(was).length,fspPrograms().length);
});
