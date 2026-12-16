import {rustTable} from './rust-core.js';
// DAC (NUCLEO-F446RE) on the built-in interpreter: OUT1 (PA4) / OUT2 (PA5) drive their pin with DOR / 4095 × 3.3 V.
// The code is in Rust (rust/stm-core/src/interp/haldac.rs; feature 62): it runs beside the program there, follows the
// TRGO of the timers (haltim.rs), plays a table through the DMA engine (haldma.rs) and sets its own timed events. This
// side gives it what hal.js and the circuit keep: the pins, the callbacks and the pin voltage.
export const DAC_HAL_CONSTANTS=rustTable('hal_dac_constants');
export class HalDac{
 constructor(hal){this.hal=hal;this.bound=null;}
 // The DAC of this adapter on the Rust side of the runtime, made when a program first asks.
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal,pin=(name,state)=>{r.api.beforeChange?.(r.microTime);r.gpio[name]=state;r.api.changed?.(r.microTime);};
  Object.assign(r._hostFns,{'dac.callback':(name,ptr)=>{hal.callback(r,name,[ptr]);},'dac.pinFor':fn=>hal.pinFor(fn),'dac.dma':()=>{hal.dma.bind(r);},
   'dac.output':(name,value)=>{const p=r.gpio[name];if(p?.mode==='OUTPUT'&&p.value===value)return;pin(name,{mode:'OUTPUT',value});},
   'dac.release':name=>{pin(name,{mode:'ANALOG',value:0});}});
  r._list(120,0,0,!!hal.config.peripherals.DAC?.enabled);
 }
 poll(r){if(this.bound===r)r._list(122,0,0);}
 // HAL_DAC_IRQHandler (in the generated TIM6_DAC_IRQHandler) serves the DMA underrun interrupt, which this model never
 // raises: the call is accepted and does nothing.
 invoke(name,args,r){if(name!=='HAL_DAC_IRQHandler')return null;this.bind(r);r._list(123,0,0,args[0]);return (function*(){return 0;})();}
 call(name,args,r){if(!/^HAL_DAC(Ex)?_/.test(name))return undefined;this.bind(r);return r._one(121,0,0,name,...args);}
}
