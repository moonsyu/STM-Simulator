import { Rcc } from '../stm32f446/rcc.js';
import { KIND } from '../stm32f446/rust.js';

// RCC of the STM32F103 (RM0008 section 7). HSI 8 MHz, HSE 8 MHz (ST-LINK MCO on NUCLEO-64),
// PLL = HSI/2 or HSE(/2) x 2..16, SYSCLK switches only to a ready source, APB timers run at x2
// when their bus is divided, and the ADC clock is PCLK2 / ADCPRE.
// The model is on the Rust side (rust/stm-core/src/emu/stm32/rcc.rs, feature 62 stage 5 ③); this class is its face.
export const HSI_HZ = 8e6, HSE_HZ = 8e6, LSE_HZ = 32768, LSI_HZ = 40000;

export class RccF1 extends Rcc {
  constructor(soc) { super(soc, KIND.RCC_F1); }
  // Where RCC_CSR (the reset flags) is on this chip.
  get csrOffset() { return 0x24; }
}
