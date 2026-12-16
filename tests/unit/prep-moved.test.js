// Feature 62 stage 6 (1.63.62): the preprocessor of the built-in interpreter is on the Rust side
// (rust/stm-core/src/cprep.rs; src/hal-source.js calls it). It gives the text and the line map the JavaScript one gave
// (tests/unit/helpers/hal-source-before-move.js is that code as it was): compared here on every project the examples
// preprocess, on sources written for each directive and each refusal, on those sources broken at random, and on
// random #if conditions and macro uses.
import test from 'node:test';
import assert from 'node:assert/strict';
import {prepareHalSource,evalCondition,expandMacros,prepProbe} from '../../src/hal-source.js';
import * as before from './helpers/hal-source-before-move.js';
import {allHalExamples,halExampleFor} from '../../src/hal-examples.js';
import {compileFsp} from './helpers/fsp-prelude-before-move.js';
import {halFiles} from '../../src/peripheral-files.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';

const outcome=run=>{try{return {value:run()};}catch(error){return {message:error.message,location:error.location??null};}};
function same(source,files,options,label){
 let ok=false;
 for(const withMap of [true,false]){
  const o={...options,withMap},was=outcome(()=>before.prepareHalSource(source,files,o)),now=outcome(()=>prepareHalSource(source,files,o));
  assert.deepEqual(now,was,label);ok=!('message' in was);
 }
 return ok;
}
const corpus=[];
function collect(){
 if(corpus.length)return corpus;
 prepProbe.seen=(source,files,options)=>corpus.push([source,files,options]);
 try{
  for(const boardId of ['nucleo-f446re','nucleo-f103rb'])for(const kind of Object.keys(allHalExamples())){
   let p;try{p=halExampleFor(kind,boardId);}catch{continue;}
   try{corpus.push([p.code,halFiles(p),{family:p.mcu?.family}]);}catch{/* an example without files */}
  }
  for(const e of RA_EXAMPLES){try{compileFsp(e.code,e.files?.()??[],e.mcu());}catch{/* compared below all the same */}}
 }finally{prepProbe.seen=null;}
 return corpus;
}
function rng(seed){let s=seed>>>0;return ()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}

test('the projects of the examples preprocess to the same text and line map',{timeout:600000},()=>{
 const projects=collect();let done=0;
 assert.ok(projects.length>150,`only ${projects.length} projects`);
 for(const [i,[source,files,options]] of projects.entries())if(same(source,files,options,`project ${i}`))done++;
 assert.ok(done>150,`only ${done} preprocessed`);
});

