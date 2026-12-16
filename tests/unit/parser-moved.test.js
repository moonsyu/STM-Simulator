// Feature 62 stage 6 (1.63.61): the C parser of the built-in interpreter is on the Rust side
// (rust/stm-core/src/cparse.rs; src/parser.js calls it). It builds the tree the JavaScript parser built
// (tests/unit/helpers/parser-before-move.js is that parser as it was): compared here on every program the examples
// compile — with the structures, aliases and source maps their projects give — and on those programs broken at
// random, where both must stop with the same message at the same place.
import test from 'node:test';
import assert from 'node:assert/strict';
import {compile,parserProbe} from '../../src/parser.js';
import {compile as before} from './helpers/parser-before-move.js';
import {allHalExamples,halExampleFor} from '../../src/hal-examples.js';
import {compileHal} from './helpers/hal-source-before-move.js';
import {compileFsp} from './helpers/fsp-prelude-before-move.js';
import {halFiles} from '../../src/peripheral-files.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';
import {exampleProject} from '../../src/project.js';

// What each parser makes of a source: the tree, or the message and place it stops with.
const outcome=(parse,source,options)=>{try{return {program:parse(source,options)};}catch(error){return {message:error.message,location:error.location??null};}};
// A tree as text, with what JSON would hide made visible (a missing value, a number that is not finite, -0).
const shown=value=>JSON.stringify(value,(key,v)=>v===undefined?'<undefined>':typeof v==='number'&&(!Number.isFinite(v)||Object.is(v,-0))?`<${Object.is(v,-0)?'-0':v}>`:v);
function same(source,options,label){
 const was=outcome(before,source,options),now=outcome(compile,source,options);
 if(was.program&&now.program){
  assert.equal(shown(now.program),shown(was.program),label);
  // The tables are found by name: an object without a prototype, as before (a function named toString is not found).
  for(const key of ['functions','structs','unions'])assert.equal(Object.getPrototypeOf(now.program[key]),null,label+' '+key);
  // A structure the project gave is the same object; two names of one structure share their fields.
  for(const name of Object.keys(options?.structs??{}))assert.equal(now.program.structs[name],options.structs[name],label+' '+name);
  for(const a of Object.keys(was.program.structs))for(const b of Object.keys(was.program.structs))assert.equal(now.program.structs[a]===now.program.structs[b],was.program.structs[a]===was.program.structs[b],`${label} ${a} ${b}`);
 }else assert.deepEqual({message:now.message,location:now.location},{message:was.message,location:was.location},label);
 return !!was.program;
}

// Every source the examples hand to the parser, with its options.
const corpus=[];
function collect(){
 if(corpus.length)return corpus;
 const seen=new Set();
 parserProbe.seen=(source,options)=>{const key=source+'\u0000'+(options?.entry??'')+(options?.hal?1:0);if(!seen.has(key)){seen.add(key);corpus.push([source,options]);}};
 try{
  for(const boardId of ['nucleo-f446re','nucleo-f103rb'])for(const kind of Object.keys(allHalExamples())){
   let p;try{p=halExampleFor(kind,boardId);}catch{continue;}
   try{compileHal(p.code,halFiles(p),p.mcu?.family);}catch{/* an example the board cannot build is still a source to compare */}
  }
  for(const e of RA_EXAMPLES){try{compileFsp(e.code,e.files?.()??[],e.mcu());}catch{/* compared below all the same */}}
  try{compile(exampleProject().code);}catch{/* the Arduino-style sketch of a new project */}
 }finally{parserProbe.seen=null;}
 return corpus;
}
function rng(seed){let s=seed>>>0;return ()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}

test('the examples of the three boards parse to the same tree',{timeout:600000},()=>{
 const sources=collect();let parsed=0;
 assert.ok(sources.length>150,`${sources.length} sources`);
 for(const [i,[source,options]] of sources.entries())if(same(source,options,'source '+i))parsed++;
 assert.ok(parsed>150,`${parsed} of ${sources.length} parse`);
});

