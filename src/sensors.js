// HC-SR04 protocol-level model. Electrical power and wiring are still checked. The trigger and echo are in Rust
// (rust/stm-core/src/observers.rs, feature 62 stage 7).
import {Observer,WATCH} from './observer.js';

export class UltrasonicSignals{
 constructor(){this.states=new Map();}
 echoHigh(micros){return Object.fromEntries([...this.states].map(([id,s])=>[id,s.echoHigh(micros)]));}
 update(project,result,micros){
   for(const p of project.components.filter(p=>p.type==='ultrasonic')){
     let s=this.states.get(p.id);if(!s){s=new Observer(WATCH.ultrasonic);this.states.set(p.id,s);}
     s.step([result?.parts[p.id]?.powered?1:0,result?.voltage(`part:${p.id}:p2`)??NaN,result?.voltage(`part:${p.id}:p4`)??NaN,p.distance],micros);
   }
 }
 pulseIn(project,result,pin,state,timeout,micros){
   if(state!==1||result?.fault)return 0;
   for(const p of project.components.filter(p=>p.type==='ultrasonic')){
     if(!result.parts[p.id]?.powered||result.uf.find(`signal:${pin}`)!==result.uf.find(`part:${p.id}:p3`))continue;
     const width=this.states.get(p.id)?.pulse(timeout,micros)??null;if(width!==null)return width;
   }
   return 0;
 }
}
