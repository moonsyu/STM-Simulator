// The moving parts and digit displays of the parts catalog. Their models are in Rust (rust/stm-core/src/observers.rs,
// feature 62 stage 7): this file hands over the voltages at their pins and writes the answers into the readings.
import {Observer,WATCH} from './observer.js';

const kindOf=p=>p.type==='catalog_stepper'?(p.catalogVariant.includes('bipolar')?WATCH.bipolar:WATCH.unipolar):{catalog_encoder:WATCH.encoder,catalog_digits:WATCH.digits,catalog_tm1637:WATCH.tm1637}[p.type];
export class CatalogMotion {
 constructor(){this.states=new Map();}
 update(project,result,micros,runtime){
  if(!result||result.fault)return;
  for(const p of project.components){if(!p.catalogVariant)continue;
   const v=n=>result.voltage(`part:${p.id}:p${n}`)??NaN,kind=kindOf(p);
   let s=this.states.get(p.id);if(!s&&kind!==undefined){s=new Observer(kind,micros,p.position??0);this.states.set(p.id,s);}
   const state=p.catalogState,read=result.parts[p.id]??={on:false,current:0,voltage:0,power:0};
   if(p.catalogVariant==='servo-feedback-4')state.angle=read.angle??90;
   if(p.type==='catalog_stepper'){const [on,steps,angle,phase]=s.step([1,2,3,4,...(kind===WATCH.unipolar?[5]:[])].map(v),micros);Object.assign(read,{on:on!==0,steps,angle,phase});}
   if(p.type==='catalog_encoder'){
    const turned=s.turnCatalog(p.position);
    if(turned){const [count,direction]=turned;for(let n=1;n<=count;n++)runtime.event(micros/1000+n*2,()=>{state.quad=s.quarter(direction,true);});}
    Object.assign(read,{a:state.quad?.[0]??1,b:state.quad?.[1]??1,pressed:!!p.switch});
   }
   if(p.type==='catalog_digits'){
    // The lit segments, once for each moment.
    const lit=d=>[...'abcdefg.'].reduce((bits,c,bit)=>read.channels?.[d+':'+c]?.on?bits|1<<bit:bits,0),digits=s.step(micros===s.observedAt?[]:[0,1,2,3].map(lit),micros);
    s.observedAt=micros;read.digits=[...digits];read.on=read.digits.some(Boolean);
   }
   if(p.type==='catalog_tm1637'){
    const pin=Object.keys(runtime.gpio).find(pin=>result.uf.find('signal:'+pin)===result.uf.find(`part:${p.id}:p4`)),masterOutput=runtime.gpio[pin]?.mode==='OUTPUT';
    const [powered,ack,display,...digits]=s.step([v(1),v(2),v(3),v(4),masterOutput?1:0,state.ack?1:0],micros);
    if(!powered||(ack!==0)!==!!state.ack)state.ack=ack!==0;
    // (the display was not told to be on or off yet: `on` has no value)
    Object.assign(read,{powered:powered!==0,on:powered?Number.isNaN(display)?undefined:display!==0:false,digits});
   }
  }
 }
}
