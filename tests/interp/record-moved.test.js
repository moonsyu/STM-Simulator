// The recorders of the wave view and the variable graph and the debugger's reads that moved to Rust (feature 62 stage 7)
// give what the JavaScript ones gave: the answers were recorded with the modules of the version in the fixture.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import {replayWaves,replayVariables,replayDebug,digest} from './record-trace.mjs';
import {rustExports} from '../../src/rust-core.js';

const load=file=>import('../../src/'+file);
const expected=JSON.parse(readFileSync(new URL('../fixtures/moved-interp/record-1.63.78.json',import.meta.url),'utf8'));
const same=(got,want,what)=>{assert.equal(got.length,want.length,what);got.forEach((x,i)=>assert.equal(JSON.stringify(x),JSON.stringify(want[i]),`${what} ${i}`));};
test('the wave recorder: samples, limit, CSV and SVG',async()=>same(digest(await replayWaves(load)),expected.waves,'waves'));
test('the variable recorder, its axis and its chart',async()=>same(digest(await replayVariables(load)),expected.variables,'variables'));
test('the debugger: variables, watches and plotted reads at every stop',async()=>{
 const got=(await replayDebug(load)).map(digest);assert.equal(got.length,3);
 got.forEach((program,n)=>{assert.ok(program.length>50,`program ${n} stopped at many places`);same(program,expected.debug[n],`program ${n}`);});
});
test('every object that is owned by address names a function that frees it',()=>{
 const dir=new URL('../../src/',import.meta.url),names=new Set();
 for(const file of readdirSync(dir,{recursive:true}).filter(f=>f.endsWith('.js')&&!f.includes('wasm')))
  for(const [,argument]of readFileSync(new URL(file.replaceAll('\\','/'),dir),'utf8').matchAll(/\bowns\(this,\s*([^,]+),/g)){assert.match(argument,/^'\w+'$/,file);names.add(argument.slice(1,-1));}
 assert.ok(names.size>3);for(const name of names)assert.equal(typeof rustExports[name],'function',name);
});