test('small programs of every construct, and what the parser refuses',()=>{
 const sketch=body=>`void setup(){}\nvoid loop(){ ${body} }`;
 const good=[
  sketch('int a = 1, b[3] = {1, 2, 3}, c[2][2] = {{1, 2}, {3, 4}}; a += b[0] << 2; a = a > 2 ? a : -a;'),
  sketch('for (int i = 0, j = 9; i < j; i++, j--) { if (i == 3) continue; else break; } do { } while (0); while (1) { return; }'),
  sketch('switch (1 + 2) { case 1: case 2: break; default: ; }'),
  sketch("char c = 'a', n = '\\n', z = '\\0'; const char *s = \"x\\ty\\\"\"; float f = 1.5f; double d = .5e3; unsigned long u = 0xFFul; int o = 017, b = 0b101;"),
  sketch('uint8_t x = (uint8_t)300; int n = sizeof(int) + sizeof x + sizeof(unsigned char *); x = ~x & !x | x ^ x; x++; --x; int *p = &n; *p = 2;'),
  '#include <Arduino.h>\n#define LED 13\n#define RATE 9.6e3 // baud\n#define NAME "bo\\"ard" /* text */\nenum Mode { OFF, ON = 4, AUTO };\ntypedef enum { A = -1, B } Small;\ntypedef struct Point { int x, y; char tag[4]; } Point;\nstruct Line { Point a; Point b; };\ntypedef union { uint32_t word; uint8_t bytes[4]; } Word;\ntypedef uint16_t u16;\nstatic const int table[] = { [1] = 5, 7 };\nPoint origin = { .x = 1, .y = 2 };\nextern volatile int ticks;\nvoid (*handler)(int);\nint add(int a, int b);\nint add(int a, int b) { return a + b; }\nvoid setup() { struct Line l; l.a.x = add(LED, AUTO); Point *q = &l.b; q->y = (int)RATE; enum Mode m = ON; u16 v = sizeof(Small); handler(v); }\nvoid loop() { LiquidCrystal lcd(1, 2, 3); }',
 ];
 for(const [i,source] of good.entries())assert.equal(same(source,undefined,'good '+i),true,'good '+i);
 const bad=['void loop(){ int x = ; }','void loop(){','int main(void){}','void loop(){ int **p; }','void loop(){ int a[2][2][2]; }','void loop(int a){}','void loop(){ x = 09; }','void loop(){ char c = \'\\q\'; }',
  'void loop(){ const char *s = "a\\x41"; }','/* open','#pragma once\nvoid loop(){}','#include <stdio.h>\nvoid loop(){}','void loop(){ int64_t x; }','struct S { int a[0]; };\nvoid loop(){}','struct S { int a; };\nstruct S { int b; };\nvoid loop(){}',
  'void loop(){ @ }','void loop(){} void loop(){}','enum { A = 1 / 0 };\nvoid loop(){}','typedef int *P;\nvoid loop(){}','void loop(){ switch (1) { x = 1; } }','union U { int *p; };\nvoid loop(){}','void loop(){ '+'('.repeat(90)+'1'+')'.repeat(90)+'; }',
  'enum { BIG = 4000000000 };\nvoid loop(){}','void loop(){ struct Nope n; }','void loop(){ 1.5u; }','void loop(){ 0x100000000; }','x'];
 for(const [i,source] of bad.entries())assert.equal(same(source,undefined,'bad '+i),false,'bad '+i+' is refused');
 // The options: a file name in the messages, another entry point, a source that is not text or too long.
 assert.equal(same('int main(void){ return 0 }',{hal:true,filename:'app.c'},'filename'),false);
 assert.equal(same('void hal_entry(void){}',{hal:true,entry:'hal_entry'},'entry'),true);
 assert.equal(same('void other(void){}',{hal:true,entry:'hal_entry'},'no entry'),false);
 assert.equal(same(undefined,undefined,'not text'),false);
 assert.equal(same('void loop(){}'+' '.repeat(50000),undefined,'too long'),false);
 assert.equal(same('void loop(){}'+' '.repeat(50000),{hal:false},'too long, hal off'),false);
});

test('the examples broken at random stop both parsers with the same message at the same place',{timeout:900000},()=>{
 const sources=collect(),random=rng(20261214),pick=list=>list[Math.floor(random()*list.length)];
 const pool=[';','{','}','(',')','[',']','=','*','&',',','.','->','++',':','?','int','struct','enum','union','typedef','const','unsigned','sizeof','case','default','return','0x','1.5f','09','"s"',"'a'","'\\q'",'/*','//','#define X 1\n','#if 0\n','@','`','\n','GPIO_TypeDef','extern','static','void','else','for','while','do'];
 let refused=0,kept=0,tried=0;
 // The longest sources take the JavaScript parser seconds each: a sample of every size.
 const sample=[...sources].sort((a,b)=>a[0].length-b[0].length).filter((_,i,all)=>i%Math.max(1,Math.floor(all.length/120))===0);
 for(const [source,options] of sample){
  const tokens=source.match(/[A-Za-z_]\w*|\d[\w.]*|\s+|"(?:\\.|[^"\\\n])*"|./g)??[];
  for(let round=0;round<3;round++){
   const broken=[...tokens],at=Math.floor(random()*broken.length),how=Math.floor(random()*4);
   if(how===0)broken.splice(at,1);else if(how===1)broken.splice(at,0,pick(pool));else if(how===2)broken[at]=pick(pool);else broken.splice(at,0,broken[Math.floor(random()*broken.length)]);
   tried++;if(same(broken.join(''),options,`sample ${tried}`))kept++;else refused++;
  }
 }
 assert.ok(refused>100&&kept>20,`${refused} refused, ${kept} still parse, of ${tried}`);
});
