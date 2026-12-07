import { IRQ } from './tables.js';
import { RustPeripheral, KIND, nameIndex } from './rust.js';
import { wasm } from '../core.js';

// General-purpose / advanced / basic timers (RM0390 sections 12-16).
// The model is on the Rust side (rust/stm-core/src/emu/stm32/timer.rs, feature 62 stage 5 ③); this class is its face.
export const TIMER_INFO = {
  TIM1: { channels: 4, bits: 16, advanced: true, apb: 2, irq: { up: IRQ.TIM1_UP_TIM10, cc: IRQ.TIM1_CC, brk: IRQ.TIM1_BRK_TIM9, trg: IRQ.TIM1_TRG_COM_TIM11 } },
  TIM8: { channels: 4, bits: 16, advanced: true, apb: 2, irq: { up: IRQ.TIM8_UP_TIM13, cc: IRQ.TIM8_CC, brk: IRQ.TIM8_BRK_TIM12, trg: IRQ.TIM8_TRG_COM_TIM14 } },
  TIM2: { channels: 4, bits: 32, apb: 1, irq: IRQ.TIM2 }, TIM5: { channels: 4, bits: 32, apb: 1, irq: IRQ.TIM5 },
  TIM3: { channels: 4, bits: 16, apb: 1, irq: IRQ.TIM3 }, TIM4: { channels: 4, bits: 16, apb: 1, irq: IRQ.TIM4 },
  TIM6: { channels: 0, bits: 16, basic: true, apb: 1, irq: IRQ.TIM6_DAC }, TIM7: { channels: 0, bits: 16, basic: true, apb: 1, irq: IRQ.TIM7 },
  TIM9: { channels: 2, bits: 16, upOnly: true, apb: 2, irq: IRQ.TIM1_BRK_TIM9 }, TIM12: { channels: 2, bits: 16, upOnly: true, apb: 1, irq: IRQ.TIM8_BRK_TIM12 },
  TIM10: { channels: 1, bits: 16, upOnly: true, apb: 2, irq: IRQ.TIM1_UP_TIM10 }, TIM11: { channels: 1, bits: 16, upOnly: true, apb: 2, irq: IRQ.TIM1_TRG_COM_TIM11 },
  TIM13: { channels: 1, bits: 16, upOnly: true, apb: 1, irq: IRQ.TIM8_UP_TIM13 }, TIM14: { channels: 1, bits: 16, upOnly: true, apb: 1, irq: IRQ.TIM8_TRG_COM_TIM14 },
};
// The numbers of the model's state the fields below read (`M_GET` of timer.rs).
const FIELD = { c0: 0, u0: 1, arr: 2, psc: 3, rcr: 4, repetition: 5, down: 8, burst: 9 };

export class Timer extends RustPeripheral {
  constructor(soc, name) {
    super(soc, name, KIND.TIMER);
    this.info = TIMER_INFO[name];
    this.reset();
  }
  // What kind of timer this is: the model takes it as numbers.
  get info() { return this._info; }
  set info(info) {
    this._info = info;
    this.call(0, nameIndex(this.name), info.channels, info.bits | (info.advanced ? 0x100 : 0) | (info.basic ? 0x200 : 0) | (info.upOnly ? 0x400 : 0) | (info.apb << 12));
    if (typeof info.irq === 'number') this.call(1, info.irq, -1, 0);
    else { this.call(1, info.irq.up, info.irq.cc, 0); this.call(1, info.irq.trg, info.irq.brk, 1); }
  }
  get max() { return this._info.bits === 32 ? 0xffffffff : 0xffff; }
  set max(_) { /* follows info.bits */ }
  sync(now = this.soc.now()) { this.call(2, now); }
  schedule() { this.call(3); }
  refreshOutputs() { this.call(4); }
  updateIrq() { this.call(11); }
  counter() { return this.call(7); }
  // Encoder mode keeps CNT directly in u0 regardless of DIR.
  get encoderCount() { return this.call(8); }
  channelPin(ch) { return this.soc.routedPins(`${this.name}_CH${ch + 1}`)[0] ?? null; }
  // Edge on a GPIO pin; dispatch to capture / encoder / slave logic.
  pinEdge(pin, level) {
    let mask = 0;
    for (let ch = 0; ch < this._info.channels; ch++) if (this.channelPin(ch) === pin) mask |= 1 << ch;
    if (mask) this.call(5, mask, level);
  }
  // AF output state for signal TIMx_CHy / TIMx_CHyN, or null when the channel is an input.
  afOutput(role) {
    const m = /^CH(\d)(N?)$/.exec(role); if (!m) return null;
    const at = this.call(6, Number(m[1]) - 1, m[2] === 'N' ? 1 : 0);
    if (at === -1) return null;
    if (at === -2) return { level: 0 };
    const v = new Float64Array(wasm.memory.buffer, at, 8), out = { level: v[0] };
    if (v[1]) out.value = v[2];
    if (v[3]) out.pwm = { duty: v[4], frequency: v[5] };
    out.oc = !!v[6]; out.on = !!v[7];
    return out;
  }
  get stats() { return { updates: this.call(9, 6), captures: this.call(9, 7) }; }
  get ccr() { return [10, 11, 12, 13].map(i => this.call(9, i)); }
  get ocref() { return [14, 15, 16, 17].map(i => this.call(9, i)); }
  get icCount() { return [18, 19, 20, 21].map(i => this.call(9, i)); }
  // Whether an update / compare event is scheduled.
  get scheduled() { return this.call(9, 22) !== 0; }
  get c0() { return this.call(9, FIELD.c0); }
  set c0(v) { this.call(10, v); }
}
for (const [name, index] of Object.entries(FIELD)) if (name !== 'c0') Object.defineProperty(Timer.prototype, name, { configurable: true, get() { const v = this.call(9, index); return name === 'down' ? !!v : v; } });
