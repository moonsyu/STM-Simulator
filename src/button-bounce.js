// Feature 23 — contact bounce of buttons: with `simulation.bounceMs` set, a press or release is followed by the contact
// flipping once a millisecond for that long, ending in the new state. The queue of flips is in Rust
// (rust/stm-core/src/observers.rs `Bounce`, feature 62 stage 7), which knows a button by the number its name has here.
import {rustExports as wasm,rustTable} from './rust-core.js';
import {owns} from './emu/core.js';
import {input,output} from './rust-lists.js';

/** The bounce times a project may have (ms); 0 is off. */
export const BOUNCE_MS=rustTable('bounce_times');

export class ButtonBounce{
  constructor(ms=0){
    this.ms=BOUNCE_MS.includes(ms)?ms:0;this.names=[];this.target={};
    Object.defineProperty(this,'_ptr',{value:owns(this,'stm_bounce_free',wasm.stm_bounce_new(this.ms))});
  }
  /**
   * The pressed map to use at `nowMs` when the user's buttons change from `current` to `target`. With bounce on, each
   * button that changed (from what the user's buttons were: `current` may be in the middle of a bounce) gets its flips
   * queued: the opposite state at +1 ms, the new one at +2 ms, … up to bounceMs, always ending in the new state.
   */
  press(current,target,nowMs){
    if(!this.ms)return target;
    const before=this.target;this.target={...target};
    const number=key=>{const i=this.names.indexOf(key);return i<0?this.names.push(key)-1:i;};
    input([...new Set([...Object.keys(before),...Object.keys(target||{})])].flatMap(key=>[number(key),target?.[key]?1:0]));
    wasm.stm_bounce_press(this._ptr,nowMs);
    return target;
  }
  /** The queued flips, the next one first. */
  get queue(){wasm.stm_bounce_queue(this._ptr);const v=output(),list=[];for(let i=0;i<v.length;i+=3)list.push({at:v[i],key:this.names[v[i+1]],on:v[i+2]!==0});return list;}
  /** When the next queued flip is due (ms), or Infinity. */
  nextAt(){return wasm.stm_bounce_next(this._ptr);}
  /** Applies the flips due at `nowMs` to `pressed`; returns the new map, or null when nothing was due. */
  apply(pressed,nowMs){
    if(!wasm.stm_bounce_apply(this._ptr,nowMs))return null;
    const next={...pressed},flips=output();
    for(let i=0;i<flips.length;i+=2){const key=this.names[flips[i]];if(flips[i+1])next[key]=true;else delete next[key];}
    return next;
  }
  clear(){wasm.stm_bounce_clear(this._ptr);this.target={};}
}
