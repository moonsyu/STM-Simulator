// Feature 62 stage 6 (1.63.63): compiling a HAL project (the layouts of the HAL structures, preprocessing and parsing
// in one go) and expanding example helpers into blocks are on the Rust side (rust/stm-core/src/chal.rs, cinline.rs).
// Compared here with the JavaScript they replace (tests/unit/helpers/hal-source-before-move.js,
// c-inline-before-move.js): the tables, the programs of every example and of examples broken at random, and every
// text the part pages expand.
import test from 'node:test';
import assert from 'node:assert/strict';
import {compileHal,HAL_STRUCTS,HAL_ALIASES,halStructs} from '../../src/hal-source.js';
import * as before from './helpers/hal-source-before-move.js';
import {inlineStatements,inlineProbe} from '../../src/c-inline.js';
import {inlineStatements as inlineBefore} from './helpers/c-inline-before-move.js';
import {allHalExamples,halExampleFor} from '../../src/hal-examples.js';
import {halFiles} from '../../src/peripheral-files.js';
import {DEVICE_RECIPES,recipeFor} from '../../src/device-docs-data.js';
import {exampleStatements} from '../../src/device-inline-example.js';

const BOARDS=['nucleo-f446re','nucleo-f103rb'];
const shown=value=>JSON.stringify(value,(key,v)=>v===undefined?'<undefined>':typeof v==='number'&&(!Number.isFinite(v)||Object.is(v,-0))?`<${Object.is(v,-0)?'-0':v}>`:v);
const outcome=run=>{try{return {value:run()};}catch(error){return {message:error.message,location:error.location??null};}};
function sameProgram(source,files,family,label){
 const was=outcome(()=>before.compileHal(source,files,family)),now=outcome(()=>compileHal(source,files,family));
 if('value' in was&&'value' in now){
  assert.equal(shown(now.value),shown(was.value),label);
  for(const key of ['functions','structs','unions'])assert.equal(Object.getPrototypeOf(now.value[key]),null,label+' '+key);
  for(const a of Object.keys(was.value.structs))for(const b of Object.keys(was.value.structs))if(a<b&&was.value.structs[a]===was.value.structs[b])assert.equal(now.value.structs[a],now.value.structs[b],`${label} ${a} ${b}`);
 }else assert.deepEqual({message:now.message,location:now.location},{message:was.message,location:was.location},label);
 return 'value' in was;
}
function rng(seed){let s=seed>>>0;return ()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}
const projects=[];
function collect(){
 if(projects.length)return projects;
 for(const boardId of BOARDS)for(const kind of Object.keys(allHalExamples())){
  let p;try{p=halExampleFor(kind,boardId);}catch{continue;}
  projects.push([p.code,halFiles(p),p.mcu?.family,`${boardId} ${kind}`,p]);
 }
 return projects;
}

test('the tables of the HAL structures and aliases are the ones the JavaScript had',()=>{
 assert.deepEqual(HAL_STRUCTS,before.HAL_STRUCTS);assert.deepEqual(Object.keys(HAL_STRUCTS),Object.keys(before.HAL_STRUCTS));
 assert.deepEqual(HAL_ALIASES,before.HAL_ALIASES);assert.deepEqual(Object.keys(HAL_ALIASES),Object.keys(before.HAL_ALIASES));
 for(const family of [undefined,'STM32F103RB']){
  assert.deepEqual(halStructs(family),before.halStructs(family));assert.deepEqual(Object.keys(halStructs(family)),Object.keys(before.halStructs(family)));
 }
 assert.throws(()=>halStructs('nope'),/지원하지 않는 MCU입니다: nope/);
});

test('the examples of both boards compile to the same program',{timeout:600000},()=>{
 let compiled=0;
 for(const [source,files,family,label] of collect())if(sameProgram(source,files,family,label))compiled++;
 assert.ok(compiled>100,`only ${compiled} compiled`);
});

test('what compileHal refuses is refused with the same message and place',()=>{
 const H=(name,text)=>({name,text});
 const CASES=[
  ['int main(void) {\n  return 0 +;\n}\n',[]],['int a;\nchar c = \'\';\n',[]],['#include "app.h"\nint main(void) { return f(; }\n',[H('app.h','int f(void);\nint g(void) { return 1 +; }\n')]],
  ['#include "nope.h"\n',[]],['#if 1\nint a;\n',[]],['int a = 08;\n',[]],['int main(void) { GPIO_InitTypeDef g = {0}; g.Nope = 1; return 0; }\n',[]],
  ['int main(void) { DCMI_HandleTypeDef h; return 0; }\n',[],'STM32F103RB'],['int main(void) { GPIO_InitTypeDef g; g.Alternate = 1; return 0; }\n',[],'STM32F103RB'],
  ['int main(void) { return 0; }\n',[H('lib.c','int broken( {\n')]],['int main(void) { return 0; }\n',[H('lib.c','\n\n"open\n')]],
  ['x'.repeat(300001),[]],[42,[]],['int a;','files'],['int a;',[null]],['int a;',[H('a.c','x'),H('a.c','y')]],['int main(void) { return 0; }\n',[],'nope'],['int main(void) { return 0; }\n',[],null],
  ['typedef struct { int a; } T;\nstruct S { T t; };\nint main(void) { struct S s; s.t.a = 1; return s.t.a; }\n',[]],['int toString(void) { return 1; }\nint main(void) { return toString(); }\n',[]]
 ];
 let refused=0;
 for(const [i,[source,files,family]] of CASES.entries())if(!sameProgram(source,files,family,`case ${i}`))refused++;
 assert.ok(refused>=14,`${refused} refused`);
});