const H=(name,text)=>({name,text});
const GOOD=[
 ['#include "main.h"\n#include <stdint.h>\nint a; /* c */ int b; // d\nchar *s = "/* not */ // kept";\n',[]],
 ['#include "app.h"\n#include "Inc/app.h"\n#include "../Inc/app.h"\nint x = N + M(2, 3);\n',[H('Inc/app.h','#pragma once\n#define N 3\n#define M(a, b) a * b\nint f(void);\n'),H('Src/app.c','#include "app.h"\nint f(void) { return N; }\n')]],
 ['#define A 1\n#define B\n#if A == 1 && defined(B) && !defined C\nint yes;\n#elif A == 2\nint two;\n#else\nint no;\n#endif\n#ifdef B\nint b;\n#endif\n#ifndef B\nint nb;\n#else\nint hb;\n#endif\n',[]],
 ['#if 0\n#if UNKNOWN @ 3\n#endif\n#error skipped\n#include "none.h"\n#else\nint live;\n#endif\n',[]],
 ['#define LONG(a, b) do { \\\n  f(a); \\   \n  g(b); \\\n} while (0)\nvoid t(void) { LONG(1, "x,y"); s.LONG(1, 2); }\n/* open\n still\n closed */ int after;\n',[]],
 ['#define W 4\n#define W 4\n#define SQ(x) x * x\n#define TWICE(x) SQ(x) + SQ(x)\nint v = TWICE(W) + SQ (2);\nint w = SQ(\n',[]],
 ['#if (1 << 4) == 0x10 && 7 / 2 == 3 && ~0 == -1 && (3 > 2 ? 1 : 0) && 10UL >= 10u\nint ok;\n#endif\n#  define   SP   5  \n  #  include   "main.h"  \n',[]],
 ['int a;\r\n#define X 2\r\n#if X\r\nint b = X;\r\n#endif\r\n',[H('lib.c','int lib = 1;\r\n'),H('Drivers/x.c','#error not read'),H('startup.s','.thumb'),H('syscalls.c','#bad'),H('system_stm32f4xx.c','#bad')]],
 ['#include "virt.h"\nint a = V;\n',[],{virtual:{'virt.h':'#define V 9\n','extra.c':'int extra;\n'},headers:['stdio.h'],defines:[['PRE','1']]}],
 ['#include "own.h"\n#ifdef PRE\nint a = V;\n#endif\n',[H('src/own.h','#define V 1\n')],{virtual:{'own.h':'#define V 9\n'},headers:['stdio.h'],defines:[['PRE','']]}],
 ['#include <stdio.h>\n#ifdef STM32F103xB\nint f1;\n#else\nint f4;\n#endif\n',[],{family:'STM32F103RB'}]
];
const BAD=[
 ['#include "nope.h"\n',[]],['\n\n#include <usart.h>\n',[]],['#include nope\n',[]],['#include "a.h"\n',[H('a.h','#include "b.h"\n'),H('b.h','#include "c.h"\n')]],
 ['#if 1\nint a;\n',[]],['/* never closed\n',[]],['#endif\n',[]],['#else\n',[]],['#elif 1\n',[]],['#if 1\n#else\n#else\n#endif\n',[]],['#if 1\n#else\n#elif 1\n#endif\n',[]],
 ['#if A ==\n#endif\n',[]],['#if 1 / 0\n#endif\n',[]],['#if "text"\n#endif\n',[]],['#if 0\n#elif (2\n#endif\n',[]],['#if 0\n#elif 3 @ 4\n#endif\n',[]],
 ['#define\n',[]],['#define A 1\n#define A 2\n',[]],['#define V(a, ...) a\n',[]],['#define S(a) #a\n',[]],['#define P(a, b) a ## b\n',[]],
 ['#define M(a, b) a + b\nint x = M(1);\n',[]],['#define L(a) L(a)\nint x = L(1);\n',[]],
 ['#undef A\n',[]],['#error stop\n',[]],['#pragma pack(1)\n',[]],['#line 3\n',[]],
 ['int a;',[H('a.c','x'),H('a.c','y')]],['int a;',[H('bad name.c','x')]],['int a;',[H('a.txt','x')]],['int a;',[H('../a.c','x')]],['int a;',[{name:'a.c'}]],['int a;',[null]],['int a;',[H('a.cpp','x')]],
 ['int a;',[H('big.c','x'.repeat(300000))]],['x'.repeat(300001),[]],[42,[]],['int a;','files'],['int a;',Array.from({length:121},(_,i)=>H(`f${i}.c`,''))],
 ['#include "inc.h"\n',[H('inc.h','int a;\n#if 1\n')]],['#include "inc.h"\n',[H('inc.h','\n\n#bogus\n')]]
];
test('sources of every directive, and what the preprocessor refuses',()=>{
 for(const [i,[source,files,options]] of GOOD.entries())assert.ok(same(source,files,options??{},`good ${i}`),`good ${i} was refused`);
 for(const [i,[source,files,options]] of BAD.entries())assert.ok(!same(source,files,options??{},`bad ${i}`),`bad ${i} was accepted`);
 // The circular include of the list above needs its third file to be circular.
 assert.ok(!same('#include "a.h"\n',[H('a.h','#include "b.h"\n'),H('b.h','#include "a.h"\n#include "main.c"\n')],{},'circular'));
});

