import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {dcmiPrograms,dcmiTrace} from './dcmi-trace.mjs';

// The captures of hal-dcmi.js moved to Rust (rust/stm-core/src/interp/haldcmi.rs; feature 62): what each program does is
// compared with the traces the JavaScript adapter left.
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/dcmi-traces-1.63.71.json',import.meta.url),'utf8')).traces;
for(const [id,make,ms]of dcmiPrograms())test('the DCMI runs as before the move: '+id,()=>{assert.ok(was[id],'recorded');assert.deepEqual(JSON.parse(JSON.stringify(dcmiTrace(make,ms))),was[id]);});
test('the recorded DCMI programs cover captures, callbacks and refusals',()=>{
 const all=Object.values(was);assert.equal(all.length,dcmiPrograms().length);assert.equal(all.filter(t=>t.error).length,6);
 assert.ok(all.some(t=>t.output?.some(l=>/ l=[1-9]\d* v=[1-9]/.test(l)))&&all.some(t=>t.output?.some(l=>/ e=1 /.test(l)))&&was.snapshot.last.bytes===38400);
});
