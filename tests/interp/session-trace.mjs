// What a run of every example looks like from outside, tick by tick: the steps the interpreter counted, the time, the
// pins, and what was printed, sent and warned. Recorded with the JavaScript interpreter before it moved to Rust
// (tests/fixtures/moved-interp) and compared with the Rust one by tests/interp/runtime-moved.test.js.
//
// To record again (only with the interpreter the fixture is to describe):
//   node tests/interp/session-trace.mjs tests/fixtures/moved-interp/session-traces-<version>.json
import fs from 'node:fs';
import {SimulationSession} from '../../src/session.js';
import {projectForBoard,validateProject,exampleProject} from '../../src/project.js';
import {allHalExamples,halExampleFor} from '../../src/hal-examples.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';

const TICKS=120,STEP_MS=2.5,MARK=20;
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
const brief=value=>{try{return typeof value==='string'?value:JSON.stringify(value);}catch{return String(value);}};
function raProject(e){
 const p={...projectForBoard('fpb-ra6e1'),mcu:e.mcu(),code:e.code};
 if(e.files)p.firmware={...p.firmware,files:e.files()};
 if(e.circuit){const c=e.circuit();p.components=c.components;p.wires=c.wires;delete p.surfaces;}
 return p;
}
/** [[id, () => project]]: every HAL example of the two STM32 boards, every FSP example, and the sketch of a new project. */
export function exampleProjects(){
 const list=[['sketch',()=>exampleProject()]];
 for(const boardId of ['nucleo-f446re','nucleo-f103rb'])for(const kind of Object.keys(allHalExamples()))list.push([`${boardId}/${kind}`,()=>halExampleFor(kind,boardId)]);
 for(const e of RA_EXAMPLES)list.push([`fpb-ra6e1/${e.id}`,()=>raProject(e)]);
 return list;
}
export function traceOf(make){
 const log={print:[],uart:0,trace:0,warn:[]};
 let session,hash=2166136261;const marks=[];let error=null,ticks=0;
 try{
  session=new SimulationSession(validateProject(make()),{print:t=>log.print.push(String(t)),uart:()=>{log.uart++;},trace:()=>{log.trace++;},warn:m=>log.warn.push(String(m))});
  for(;ticks<TICKS;ticks++){
   session.tick((ticks+1)*STEP_MS);
   const r=session.runtime;
   hash=mix(hash,`${r.steps}|${r.microTime}|${r.finished}|${log.print.length}|${log.uart}|${log.trace}|${log.warn.length}|${brief(r.gpio)}`);
   if((ticks+1)%MARK===0)marks.push(hash);
  }
 }catch(e){error=String(e?.message??e);}
 return {ticks,hash,marks,error,prints:log.print.length,firstPrints:log.print.slice(0,4).map(t=>t.slice(0,80)),lastPrint:(log.print.at(-1)??'').slice(0,80),uart:log.uart,trace:log.trace,warn:log.warn.slice(0,4),
  location:session?.runtime?.location??null,resets:session?.runtime?.resetCount??0};
}
export function traceAll(){
 const out={};
 for(const [id,make]of exampleProjects()){let made;try{made=make();}catch{continue;}out[id]=traceOf(()=>made);}
 return out;
}
if(process.argv[1]&&import.meta.url.endsWith(process.argv[1].replace(/\\/g,'/').split('/').pop())&&process.argv[2]){
 const traces=traceAll();
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript interpreter (src/runtime.js of 1.63.63). TICKS '+TICKS+', STEP_MS '+STEP_MS+'.',traces},null,1));
 const all=Object.values(traces);
 console.log(all.length,'examples,',all.filter(t=>t.error).length,'with an error,',all.reduce((n,t)=>n+t.prints,0),'prints,',all.reduce((n,t)=>n+t.uart,0),'uart events');
}
