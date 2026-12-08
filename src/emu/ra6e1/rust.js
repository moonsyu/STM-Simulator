// The JavaScript face of an RA6E1 peripheral model that is on the Rust side (rust/stm-core/src/emu/ra6e1, feature 62
// stage 5 ③). The registers of these peripherals are bytes and half-words at odd places, so an access goes to the
// model with its offset and size as they are. What the model asks of its chip comes back through the import
// `emu.soc`: the time and timed events as the STM32 models ask them (src/emu/stm32f446/rust.js), everything of the
// RA chip through the model's own `_face`.
import { wasm, owns } from '../core.js';
import { within, KIND } from '../stm32f446/rust.js';

export { KIND };
export class RaModel {
  constructor(soc, name, kind, size) {
    this.soc = soc; this.name = name; this.size = size;
    this._ptr = owns(this, 'stm_periph_free', wasm.stm_periph_new(kind));
    this._events = new Map();
  }
  reset() { within(this, () => wasm.stm_periph_reset(this._ptr)); }
  read(off, size) { this.soc.sync?.(); return this._read(off, size); }
  /** A read of the model without letting time pass first (a debugger's view, where the model's read has no effect). */
  _read(off, size) { return within(this, () => wasm.stm_periph_read_reg(this._ptr, off, size, 0)) >>> 0; }
  peek(off, size) { return this.read(off, size); }
  write(off, value, size) { this.soc.sync?.(); within(this, () => wasm.stm_periph_write_reg(this._ptr, off, value, 0, size)); }
  /** A method of the model by its number. */
  call(method, a = 0, b = 0, c = 0) { return within(this, () => wasm.stm_periph_call(this._ptr, method, a, b, c)); }
  _event(n) { within(this, () => wasm.stm_periph_event(this._ptr, n)); }
}
