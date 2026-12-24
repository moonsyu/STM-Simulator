// A part that watches the circuit over time (rust/stm-core/src/observers.rs, feature 62 stage 7): its state is in Rust,
// this object keeps the address. `step` hands over the numbers of its kind and gives the answered ones (read them before
// the next call).
import {rustExports as wasm} from './rust-core.js';
import {owns} from './emu/core.js';
import {input,output} from './rust-lists.js';

/** The kinds of observers.rs. */
export const WATCH={ultrasonic:0,passive_buzzer:1,servo:2,dc_motor:3,motor:4,stepper:5,unipolar:6,bipolar:7,encoder:8,digits:9,tm1637:10,ds18b20:11,dht11:12,dht22:13,urm09:14};
export class Observer{
 constructor(kind,micros=0,position=0){Object.defineProperty(this,'_ptr',{value:owns(this,'stm_obs_free',wasm.stm_obs_new(kind,micros,position))});}
 step(values,micros){input(values);wasm.stm_obs_step(this._ptr,micros);return output();}
 echoHigh(micros){return wasm.stm_obs_echo(this._ptr,micros)!==0;}
 /** `pulseIn`: takes the echo; null when there is none. */
 pulse(timeout,micros){const width=wasm.stm_obs_pulse(this._ptr,timeout,micros);return width<0?null:width;}
 /** An encoder's shaft was turned: [quarter steps, direction, start], null when it stands. */
 turn(position,powered,events,micros){const did=wasm.stm_obs_turn(this._ptr,position,powered?1:0,events,micros);if(did<0)throw new Error('인코더 회전 대기열이 가득 찼습니다.');return did?[...output()]:null;}
 turnCatalog(position){return wasm.stm_obs_turn_catalog(this._ptr,position)?[...output()]:null;}
 /** A scheduled quarter step is due: the pins [A, B], null without power. */
 quarter(direction,powered){return wasm.stm_obs_quarter(this._ptr,direction,powered?1:0)?[...output()]:null;}
 get waiting(){return wasm.stm_obs_waiting(this._ptr);}
}
