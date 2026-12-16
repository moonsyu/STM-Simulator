import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {canPrograms,canTrace} from './can-trace.mjs';
import {CAN_HAL_CONSTANTS} from '../../src/hal-can.js';

// The driver's functions of hal-can.js moved to Rust (rust/stm-core/src/interp/halcan.rs; feature 62): what each program
// does is compared with the traces the JavaScript adapter left (on the bxCAN model of 1.63.71).
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/can-traces-1.63.71.json',import.meta.url),'utf8')).traces;
for(const [id,make,ms,typed]of canPrograms())test('the CAN driver runs as before the move: '+id,()=>{assert.ok(was[id],'recorded');assert.deepEqual(JSON.parse(JSON.stringify(canTrace(make,ms,typed))),was[id]);});
test('the recorded CAN programs reach every callback and every refusal',()=>{
 const all=Object.values(was);assert.equal(all.length,canPrograms().length);assert.equal(all.filter(t=>t.error).length,12);
 for(const line of ['TxMailbox0Complete','TxMailbox1Complete','TxMailbox0Abort','TxMailbox1Abort','RxFifo0Full','Sleep','WakeUpFromRxMsg','pending0','pending1','Error 1','Error 3','Error 4000'])assert.ok(all.some(t=>t.output?.includes(line)),line);
});
test('three frames in a row take three mailboxes and all go out; a fourth is refused',()=>{
 assert.deepEqual(was['mailboxes full'].stats.CAN1,{tx:3,rx:3,ackErrors:0});assert.ok(was['mailboxes full'].output.includes('send 1'));
});
test('the names a CAN program may use keep their values',()=>{
 assert.equal(Object.keys(CAN_HAL_CONSTANTS).length,97);assert.equal(CAN_HAL_CONSTANTS.CAN_BS1_13TQ,0xc0000);assert.equal(CAN_HAL_CONSTANTS.CAN_MODE_SILENT_LOOPBACK,0xC0000000);assert.equal(CAN_HAL_CONSTANTS.HAL_CAN_ERROR_TX_TERR2,0x10000);
});
