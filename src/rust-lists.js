// Lists of numbers between JavaScript and the Rust side (rust/stm-core/src/wave.rs `input` / `answer`): what a call takes
// as a list, and what it answers in more than one number. Read an answer before the next call.
import {rustExports as wasm} from './rust-core.js';

export function input(values){new Float64Array(wasm.memory.buffer,wasm.stm_wave_input(values.length),values.length).set(values);}
export const output=()=>new Float64Array(wasm.memory.buffer,wasm.stm_wave_output(),wasm.stm_wave_output_len());
