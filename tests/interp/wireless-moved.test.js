// The wireless modules and the hosts outside the circuit that moved to Rust (feature 62 stage 7: wireless.js) send, note
// and show what the JavaScript ones did: the conversations were recorded with the module of the version in the fixture.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {replayWireless} from './wireless-trace.mjs';
import {digest} from './record-trace.mjs';

const {seeds}=JSON.parse(readFileSync(new URL('../fixtures/moved-interp/wireless-1.63.78.json',import.meta.url),'utf8'));
for(const [seed,expected]of Object.entries(seeds))test(`random conversation ${seed} with the modules, the phone, the PC, the broker and the web server`,async()=>{
 const got=digest(await replayWireless(file=>import('../../src/'+file),Number(seed)));assert.equal(got.length,expected.length);
 got.forEach((x,i)=>assert.equal(JSON.stringify(x),JSON.stringify(expected[i]),`entry ${i}`));
});
