// RA6E1 GPT (General PWM Timer): GPT1/2 (32-bit) and GPT4-7 (16-bit) in saw-wave up-count mode, as FSP r_gpt drives them
// (R_GPT_Open → GTCR/GTPR/GTCCRC·E/GTIOR/GTBER, R_GPT_Start → GTSTR, R_GPT_DutyCycleSet → GTCCRC/E + GTUDDTYC).
//
// The counter is kept as a start time and a start count (GTCNT is computed when read). An overflow (cycle end) is
// scheduled only when something depends on it: the ICU links the channel's overflow event, a buffer register (GTCCRC → A,
// GTCCRE → B, GTPBR → GTPR) waits for its transfer, or the timer runs one-shot. GTIOCnA/B drive the pins set to them
// (PSEL 00011b) with the averaged PWM level and its duty/frequency, the way the circuit reads STM32 timer outputs.
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/gpt.rs, feature 62 stage 5 ③); this class is its face.
import { RA_GPT_32BIT } from '../../ra-config.js';
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

const GTCCR = 0x4c;
/** ELC event of each channel's capture/compare A (B … F follow, +6 overflow, +7 underflow; bsp_elc.h). */
export const GPT_EVENT_BASE = Object.freeze({ 1: 0xc9, 2: 0xd2, 4: 0xe4, 5: 0xed, 6: 0xf6, 7: 0xff });

export class Gpt extends RaModel {
  constructor(soc, channel) {
    super(soc, 'GPT' + channel, KIND.RA_GPT, 0x100);
    this.channel = channel; this.max = RA_GPT_32BIT.includes(channel) ? 0xffffffff : 0xffff;
    this.call(0, channel, this.max === 0xffffffff ? 1 : 0);
    this.reset();
  }
  // The registers: the model's words.
  get r() { return viewOf(this, 'r', Uint32Array, wasm.stm_periph_regs(this._ptr), 0x40); }
  reg(off) { return this.r[off >> 2] >>> 0; }
  ccr(i) { return this.r[(GTCCR >> 2) + i] >>> 0; }
  hz() { return this.call(1); }
  period() { return this.call(2); }
  count() { return this.call(3); }
  // Schedule the next cycle end while the timer runs and something waits for it.
  plan() { this.call(4); }
  start() { this.call(5); }
  stop() { this.call(6); }
  halt() { this.call(7); }
  setCount(v) { this.call(8, v); }
  transfer(force) { this.call(9, force ? 1 : 0); }
  get running() { return this.call(13) !== 0; }
  get overflows() { return this.call(14); }
  get t0() { return this.call(15); }
  get c0() { return this.call(16); }
  // The cycle end that is planned (null when none).
  get ev() { return this.call(17) !== 0 ? {} : null; }
  oneShot() { return this.call(18) !== 0; }
  buffered() { return this.call(19) !== 0; }
  needsCycle() { return this.call(20) !== 0; }
  // What GTIOCnA/B carry, as the circuit reads a timer output: nothing, a level, or the averaged level of a PWM with
  // its duty and frequency (the model says which, and the two numbers).
  output(role) {
    const b = role === 'GTIOCB' ? 1 : 0, kind = this.call(10, b);
    if (kind < 0) return null;
    if (kind < 2) return { level: kind };
    const duty = this.call(11, b), frequency = this.call(12, b);
    return kind === 2 ? { level: 1, value: 1.65, pwm: { duty: 0.5, frequency } } : { level: duty >= 0.5 ? 1 : 0, value: 3.3 * duty, pwm: { duty, frequency } };
  }
  outputKey() { return JSON.stringify([this.output('GTIOCA'), this.output('GTIOCB')]); }
  changed() { this.soc.peripheralChanged?.(this.name); }
  // What the model asks of the chip: PCLKD, whether something takes an event, an event to raise, a change of the
  // outputs, the channels that run, and GTSTR / GTSTP / GTCLR of several channels.
  _face(what, a, b) {
    if (what === 0) return this.soc.clock.pclkd;
    if (what === 1) return this.soc.listens(a) ? 1 : 0;
    if (what === 2) this.soc.raiseEvent(a);
    else if (what === 3) this.changed();
    else if (what === 4) return this.soc.gptRunning();
    else this.soc.gptControl(a, ['start', 'stop', 'clear'][b]);
    return 0;
  }
}
