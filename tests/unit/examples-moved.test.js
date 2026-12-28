// The example projects moved to Rust in 1.63.81 (feature 62 stage 8): what each one opens as is what 1.63.78 opened, by the
// hash of the whole project (tests/fixtures/examples-moved.json), for both NUCLEO boards and from an RA project.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {allHalExamples,applyHalExample,halGuideFor} from '../../src/hal-examples.js';
import {LECTURE_EXAMPLES,applyLectureExample} from '../../src/lecture-examples.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';
import {blankProject} from '../../src/project.js';
import {activeBoard,setActiveBoard} from '../../src/pins.js';

const saved=JSON.parse(readFileSync(new URL('../fixtures/examples-moved.json',import.meta.url),'utf8'));
const sorted=v=>Array.isArray(v)?v.map(sorted):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().map(k=>[k,sorted(v[k])])):v;
const hash=v=>createHash('sha256').update(JSON.stringify(sorted(JSON.parse(JSON.stringify(v))))).digest('hex').slice(0,16);
const result=f=>{try{return hash(f());}catch(e){return e.message;}};
const FAMILIES={'nucleo-f446re':'STM32F446RE','nucleo-f103rb':'STM32F103RB'};

for(const [board,family]of Object.entries(FAMILIES))test('HAL examples open as before on '+board,()=>{
 const was=activeBoard();
 try{
  for(const active of [board,'fpb-ra6e1']){
   setActiveBoard(active);const project={...blankProject(family),boardId:board,name:'x'};
   for(const kind of Object.keys(allHalExamples())){
    const now=result(()=>applyHalExample(project,kind));
    assert.equal(now,saved.hal[board][kind][0],`${kind} (${active})`);
    if(active===board)assert.equal(result(()=>halGuideFor(kind,board)),saved.hal[board][kind][1],kind+' guide');
   }
  }
 }finally{setActiveBoard(was);}
});
test('board-to-board and FSP examples open as before',()=>{
 const was=activeBoard();
 try{
  // From an RA project too: before 1.63.81 the board-to-board examples failed there (the FPB has none of their pins).
  for(const active of ['nucleo-f446re','fpb-ra6e1']){setActiveBoard(active);for(const e of LECTURE_EXAMPLES)assert.equal(result(()=>applyLectureExample(e.id).project),saved.boards[e.id],`${e.id} (${active})`);}
 }finally{setActiveBoard(was);}
 assert.deepEqual(Object.fromEntries(RA_EXAMPLES.map(e=>[e.id,hash({...e,mcu:e.mcu(),circuit:e.circuit?.()??null,files:e.files?.()??null})])),saved.ra);
});
