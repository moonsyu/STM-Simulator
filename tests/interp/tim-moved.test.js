// Feature 62 stage 6 (1.63.69): the timer adapter of the HAL interpreter runs on the Rust side
// (rust/stm-core/src/interp/haltim.rs). A run of every timer program looks as it did with the JavaScript adapter:
// tests/fixtures/moved-interp holds what was recorded with that one (tests/interp/tim-trace.mjs) — what is printed,
// the pins and the step count every 5 ms, the error a program stops with.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {timPrograms,timTrace} from './tim-trace.mjs';

const recorded=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/tim-traces-1.63.68.json',import.meta.url),'utf8')).traces;

test('every timer program runs as it was recorded with the JavaScript adapter',{timeout:900000},()=>{
 let compared=0,lines=0,errors=0;
 for(const [id,make,ms]of timPrograms()){
  const was=recorded[id];assert.ok(was,`${id} is not in the recording`);
  const now=JSON.parse(JSON.stringify(timTrace(make,ms)));
  const at=now.marks.findIndex((mark,i)=>JSON.stringify(mark)!==JSON.stringify(was.marks[i]));
  assert.deepEqual(now,was,`${id}${at>=0?` (differs by ${(at+1)*50} ms)`:''}`);compared++;lines+=was.output?.length??0;if(was.error)errors++;
 }
 assert.equal(compared,Object.keys(recorded).length);assert.ok(compared>80&&lines>600&&errors>30,`${compared} programs, ${lines} lines, ${errors} errors`);
});
