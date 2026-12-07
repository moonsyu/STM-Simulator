import { Adc } from '../stm32f446/adc.js';
import { KIND, TABLES } from '../stm32f446/rust.js';

// ADC1/2 of the STM32F103 (RM0008 section 11). Same register offsets as the F446 ADC, but a fixed 12-bit
// resolution, (sample + 12.5) ADC cycles per conversion with ADCCLK = PCLK2 / ADCPRE (RCC), the CR2 control
// bits of the F1 (ADON restarts a conversion, SWSTART/JSWSTART need EXTTRIG/JEXTTRIG with EXTSEL = 111),
// self-clearing RSTCAL/CAL, and the temperature sensor / VREFINT on channels 16 / 17 (TSVREFE).
// The model is on the Rust side (rust/stm-core/src/emu/stm32/adc.rs, feature 62 stage 5 ③); this class is its face.
export class AdcF1 extends Adc {
  constructor(soc, name, index) { super(soc, name, index, KIND.ADC_F1); }
  get extsel() { return TABLES.adcExtselF1; }
  get jextsel() { return TABLES.adcJextselF1; }
  adcclk() { return this.soc.clock.adc || this.soc.clock.pclk2 / 2; }
}
