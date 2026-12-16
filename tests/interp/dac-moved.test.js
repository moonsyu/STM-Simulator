import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {dacPrograms} from './dac-trace.mjs';
import {dmaTrace} from './dma-trace.mjs';
import {DAC_HAL_CONSTANTS} from '../../src/hal-dac.js';

// hal-dac.js moved to Rust (rust/stm-core/src/interp/haldac.rs; feature 62): what each program does is compared with the
// traces the JavaScript adapter left.
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/dac-traces-1.63.70.json',import.meta.url),'utf8')).traces;
for(const [id,make,ms]of dacPrograms())test('the DAC runs as before the move: '+id,()=>{assert.ok(was[id],'recorded');assert.deepEqual(JSON.parse(JSON.stringify(dmaTrace(make,ms))),was[id]);});
test('the recorded DAC programs cover conversions, waves, tables and refusals',()=>{
 const all=Object.values(was);assert.equal(all.length,dacPrograms().length);assert.equal(all.filter(t=>t.error).length,19);
 assert.ok(all.some(t=>t.output?.some(line=>/cb=7,7,7,6/.test(line))),'both channels called back');
});
test('the names a DAC program may use keep their values',()=>{
 assert.equal(Object.keys(DAC_HAL_CONSTANTS).length,49);assert.equal(DAC_HAL_CONSTANTS.DAC_TRIGGER_T6_TRGO,4);assert.equal(DAC_HAL_CONSTANTS.DAC_TRIANGLEAMPLITUDE_4095,0xb00);assert.equal(DAC_HAL_CONSTANTS.DAC_LFSRUNMASK_BITS11_0,0xb00);
});
