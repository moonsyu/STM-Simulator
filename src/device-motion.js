// What the moving parts and the input modules of a circuit do as time passes. Their models are in Rust
// (rust/stm-core/src/observers.rs, feature 62 stage 7): this file hands over the voltages at their pins and writes the
// answers into the readings (result.parts).
import {L298_CHANNELS} from './l298n.js';
import {MODULE_DEVICES} from './device-defs.js';
import {rustExports as wasm} from './rust-core.js';
import {Observer,WATCH} from './observer.js';

export const deviceTerminal=(p,n)=>`part:${p.id}:p${n}`;
const FIVE=new Set(['pir','servo','motor','stepper','relay','matrix']);
export function modulePowered(p,r){
 if(!r||r.fault)return false;
 return wasm.stm_obs_powered(FIVE.has(p.type)?1:0,r.voltage(deviceTerminal(p,1))??NaN,r.voltage(deviceTerminal(p,2))??NaN)!==0;
}
// The L298N channel that has both ends of a motor on its outputs: its mode (the last one found), undefined without one.
function driverMode(project,result,p){
 const net=id=>result.uf.find(id),ends=[net(`part:${p.id}:a`),net(`part:${p.id}:b`)];let mode;
 for(const driver of project.components.filter(q=>q.type==='l298n'))for(const channel of L298_CHANNELS){
  const outputs=channel.outputs.map(n=>net(`part:${driver.id}:p${n}`));
  if(ends[0]!==ends[1]&&ends.every(e=>outputs.includes(e)))mode=result.parts[driver.id]?.channels[channel.name].mode??mode;
 }
 return mode;
}
export class MotionDevices{
 constructor(){this.states=new Map();this.signals={};}
 update(project,result,micros,runtime,changed){
  this.currentResult=result;
  for(const p of project.components){
   if(!MODULE_DEVICES.includes(p.type)&&p.type!=='dc_motor')continue;
   const powered=modulePowered(p,result),v=n=>result.voltage(deviceTerminal(p,n)),high=n=>v(n)!=null&&v(n)>=2;
   let s=this.states.get(p.id);if(!s&&WATCH[p.type]!==undefined){s=new Observer(WATCH[p.type],micros,p.position??0);this.states.set(p.id,s);}
   const step=(...pins)=>s.step([powered?1:0,...pins.map(n=>v(n)??NaN)],micros);
   const read=result.parts[p.id]??={voltage:0,current:0,power:0,on:false};
   Object.assign(read,{powered,on:powered});
   if(p.type==='servo'){const [on,angle,target,pulse]=step(3);Object.assign(read,{on:on!==0,angle,target:on?target:null,pulse:on?pulse:null});}
   if(p.type==='dc_motor'){
    const a=result.voltage(`part:${p.id}:a`),b=result.voltage(`part:${p.id}:b`),driver=driverMode(project,result,p);
    const [rpm,angle,mode,on,direction]=s.step([a??NaN,b??NaN,driver===undefined?0:driver==='brake'?2:1],micros);
    Object.assign(read,{powered:a!=null&&b!=null,on:on!==0,rpm,angle,direction,mode:['coast','drive',driver][mode]});
   }
   if(p.type==='motor'){const [rpm,angle,on,direction]=step(3,4,5);Object.assign(read,{on:on!==0,rpm,angle,direction});}
   if(p.type==='stepper'){const [on,steps,angle,phase,invalid]=step(3,4,5,6);if(invalid)read.invalidStep=true;Object.assign(read,{on:on!==0,steps,angle,phase});}
   if(p.type==='relay')Object.assign(read,{on:powered&&high(3),contact:powered&&high(3)?'NO':'NC'});
   if(p.type==='pir')Object.assign(read,{on:powered&&!!p.motion,motion:powered&&!!p.motion});
   if(p.type==='joystick')Object.assign(read,{x:v(3),y:v(4),pressed:powered&&!!p.switch});
   if(p.type==='encoder'){
    if(!this.signals[p.id])this.signals[p.id]=[1,1];
    const turned=s.turn(p.position,powered,runtime.events.length,micros);
    if(turned){
     const [count,direction,start]=turned;let at=start;
     for(let i=0;i<count;i++){at+=2000;runtime.event(at/1000,()=>{const pins=s.quarter(direction,modulePowered(p,this.currentResult));if(!pins)return;this.signals[p.id]=pins;changed(runtime.microTime);runtime.pollInterrupts();});}
    }
    Object.assign(read,{a:high(3)?1:0,b:high(4)?1:0,pending:s.waiting,pressed:!!p.switch});
   }
  }
 }
}
