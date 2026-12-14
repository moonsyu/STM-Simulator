// Feature 62 stage 6 (1.63.66): a buffer of a running program seen as bytes (what DMA, the camera interface and the SD
// card use) is on the Rust side (rust/stm-core/src/interp/bytes.rs; src/hal-memory.js calls it). Compared here with the
// JavaScript it replaces (tests/unit/helpers/hal-memory-before-move.js), each on a program of its own: what a call
// returns, what it leaves in the buffers, and the message when it refuses.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as now from '../../src/hal-memory.js';
import * as before from '../unit/helpers/hal-memory-before-move.js';
import {compileHal} from '../../src/hal-source.js';
import {Runtime} from '../../src/runtime.js';

const SOURCE=`
struct S { int a; };
char chars[8] = "abcdefg"; uint8_t bytes[8] = {1, 2, 3, 250, 5, 6, 7, 8}; int16_t shorts[4] = {-1, 2, 300, -400}; uint16_t words[4] = {0x1234, 0xABCD, 3, 4};
uint32_t longs[3] = {0xDEADBEEF, 2, 3}; int ints[3] = {-5, 6, 7}; float floats[2] = {1.5f, -2.25f}; double doubles[2] = {3.5, 4};
uint32_t single = 0x11223344; uint8_t small = 9; struct S items[2]; char *names[2] = {"x", "yz"};
int main(void) { return 0; }
`;
const ARRAYS=['chars','bytes','shorts','words','longs','ints','floats','doubles'],NAMES=[...ARRAYS,'single','small'];
const program=compileHal(SOURCE);
function fresh(){const r=new Runtime(program,{constants:{}});r.tick(1);assert.equal(r.finished,true);return r;}
const plain=value=>value===null||typeof value!=='object'?(typeof value==='number'&&!Number.isFinite(value)?String(value):value):value.kind==='array'?value.cells.map(c=>plain(c.value)):String(value.kind);
const state=r=>Object.fromEntries(NAMES.map(name=>[name,plain(r.vars[name])]));
function rng(seed){let s=seed>>>0;return ()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}
// A buffer by what it is: an array, a pointer into one, a pointer to one variable, a text, or none of these.
const buffer=(r,[kind,name,index])=>kind==='array'?r.vars[name]:kind==='into'?{kind:'pointer',array:r.vars[name],index}:kind==='cell'?{kind:'pointer',cell:r.cell(name)}:name;
const CALLS=[
 (lib,r,b)=>lib.elementSize(r,b),(lib,r,b)=>lib.byteLength(r,b),
 (lib,r,b,n)=>lib.readBytes(r,b,n[0]%10,n[1]%12),(lib,r,b,n)=>lib.writeBytes(r,b,n[0]%10,Array.from({length:n[1]%9},(_,i)=>(n[2]+i*37)%256)),
 (lib,r,b,n)=>lib.readElement(r,b,n[0]%5,[1,2,4][n[1]%3]),(lib,r,b,n)=>lib.writeElement(r,b,n[0]%5,[1,2,4][n[1]%3],[0,1,255,0x1234,0x89ABCDEF,-1,70000][n[2]%7]),
 (lib,r,b,n)=>lib.checkRange(r,b,n[0]%40,'DMA 전송')
];

test('reading and writing a buffer as bytes returns and leaves the same',()=>{
 const random=rng(1966),pick=list=>list[Math.floor(random()*list.length)],int=n=>Math.floor(random()*n);
 let done=0,refused=0;
 for(let i=0;i<900;i++){
  const kind=int(12),what=kind<3?['array',pick(ARRAYS)]:kind<6?['into',pick(ARRAYS),int(4)]:kind<8?['cell',pick(['single','small'])]:kind===8?['value',pick(['text','','한글'])]:kind===9?['array',pick(['items','names'])]:['value',pick([5,undefined,null])];
  const which=int(CALLS.length),numbers=[int(1000),int(1000),int(1000)];
  const run=lib=>{const r=fresh();try{return {value:plain(CALLS[which](lib,r,buffer(r,what),numbers)),state:state(r)};}catch(error){return {error:error.message,state:state(r)};}};
  const was=run(before),is=run(now);
  assert.deepEqual(is,was,`call ${i}: ${which} on ${JSON.stringify(what)} with ${numbers}`);
  if('error' in was)refused++;else done++;
 }
 assert.ok(done>350&&refused>150,`${done} done, ${refused} refused`);
});
test('a long transfer goes through whole',()=>{
 const big=compileHal('uint8_t frame[70000]; int main(void) { return 0; }'),r=new Runtime(big,{constants:{}});r.tick(1);
 const bytes=Uint8Array.from({length:70000},(_,i)=>i*7&255);
 now.writeBytes(r,r.vars.frame,0,bytes);
 assert.deepEqual(now.readBytes(r,r.vars.frame,69990,10),[...bytes.subarray(69990)]);assert.equal(now.byteLength(r,r.vars.frame),70000);
});
