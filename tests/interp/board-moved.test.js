// The board's functions, the timed events and the pin interrupts of a program, moved to Rust (feature 62 stage 7:
// interp/board.rs, before in runtime.js), do what the JavaScript ones did: the fixture was made with the version in it.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {replayBoard} from './board-trace.mjs';
import {Runtime} from '../../src/runtime.js';
import {compile} from '../../src/parser.js';

const {seeds}=JSON.parse(readFileSync(new URL('../fixtures/moved-interp/board-1.63.79.json',import.meta.url),'utf8'));
test(`${Object.keys(seeds).length} random runs of the board's functions`,async()=>{
 for(const [seed,expected]of Object.entries(seeds))assert.deepEqual(await replayBoard(file=>import('../../src/'+file),+seed,{digest:true}),expected,`seed ${seed}`);
});
test('an event set outside runs at its time, in the order it was set, and a reset takes it away',()=>{
 const r=new Runtime(compile('void loop(){ delay(1000); }')),seen=[];r.tick(0);
 r.event(3,()=>seen.push('b'));r.event(2,()=>{seen.push('a');r.event(3,()=>seen.push('d'));});r.event(3,()=>seen.push('c'));r.event(2.5);
 assert.equal(r.events.length,4);r.tick(5);assert.deepEqual(seen,['a','b','c','d']);assert.equal(r.events.length,0);
 r.event(9,()=>seen.push('gone'));r.restart();r.tick(20);assert.equal(seen.length,4);
 for(let i=0;i<4096;i++)r.event(30);assert.throws(()=>r.event(30),/예약 이벤트 한도/);
});
test('a callback that tries to wait is an error and the program can go on',()=>{
 const r=new Runtime(compile('int n; void bad(){ delay(1); } void good(){ n++; } void loop(){ delay(5); }'));r.tick(0);
 assert.throws(()=>r.runCallback('bad'),/delay|대기/);assert.equal(r.atomic,0);r.runCallback('good');assert.equal(r.vars.n,1);r.tick(20);
});
