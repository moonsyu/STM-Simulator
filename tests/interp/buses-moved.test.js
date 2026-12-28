// The UART, I2C and SPI lines of the interpreter that moved to Rust (feature 62 stage 7: buses.js) give what the
// JavaScript ones gave: the answers were recorded with the module of the version in the fixture.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {replayBuses} from './buses-trace.mjs';
import {digest} from './record-trace.mjs';

const {seeds}=JSON.parse(readFileSync(new URL('../fixtures/moved-interp/buses-1.63.78.json',import.meta.url),'utf8'));
for(const [seed,expected]of Object.entries(seeds))test(`random calls ${seed}: answers, reports, the program's time and the recorded wires`,async()=>{
 const got=digest(await replayBuses(file=>import('../../src/'+file),Number(seed)));assert.equal(got.length,expected.length);
 got.forEach((x,i)=>assert.equal(JSON.stringify(x),JSON.stringify(expected[i]),`step ${i}`));
});
