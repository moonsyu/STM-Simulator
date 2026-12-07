import { Peripheral, field } from './core.js';
import { RustPeripheral, KIND, TABLES, ADC_PINS } from './rust.js';

// ADC1/2/3 + common registers (RM0390 section 13): single / continuous / scan,
// regular and injected sequences, software and timer triggers, EOC/EOCS,
// overrun, analog watchdog, DMA (DDS) and internal temperature / VREFINT.
// The model of an ADC is on the Rust side (rust/stm-core/src/emu/stm32/adc.rs, feature 62 stage 5 ③); `Adc` is its
// face. The common registers read the ADCs beside them and stay here until the chip moves.
const SR = 0x00, DR = 0x4c;
export { ADC_PINS };

export class AdcCommon extends Peripheral {
  constructor(soc) { super(soc, 'ADC_COMMON', 0x100); this.reset(); }
  readReg(off) {
    if (off === 0x00) { let v = 0; this.soc.adcs.forEach((a, i) => { v |= (a.get(SR) & 0x3f) << (i * 8); }); return v; }
    if (off === 0x08) return (this.soc.adcs[0].get(DR) & 0xffff) | ((this.soc.adcs[1].get(DR) & 0xffff) << 16);
    return this.get(off);
  }
  prescaler() { return (field(this.get(0x04), 16, 2) + 1) * 2; }
}

export class Adc extends RustPeripheral {
  constructor(soc, name, index, kind = KIND.ADC) { super(soc, name, kind, 0x100); this.index = index; this.call(0, index); this.reset(); }
  get extsel() { return TABLES.adcExtsel; }
  get jextsel() { return TABLES.adcJextsel; }
  adcclk() { return this.soc.clock.pclk2 / this.soc.adcCommon.prescaler(); }
  // A trigger by the name the chip calls it (TIM2_TRGO, EXTI11 …): the model takes its EXTSEL / JEXTSEL values.
  trigger(name) { this.call(1, this.extsel.indexOf(name), this.jextsel.indexOf(name)); }
  wants(name) { return this.call(2, this.extsel.indexOf(name), this.jextsel.indexOf(name)) !== 0; }
  get stats() { return { conversions: this.call(3) }; }
  // The sample time of a channel in ADC clock cycles, and how long one conversion of it takes.
  sampleCycles(ch) { return this.call(5, ch); }
  conversionUs(ch) { return this.call(6, ch); }
  resolution() { return this.call(7); }
  on() { return this.call(8) !== 0; }
  get dmaPending() { return this.soc.dmaLineActive(this.name); }
  // What the model asks of this side: the ADC clock, ADC_CCR of the common block, and the one warning it gives.
  _face(what) {
    if (what === 0) return this.adcclk();
    if (what === 1) return this.soc.adcCommon.get(0x04);
    this.soc.env.warn?.(`${this.name}: 단일 변환 모드라 HAL_ADC_GetValue가 같은 값을 돌려줍니다. 매번 HAL_ADC_Start · HAL_ADC_PollForConversion을 부르거나 ${this.name === 'ADC1' ? 'Pinout의 ADC1에서 ' : ''}Continuous Conversion Mode를 켜세요.`);
    return 0;
  }
}