const LINES=['#if 1','#if 0','#ifdef A','#ifndef A','#ifdef USE_HAL_DRIVER','#else','#elif 1','#elif A > 1','#endif','#define A 1','#define A 2','#define B','#define F(x) ((x) + 1)','#define G(a, b) do { a = b; } while (0)',
 '#include "main.h"','#include "app.h"','#include <stdio.h>','#pragma once','/*','*/','// note','int q = F(2);','G(q, F(3));','q = F(1, 2);','char *t = "F(1) /* x */";','#if defined(A) && A == 1','#if B','x \\','#',"char c = '\\'';"];
test('the projects broken at random stop both preprocessors with the same message at the same place',{timeout:900000},()=>{
 const projects=collect(),random=rng(20261215),pick=list=>list[Math.floor(random()*list.length)];
 let refused=0,total=0;
 for(let round=0;round<4;round++)for(let n=0;n<projects.length;n+=7){
  const [source,files,options]=projects[(n+round)%projects.length],lines=source.split('\n');
  for(let k=0;k<3;k++){
   const at=Math.floor(random()*lines.length),how=Math.floor(random()*4);
   if(how===0)lines.splice(at,1);else if(how===1)lines.splice(at,0,pick(LINES));else if(how===2)lines[at]=pick(LINES);else lines.splice(at,0,lines[Math.floor(random()*lines.length)]);
  }
  const extra=random()<0.5?[...files,H('app.h',[pick(LINES),pick(LINES),pick(LINES)].join('\n'))]:files;
  total++;if(!same(lines.join('\n'),extra,options,`round ${round} project ${n}`))refused++;
 }
 assert.ok(refused>total/10&&refused<total,`${refused} of ${total} refused`);
});

const failing=run=>{try{return {value:run()};}catch(error){return {message:error.message};}};
test('random #if conditions and macro uses come out the same',()=>{
 const random=rng(62),pick=list=>list[Math.floor(random()*list.length)];
 const defs=new Map([['A','1'],['B',''],['C','(A << 3)'],['D','C + 2'],['LOOP','LOOP'],['NEG','-5'],['BIG','0xFFFFFFFF'],['Q','A ? 2 : 3']]);
 const PIECES=['A','B','C','D','NEG','BIG','Q','LOOP','NOPE','defined','defined(A)','defined NOPE','defined (','0','1','2','7','0x1F','10UL','08','4294967296','(',')','(',')','+','-','*','/','%','<<','>>','<','>','<=','>=','==','!=','&&','||','&','|','^','!','~','?',':','@','"s"',' '];
 let values=0;
 for(let i=0;i<6000;i++){
  const text=Array.from({length:1+Math.floor(random()*7)},()=>pick(PIECES)).join(random()<0.7?' ':'');
  const was=failing(()=>before.evalCondition(text,defs)),now=failing(()=>evalCondition(text,defs));
  assert.deepEqual(now,was,text);if('value' in was)values++;
 }
 assert.ok(values>300,`only ${values} conditions had a value`);
 const macros=new Map([['ADD',{params:['a','b'],body:'a + b'}],['ONE',{params:['x'],body:'x1 + x * 0x1 + "x"'}],['NONE',{params:[],body:'42'}],['ST',{params:['v'],body:'do { v++; } while (0)'}],['IF',{params:['c'],body:'if (c) return'}],['SELF',{params:['a'],body:'SELF(a)'}],['NEST',{params:['a'],body:'ADD(a, ONE(a))'}]]);
 const PARTS=['ADD','ONE','NONE','ST','IF','SELF','NEST','x','s.','p->','(',')','(',')',',',',','1','"a,b)"',"'('",'"open',' ','  ','+','ADD(1, 2)','NONE()','ONE(ADD(3, 4))','f(1, 2)','\\'];
 let expanded=0;
 for(let i=0;i<6000;i++){
  const line=Array.from({length:1+Math.floor(random()*8)},()=>pick(PARTS)).join('');
  const was=failing(()=>before.expandMacros(line,macros)),now=failing(()=>expandMacros(line,macros));
  assert.deepEqual(now,was,line);if('value' in was&&was.value!==line)expanded++;
 }
 assert.ok(expanded>300,`only ${expanded} lines were expanded`);
 assert.equal(expandMacros('ADD(1, 2)',new Map()),'ADD(1, 2)');
});

