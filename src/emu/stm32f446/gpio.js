import { RustPeripheral, KIND } from './rust.js';
import { afSignal } from './tables.js';

// GPIO port (RM0390 7.4). The effective electrical state of each pin is
// published to the circuit as the interpreter's runtime.gpio entry shape:
// {mode:'OUTPUT'|'INPUT'|'INPUT_PULLUP'|'INPUT_PULLDOWN'|'ANALOG', value, openDrain, pull}.
// The registers, the set / reset writes and the lock are on the Rust side (rust/stm-core/src/emu/stm32/gpio.rs,
// feature 62 stage 5 ③). This class is the port's face: it makes the object the circuit reads of a pin (with what a
// peripheral drives on it) and reads the levels of the inputs.
export class GpioPort extends RustPeripheral {
  constructor(soc, port) {
    super(soc, 'GPIO' + port, KIND.GPIO);
    this.port = port; this.index = 'ABCDEFGH'.indexOf(port);
    this.call(0, this.index);
    this.reset();
  }
  // What the model keeps for the class: the levels at the last look, and the lock sequence.
  get inputs() { return this.call(4); }
  get lock() { return { state: this.call(5), value: this.call(6) }; }
  pin(n) { return `P${this.port}${n}`; }
  // A pin in one number (the model's `describe`): mode, pull, open drain, output bit, alternate function / CNF+MODE.
  _pin(n) { return this.call(1, n); }
  moder(n) { return this._pin(n) & 3; }
  pupd(n) { return (this._pin(n) >> 2) & 3; }
  outputBit(n) { return (this._pin(n) >> 5) & 1; }
  locked(n) { return this.call(2, n); }
  publish(mask) {
    for (let n = 0; n < 16; n++) if (mask & (1 << n)) this.soc.pinState(this.pin(n), this.state(n));
  }
  publishAll() { this.publish(0xffff); }
  idr() { let v = 0; for (let n = 0; n < 16; n++) v |= this.inputBit(n) << n; return v; }
  // Called after the circuit is re-solved: detect input edges for EXTI and timers.
  refreshInputs() {
    const now = this.idr(), changed = this.call(3, now);
    if (!changed) return;
    for (let n = 0; n < 16; n++) if (changed & (1 << n)) {
      const level = (now >> n) & 1;
      this.soc.exti.gpioInput(this.index, n, level);
      this.soc.inputEdge(this.pin(n), level);
    }
  }
  _face(what, a, b) {
    // The model tells each pin a write changed (with its description), and reads the inputs through the class.
    if (what === 0) { this.soc.pinState(this.pin(a), this.state(a, b)); return 0; }
    if (what === 1) { this.soc.routingChanged(this, a); return 0; }
    this.soc.beforeInputRead?.();
    return this.idr();
  }
  af(n) { return (this._pin(n) >> 6) & 15; }
  signal(n) { const d = this._pin(n); return (d & 3) === 2 ? afSignal(this.pin(n), (d >> 6) & 15) : null; }
  // Electrical description of pin n for the circuit solver.
  state(n, d = this._pin(n)) {
    const mode = d & 3, pull = (d >> 2) & 3, openDrain = !!((d >> 4) & 1);
    const input = { mode: pull === 1 ? 'INPUT_PULLUP' : pull === 2 ? 'INPUT_PULLDOWN' : 'INPUT', value: 0 };
    if (mode === 0) return input;
    if (mode === 3) { const v = this.soc.analogOutput?.(this.pin(n)); return v == null ? { mode: 'ANALOG', value: 0 } : { mode: 'OUTPUT', value: v }; }
    if (mode === 1) return { mode: 'OUTPUT', value: (d >> 5) & 1 ? 3.3 : 0, openDrain, pull: pull === 3 ? 0 : pull };
    const out = this.soc.afOutput(afSignal(this.pin(n), (d >> 6) & 15), this.pin(n));
    if (!out) return input;
    return { mode: 'OUTPUT', value: out.value ?? (out.level ? 3.3 : 0), openDrain: openDrain || !!out.openDrain, pull: pull === 3 ? 0 : pull, ...(out.pwm ? { pwm: out.pwm } : {}), ...(out.clock ? { clock: out.clock } : {}) };
  }
  // Current input data bit (circuit level, digital Schmitt input).
  inputBit(n) {
    const d = this._pin(n);
    if ((d & 3) === 3) return 0;
    const level = this.soc.digitalIn(this.pin(n));
    if (level != null) return level;
    const s = this.state(n);
    if (s.mode === 'OUTPUT' && !(s.openDrain && s.value > 0)) return s.value > 1.65 ? 1 : 0;
    return ((d >> 2) & 3) === 1 || (s.mode === 'OUTPUT' && s.pull === 1) ? 1 : 0;
  }
  idrSilent() { return this.idr(); }
}
