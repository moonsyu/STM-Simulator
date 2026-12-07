import { KIND } from '../stm32f446/rust.js';
import { DmaFace } from '../stm32f446/dma.js';
import { DMA1_REQUESTS, DMA1_IRQ_BASE } from './tables.js';

// DMA1 of the STM32F103 (RM0008 section 13): 7 channels, each wired to fixed requests (ORed),
// P2M / M2P / M2M, normal / circular, PSIZE/MSIZE packing, GIF/TCIF/HTIF/TEIF flags per channel.
// Same service interface as the F446 model (service / remaining) so peripherals drive both alike.
// The model is on the Rust side (rust/stm-core/src/emu/stm32/dma.rs, feature 62 stage 5 ③); this class is its face.
export class DmaF1 extends DmaFace {
  constructor(soc, name = 'DMA1') {
    super(soc, name, KIND.DMA_F1);
    DMA1_REQUESTS.forEach((requests, channel) => { for (const request of requests) this.call(0, channel, 0, this.requestId(request)); });
  }
  // A channel is told by its requests only.
  requestAddress() { return -1; }
  // Debugger view of the registers (channel state lives outside the word array).
  peek(off, size) { const v = this.readReg(off & ~3); return size === 4 ? v : (v >>> ((off & 3) * 8)) & (size === 1 ? 0xff : 0xffff); }
  _face(what, n, on) { this.soc.irqNumber(DMA1_IRQ_BASE + n, `dma1c${n}`, !!on); return 0; }
}