// ---- irq-duplicates.js (rust/stm-core/src/irqdup.rs) ----
import {cubeIdeHandlerDuplicates,duplicateMessage,halCallbackFor} from '../../src/irq-duplicates.js';
import * as dupBefore from './helpers/irq-duplicates-before-move.js';
import {irqHandlers} from '../../src/irq-handlers.js';
import {projectForBoard,validateProject} from '../../src/project.js';

test('handlers CubeIDE writes too are found in the same places, in sources of every shape',()=>{
 const random=rng(1962),pick=list=>list[Math.floor(random()*list.length)];
 let found=0,total=0;
 for(const boardId of ['nucleo-f446re','nucleo-f103rb']){
  const kinds=Object.keys(allHalExamples()),projects=[projectForBoard(boardId)];
  for(const kind of kinds){try{projects.push(halExampleFor(kind,boardId));}catch{/* not for this board */}}
  for(const base of projects){
   const names=['SysTick_Handler',...irqHandlers(base.mcu).map(h=>h.name)],irqs=['SysTick_IRQn',...irqHandlers(base.mcu).map(h=>h.irq)];
   for(const name of names){assert.equal(halCallbackFor(name),dupBefore.halCallbackFor(name),name);}
   const lines=()=>{const n=pick(names),i=names.indexOf(n);return pick([`void ${n}(void)`,`void ${n} ( )  {`,`void ${n}(void) {`,`void ${n}(void)\n{\n  /* USER CODE BEGIN ${irqs[i]} 0 */`,`void ${n}(void) { /* USER CODE BEGIN ${irqs[i]} 0 */ }`,`  ${n}();`,`"${n}(void) {"`,`// void ${n}(void) {`,`/* void ${n}(void) {`,'*/','{','}',
    '#if 0','#if 1','#if SIM','#if SIM == 1','#if defined(SIM) && SIM','#if 0x1','#ifdef SIM','#ifndef SIM','#ifdef OTHER','#else','#elif SIM == 0','#elif OTHER','#endif','#define SIM 0','#define SIM 1','#define SIM','#define F(x) x','  #  define   SIM   (1)','#define',
    "char c = '\\'';",'char *s = "a\\\nb";','char *e = "😀 /* \\" */";','// 한글 😀 주석','/* 😀\n😀 */','x \\','']);};
   for(let round=0;round<12;round++){
    const p=structuredClone(base),own=Array.from({length:2+Math.floor(random()*14)},lines).join(random()<0.9?'\n':'\r\n');
    p.code=random()<0.5?own:(p.code||'')+'\n'+own;
    p.firmware={...(p.firmware||{}),files:[...(p.firmware?.files||[]),{name:pick(['extra.c','Core/Src/extra.C','stm32f4xx_it.c','my_IT.c','notes.h']),text:Array.from({length:6},lines).join('\n')}]};
    const was=dupBefore.cubeIdeHandlerDuplicates(p),now=cubeIdeHandlerDuplicates(p);
    assert.deepEqual(now,was,`${boardId} ${round}\n${own}`);
    for(const d of was)assert.equal(duplicateMessage(d),dupBefore.duplicateMessage(d));
    total++;found+=was.length;
   }
  }
 }
 assert.ok(found>total/4,`${found} duplicates in ${total} sources`);
 assert.deepEqual(cubeIdeHandlerDuplicates(null),[]);assert.deepEqual(cubeIdeHandlerDuplicates({}),[]);
 assert.deepEqual(cubeIdeHandlerDuplicates(validateProject(projectForBoard('fpb-ra6e1'))),[]);
});
