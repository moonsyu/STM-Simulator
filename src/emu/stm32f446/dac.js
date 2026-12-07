import { RustPeripheral, KIND, TABLES } from './rust.js';

// DAC1 with two 12-bit channels (RM0390 14): OUT1 on PA4, OUT2 on PA5, VREF+ = 3.3 V.
// The model is on the Rust side (rust/stm-core/src/emu/stm32/dac.rs, feature 62 stage 5 ③); this class is its face.
const PINS = ['PA4', 'PA5'];
export class Dac extends RustPeripheral {
  constructor(soc) { super(soc, 'DAC', KIND.DAC); this.reset(); }
  // A trigger by the name the chip calls it (TIM6_TRGO, EXTI9 …): the model takes its TSEL value.
  trigger(name) { const tsel = TABLES.dacTsel.indexOf(name); if (tsel >= 0) this.call(0, tsel); }
  wants(name) { const tsel = TABLES.dacTsel.indexOf(name); return tsel >= 0 && this.call(1, tsel) !== 0; }
  // Output voltage on PA4 / PA5 while the channel is on (null: not driven by the DAC).
  output(pin) { const ch = PINS.indexOf(pin); if (ch < 0) return null; const v = this.call(2, ch); return Number.isNaN(v) ? null : v; }
}
