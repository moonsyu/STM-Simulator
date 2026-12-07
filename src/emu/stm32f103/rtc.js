import { RustPeripheral, KIND } from '../stm32f446/rust.js';

// STM32F1 RTC (RM0008 18): a 32-bit seconds counter clocked by RTCCLK / (PRL + 1), with an alarm compare and the
// second / overflow / alarm flags. The HAL keeps the calendar date in the handle and the time of day in CNT.
// The models are on the Rust side (rust/stm-core/src/emu/stm32/rtc.rs, feature 62 stage 5 ③); these classes are their faces.
export class RtcF1 extends RustPeripheral {
  constructor(soc) { super(soc, 'RTC', KIND.RTC_F1); this.reset(); }
  // Counter value now.
  count() { return this.call(0); }
  tickUs() { return this.call(1); }
  get prl() { return this.call(2); }
  get alr() { return this.call(3); }
}

// Backup registers (RM0008 5): DR1-DR10 (16 bits) at 04-28, RTCCR 2C, CR 30, CSR 34; writable with PWR_CR.DBP.
export class BkpF1 extends RustPeripheral {
  constructor(soc) { super(soc, 'BKP', KIND.BKP_F1); this.reset(); }
}
