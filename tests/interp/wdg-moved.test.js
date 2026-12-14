// Feature 62 stage 6 (1.63.67): the watchdog adapter of the HAL interpreter runs on the Rust side
// (rust/stm-core/src/interp/halwdg.rs) — the first adapter there: it sets its timed events and its interrupt job itself.
// A run of every watchdog program looks as it did with the JavaScript adapter: tests/fixtures/moved-interp holds what
// was recorded with that one (tests/interp/wdg-trace.mjs).
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {wdgPrograms,wdgTrace} from './wdg-trace.mjs';
import * as wdg from '../../src/hal-wdg.js';

const recorded=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/wdg-traces-1.63.66.json',import.meta.url),'utf8')).traces;

test('every watchdog program runs as it was recorded with the JavaScript adapter',{timeout:600000},()=>{
 let compared=0,restarts=0,errors=0;
 for(const [id,make,ms]of wdgPrograms()){
  const was=recorded[id];assert.ok(was,`${id} is not in the recording`);
  const now=JSON.parse(JSON.stringify(wdgTrace(make,ms)));
  assert.deepEqual(now,was,id);compared++;restarts+=was.resets;if(was.error)errors++;
 }
 assert.equal(compared,Object.keys(recorded).length);assert.ok(compared>50&&restarts>300&&errors>15,`${compared} programs, ${restarts} restarts, ${errors} errors`);
});
test('the constants and reset bits are the ones the JavaScript had',()=>{
 assert.equal(wdg.WDG_CONSTANTS.IWDG_PRESCALER_64,4);assert.equal(wdg.WDG_CONSTANTS.WWDG_EWI_ENABLE,0x200);assert.equal(wdg.WDG_CONSTANTS.RCC_FLAG_WWDGRST,0x7E);assert.equal(wdg.WDG_CONSTANTS.IWDG,'IWDG');
 assert.equal(Object.keys(wdg.WDG_CONSTANTS).length,25);
 assert.deepEqual({...wdg.RESET_BITS},{SFT:28,IWDG:29,WWDG:30});
 assert.deepEqual([...wdg.powerOnFlags(true)],[26,27]);assert.deepEqual([...wdg.powerOnFlags(false)],[25,26,27]);
});
