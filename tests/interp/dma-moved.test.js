import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {dmaPrograms,dmaTrace} from './dma-trace.mjs';
import {DMA_REQUESTS} from '../../src/hal-dma.js';

// The streams and the transfer engine of hal-dma.js moved to Rust (rust/stm-core/src/interp/haldma.rs; feature 62):
// what each program does is compared with the traces the JavaScript adapter left.
const was=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/dma-traces-1.63.69.json',import.meta.url),'utf8')).traces;
for(const [id,make,ms]of dmaPrograms())test('DMA runs as before the move: '+id,()=>{assert.ok(was[id],'recorded');assert.deepEqual(JSON.parse(JSON.stringify(dmaTrace(make,ms))),was[id]);});
test('the recorded DMA programs cover transfers, callbacks and refusals',()=>{
 const all=Object.values(was);assert.equal(all.length,dmaPrograms().length);assert.equal(all.filter(t=>t.error).length,19);
 assert.ok(all.some(t=>t.output?.some(line=>/done=1 half=1/.test(line))),'callbacks ran');assert.ok(all.some(t=>t.sent==='abcdefgh'),'a UART sent');
});
test('the request table still names streams and channels',()=>{
 assert.equal(Object.keys(DMA_REQUESTS).length,38);assert.deepEqual(DMA_REQUESTS.USART3_TX,[['DMA1_Stream3',4],['DMA1_Stream4',7]]);assert.deepEqual(DMA_REQUESTS.MEMTOMEM[7],['DMA2_Stream7',null]);
});
