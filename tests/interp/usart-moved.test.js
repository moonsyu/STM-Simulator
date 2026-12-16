import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {usartPrograms,usartTrace} from './usart-trace.mjs';

// The handles and transfers of hal-usart.js moved to Rust (rust/stm-core/src/interp/halusart.rs; feature 62): what each
// program does is compared with the traces the JavaScript adapter left.
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/usart-traces-1.63.70.json',import.meta.url),'utf8')).traces;
for(const [id,make,ms]of usartPrograms())test('the synchronous USART runs as before the move: '+id,()=>{assert.ok(was[id],'recorded');assert.deepEqual(JSON.parse(JSON.stringify(usartTrace(make,ms))),was[id]);});
test('the recorded USART programs cover transfers, callbacks and refusals',()=>{
 const all=Object.values(was);assert.equal(all.length,usartPrograms().length);assert.equal(all.filter(t=>t.error).length,13);
 for(const line of ['Tx st=1','Rx st=1','TxRx st=1','TxHalf st=18','RxHalf st=34'])assert.ok(all.some(t=>t.output?.includes(line)),line);
});
