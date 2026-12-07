import { rustTable } from '../../rust-core.js';
import { RustPeripheral, KIND, nameIndex } from './rust.js';

// RCC (RM0390 section 6). Oscillator ready flags follow ON bits after short
// delays, SYSCLK switches only to a ready source, and every bus frequency change
// updates machine.clock and the SoC time base.
// The model is on the Rust side (rust/stm-core/src/emu/stm32/rcc.rs, feature 62 stage 5 ③); this class is its face.
export const HSI_HZ = 16e6, HSE_HZ = 8e6, LSE_HZ = 32768, LSI_HZ = 32000;

// The bus each peripheral's enable bit is on.
export const PERIPHERAL_BUS = Object.fromEntries(rustTable('emu_peripheral_bus'));

export class Rcc extends RustPeripheral {
  constructor(soc, kind = KIND.RCC) { super(soc, 'RCC', kind); this.reset(); }
  clockEnabled(name) { const i = nameIndex(name); return i < 0 ? true : this.call(0, i) !== 0; }
  get mcoHz() { return this.call(1); }
  sysclk() { return this.call(2); }
}
