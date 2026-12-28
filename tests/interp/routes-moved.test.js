// The CAN of older projects and the I2S of the amplifier example that moved to Rust (feature 62 stage 7:
// catalog-peripherals.js) do what the JavaScript ones did: the programs were run with the version in the fixture.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {replayRoutes,ROUTE_CASES} from './routes-trace.mjs';
import {digest} from './record-trace.mjs';
import {parseCanLine,formatCanFrame} from '../../src/emu/ra6e1/can.js';
import {modelFrame,plainFrame} from '../../src/can-bus.js';

const {cases}=JSON.parse(readFileSync(new URL('../fixtures/moved-interp/routes-1.63.78.json',import.meta.url),'utf8'));
test(`${ROUTE_CASES.length} CAN and I2S programs print, note and show what they did`,async()=>{
 assert.equal(cases.length,ROUTE_CASES.length);
 for(const [i,c]of ROUTE_CASES.entries())assert.deepEqual(digest(await replayRoutes(file=>import('../../src/'+file),c)),cases[i],JSON.stringify(c));
});
test('a line of the virtual CAN node is the same frame in both CAN models',()=>{
 for(const line of ['123 01 AB','1ABCDEF0 1 2 3 4 5 6 7 8','7ff R 4','0123']){const f=parseCanLine(line);assert.deepEqual(plainFrame(modelFrame(f)),f);}
 assert.deepEqual(modelFrame(parseCanLine('123 1 2 3 4 5')),{tir:0x24600000,ide:0,rtr:0,stid:0x123,exid:0xc0000&0x3ffff,dlc:5,tdlr:0x04030201,tdhr:5});
 assert.equal(formatCanFrame(parseCanLine('123 1 ab')),'123 [2] 01 AB');
});
