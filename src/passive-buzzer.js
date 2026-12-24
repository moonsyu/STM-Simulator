// Decode the voltage across the actual terminals, including wires and loads.
// A DC level (also averaged PWM) cannot produce a continuous passive tone. The edges are timed in Rust
// (rust/stm-core/src/observers.rs, feature 62 stage 7).
import {Observer,WATCH} from './observer.js';

export class PassiveBuzzers {
  constructor(){this.states=new Map();}
  update(project,result,micros){
    if(!result||result.fault){this.states.clear();return;}
    const present=new Set();
    for(const p of project.components){
      if(p.type!=='passive_buzzer')continue;
      present.add(p.id);
      const read=result.parts[p.id],a=result.voltage(`part:${p.id}:a`),b=result.voltage(`part:${p.id}:b`);
      if(!read)continue;
      if(a==null||b==null){this.states.delete(p.id);Object.assign(read,{on:false,frequency:0,duty:0});continue;}
      let s=this.states.get(p.id);if(!s){s=new Observer(WATCH.passive_buzzer);this.states.set(p.id,s);}
      const [frequency,duty]=s.step([Math.abs(a-b)],micros);
      Object.assign(read,{on:frequency>0,frequency,duty});
    }
    for(const id of this.states.keys())if(!present.has(id))this.states.delete(id);
  }
}