test('examples broken at random compile to the same program or stop at the same place',{timeout:900000},()=>{
 const random=rng(630),all=collect();let refused=0,total=0;
 const PIECES=['#if 1','#endif','#define A 1','#include "main.h"','#include "x.h"','{','}','(',';','int q = 3;','return;','"','/*','\'','@','0x','struct S { int a; };','GPIO_InitTypeDef g = {0};','g.Pin = 1;','g.Nope = 2;'];
 for(let round=0;round<3;round++)for(let n=round;n<all.length;n+=5){
  const [source,files,family,label]=all[n],lines=source.split('\n');
  for(let k=0;k<2;k++){const at=Math.floor(random()*lines.length),how=Math.floor(random()*3);if(how===0)lines.splice(at,1);else if(how===1)lines.splice(at,0,PIECES[Math.floor(random()*PIECES.length)]);else lines[at]=lines[at].slice(0,Math.floor(random()*(lines[at].length+1)));}
  total++;if(!sameProgram(lines.join('\n'),files,family,`${label} round ${round}`))refused++;
 }
 assert.ok(refused>total/5&&refused<total,`${refused} of ${total} refused`);
});

const HELPERS=`static int twice(int v) { return v * 2; }
static int clamp(int v, int low, int high) { if (v < low) return low; if (v > high) { return high; } return v; }
static void wait_ms(uint32_t ms) { uint32_t start = HAL_GetTick(); while ((HAL_GetTick() - start) < ms) { } }
static void search(const uint8_t *data, int count) { for (int i = 0; i < count; i++) { if (data[i] == 0) return; switch (data[i]) { case 1: count--; break; default: return; } } do { count--; } while (count > 0); }
static uint8_t *buffer(void) { static uint8_t store[4]; return store; }
static int ready(void) { return HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_0) == GPIO_PIN_SET; }
static int self(int v) { return self(v - 1); }
struct point { int x; int y; };
static int sum(struct point *p) { int total = p->x; total += p->y; return total; }
static void nothing(void) { }`;
const SNIPPETS=['int x = twice(3);','int y = clamp(twice(x), 0, 10) + twice(1);','wait_ms(100);','uint8_t raw[3] = {1, 2, twice(1)};','search(raw, sizeof(raw));','if (ready() && twice(2) > 3) { x++; } else x--;','while (ready()) { wait_ms(1); }','for (int i = 0; i < twice(2); i++) { x += i; }',
 'x = ready() ? twice(1) : clamp(x, 0, 5);','x = ready() || ready();','buffer()[0] = (uint8_t)twice(2);','x = sizeof(twice(1)) + sizeof(buffer()) + sizeof(struct point) + sizeof(int *);','struct point p = {1, 2}; x = sum(&p);','nothing();','switch (twice(x)) { case 2: x = 0; break; default: x = 1; }','do { x--; } while (x > 0);',
 'static const volatile uint32_t k = 4000000000;','double d = 1.0 + 2.5e3; float f = 2;','char *s = "a\\"b"; char c = \'x\';','x = -x + !x + ~x; x++; --x;','x <<= 2; x = (x, 3);',';','break;','continue;','return;','int v = HAL_GetTick();','GPIO_InitTypeDef g = {0}; g.Pin = GPIO_PIN_5; HAL_GPIO_Init(GPIOA, &g);'];
const REFUSED=['self(1);','for (int i = 0; i < 3; i += twice(1)) { }','do { } while (ready());','x = twice();','x = ;','goto out;','x = (ready(), 1);'];
test('the helpers of an example are expanded into the same blocks',{timeout:600000},()=>{
 const seen=[];
 inlineProbe.seen=(source,helpers,prefix)=>seen.push([source,helpers,prefix]);
 try{
  for(const boardId of BOARDS){
   for(const [,,,,p] of collect().filter(([,,,label])=>label.startsWith(boardId))){
    for(const api of ['all','HAL_Init','HAL_GPIO_WritePin','HAL_Delay']){try{exampleStatements(p,api);}catch{/* an example that cannot be put into main is compared below too */}}
    try{exampleStatements(p,'all','STM_D1_');}catch{/* same */}
   }
   for(const type of Object.keys(DEVICE_RECIPES)){try{recipeFor(type,boardId);}catch{/* no recipe for this board */}}
  }
 }finally{inlineProbe.seen=null;}
 const random=rng(1963),pick=list=>list[Math.floor(random()*list.length)];
 for(const one of [...SNIPPETS,...REFUSED])seen.push(['int x = 1;\n'+one,HELPERS,'example_']);
 for(let i=0;i<400;i++)seen.push([Array.from({length:1+Math.floor(random()*6)},()=>pick(random()<0.93?SNIPPETS:REFUSED)).join('\n'),HELPERS,pick(['example_','STM_D2_','x'])]);
 let expanded=0,refused=0;
 for(const [i,[source,helpers,prefix]] of seen.entries()){
  const was=outcome(()=>inlineBefore(source,helpers,prefix)),now=outcome(()=>inlineStatements(source,helpers,prefix));
  // A helper called with too few arguments stopped on an engine error before (reading 'code' of undefined).
  if('message' in was&&/Cannot read properties/.test(was.message)){assert.match(now.message,/인자가 부족합니다/,`text ${i}`);refused++;continue;}
  assert.deepEqual(now,was,`text ${i}: ${source}`);
  if('value' in was){if(was.value!==source)expanded++;}else refused++;
 }
 assert.ok(seen.length>600&&expanded>300&&refused>20,`${seen.length} texts, ${expanded} expanded, ${refused} refused`);
});
