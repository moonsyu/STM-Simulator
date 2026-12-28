// The debugger of a running ELF that moved to Rust (feature 62 stage 7: the call stack, values and registers of
// firmware-session.js, the source steps and fault texts of emu/machine.js) stops, shows and says what the JavaScript
// one did: the fixtures were stepped through with the version in the file.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {replayDebug,DEBUG_CASES} from './debug-trace.mjs';
import {digest} from '../interp/record-trace.mjs';

const {cases}=JSON.parse(readFileSync(new URL('../fixtures/moved-interp/debug-1.63.79.json',import.meta.url),'utf8'));
for(const [name,expected]of Object.entries(cases))test(`${name} under the debugger`,async()=>{
 const got=digest(await replayDebug(file=>import('../../src/'+file),name.split('/'),6));assert.equal(got.length,expected.length);
 got.forEach((x,i)=>assert.deepEqual(x,expected[i],`entry ${i}`));
});
test('the fixtures still exist',()=>{for(const name of Object.keys(cases))assert.ok(DEBUG_CASES.some(c=>c.join('/')===name),name);});
