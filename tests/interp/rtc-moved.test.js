// Feature 62 stage 6 (1.63.68): the RTC adapter of the HAL interpreter runs on the Rust side
// (rust/stm-core/src/interp/halrtc.rs). A run of every RTC program looks as it did with the JavaScript adapter:
// tests/fixtures/moved-interp holds what was recorded with that one (tests/interp/rtc-trace.mjs).
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {rtcPrograms} from './rtc-trace.mjs';
import {wdgTrace} from './wdg-trace.mjs';
import * as rtc from '../../src/hal-rtc.js';

const recorded=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/rtc-traces-1.63.67.json',import.meta.url),'utf8')).traces;

test('every RTC program runs as it was recorded with the JavaScript adapter',{timeout:900000},()=>{
 let compared=0,lines=0,errors=0;
 for(const [id,make,ms]of rtcPrograms()){
  const was=recorded[id];assert.ok(was,`${id} is not in the recording`);
  const now=JSON.parse(JSON.stringify(wdgTrace(make,ms)));
  assert.deepEqual(now,was,id);compared++;lines+=was.output?.length??0;if(was.error)errors++;
 }
 assert.equal(compared,Object.keys(recorded).length);assert.ok(compared>70&&lines>250&&errors>25,`${compared} programs, ${lines} lines, ${errors} errors`);
});
test('the constants are the ones the JavaScript had, in the same order',()=>{
 const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/rtc-constants-1.63.67.json',import.meta.url),'utf8'));
 assert.deepEqual(Object.entries(rtc.RTC_CONSTANTS),was.constants);assert.deepEqual(Object.entries(rtc.RTC_F1_CONSTANTS),was.f1);
 assert.equal(was.constants.length,79);assert.equal(was.f1.length,18);
});
