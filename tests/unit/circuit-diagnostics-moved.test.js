// The circuit's warnings moved to Rust in 1.63.82 (feature 62 stage 8). Compared here with the JavaScript they replace
// (helpers/circuit-diagnostics-before-move.js): every example, and each with wires, addresses and settings broken at random.
import test from 'node:test';
import assert from 'node:assert/strict';
import {circuitDiagnostics} from '../../src/circuit-diagnostics.js';
import {circuitDiagnostics as before} from './helpers/circuit-diagnostics-before-move.js';
import {allHalExamples,applyHalExample} from '../../src/hal-examples.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';
import {blankProject} from '../../src/project.js';
import {solveCircuit} from '../../src/engine.js';
import {PINS,activeBoard,setActiveBoard,boardPin} from '../../src/pins.js';

const outcome=f=>{try{return f();}catch(e){return {error:e.message};}};
const seen=new Set();
function same(project,label,result,pressed){
 const was=outcome(()=>before(project,result?.(),pressed));assert.deepEqual(outcome(()=>circuitDiagnostics(project,result?.(),pressed)),was,label);
 if(Array.isArray(was))for(const i of was)seen.add(i.id.split(':')[0]);
}
let seed=3;const below=n=>{seed=(seed*1103515245+12345)&0x7fffffff;return (seed>>8)%n;},pick=list=>list[below(list.length)];
function broken(p){
 const q=structuredClone(p);
 for(let k=0;k<1+below(4);k++){
  const what=below(8),wire=q.wires.length&&pick(q.wires);
  if(what<2&&wire)q.wires.splice(q.wires.indexOf(wire),1);
  else if(what===2&&wire)wire.to=pick(PINS).id;
  else if(what===3)q.wires.push({id:'x'+k,from:boardPin(pick(['5V','3V3','GND'])),to:boardPin(pick(['5V','3V3','GND','A0','D7','D13'])),color:'red'});
  else if(what===4&&q.components.length){const c=structuredClone(pick(q.components));q.components.push({...c,id:'copy'+k,name:'복사'});for(const w of q.wires.filter(w=>w.from.startsWith(`part:${c.id}:`)||w.to.startsWith(`part:${c.id}:`)))q.wires.push({...w,id:'c'+k+w.id,from:w.from.replace(`part:${c.id}:`,`part:copy${k}:`),to:w.to.replace(`part:${c.id}:`,`part:copy${k}:`)});}
  else if(what===5)q.code+='\nvoid '+pick(['SysTick_Handler','USART2_IRQHandler','EXTI15_10_IRQHandler','TIM2_IRQHandler'])+'(void) { }\n';
  else if(what===6&&q.mcu?.pins){const pin=pick(Object.keys(q.mcu.pins).concat('PA0'));q.mcu.pins[pin]={...q.mcu.pins[pin],function:pick(['ADC1_IN0','GPIO_Input','GPIO_EXTI'])};}
  else if(what===7&&q.components.length)pick(q.components).address=0x3c;
 }
 return q;
}
for(const [board,family]of [['nucleo-f446re','STM32F446RE'],['nucleo-f103rb','STM32F103RB']])test('examples and broken circuits on '+board,()=>{
 const was=activeBoard();
 try{
  setActiveBoard(board);
  for(const kind of Object.keys(allHalExamples())){
   const p=outcome(()=>applyHalExample({...blankProject(family),boardId:board},kind));if(p.error)continue;
   same(p,kind);same(p,kind+' solved',()=>solveCircuit(p,{PA5:{mode:'output',value:1}}));
   for(let i=0;i<4;i++)same(broken(p),`${kind} broken ${i}`);
  }
 }finally{setActiveBoard(was);}
});
test('an FSP project, no settings, and what a solve reports',()=>{
 const was=activeBoard(),p=applyHalExample({...blankProject('STM32F446RE'),boardId:'nucleo-f446re'},Object.keys(allHalExamples())[1]);
 same({...p,mcu:undefined},'no mcu');
 const report=fault=>()=>({...solveCircuit(p),fault,diagnostics:[{message:'가',target:{type:'part',id:'x'}},{message:'나'}],warnings:['가','전원 단락: 5V','다']});
 same(p,'reported',report(false));same(p,'fault',report(true));
 try{
  setActiveBoard('fpb-ra6e1');for(const e of RA_EXAMPLES)if(e.circuit){const c=e.circuit(),q={...blankProject('STM32F446RE'),...c,boardId:'fpb-ra6e1',mcu:e.mcu(),code:e.code};same(q,e.id);same(broken(q),e.id+' broken');}
 }finally{setActiveBoard(was);}
 for(const kind of ['short','power','open','address','config','overvoltage','irq-duplicate','runtime','runtime-general'])assert.ok(seen.has(kind),'a case of '+kind);
});
