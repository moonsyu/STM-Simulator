import { RustPeripheral, KIND } from './rust.js';
import { DMA_REQUESTS, IRQ } from './tables.js';

// DMA1/DMA2 (RM0390 section 9): 8 streams x 8 channels, request mapping,
// P2M / M2P / M2M, normal / circular / double buffer, data width packing
// through a byte FIFO, HT/TC/TE/FE flags and stream interrupts.
// The model is on the Rust side (rust/stm-core/src/emu/stm32/dma.rs, feature 62 stage 5 ③); this class is its face.
// A request is a name here (USART2_RX, TIM3_CH1): the model knows it by the number `requestId` gives it.
export class DmaFace extends RustPeripheral {
  constructor(soc, name, kind) {
    super(soc, name, kind);
    this._ids = new Map(); this._names = []; this._addresses = new Map();
  }
  requestId(name) {
    let id = this._ids.get(name);
    if (id === undefined) { id = this._names.length; this._ids.set(name, id); this._names.push(name); }
    return id;
  }
  // The address of a request's data register (a stream may be told by it), -1 when it has none.
  requestAddress(name) {
    let addr = this._addresses.get(name);
    if (addr === undefined) { const a = this.soc.requestAddress(name); addr = a == null ? -1 : a >>> 0; this._addresses.set(name, addr); }
    return addr;
  }
  // One request: transfer a single peripheral-sized item. Returns true if work was done.
  service(name) { return this.call(1, this._ids.get(name) ?? -1, this.requestAddress(name)) !== 0; }
  remaining(name) { return this.call(2, this._ids.get(name) ?? -1, this.requestAddress(name)); }
  get stats() { return { transfers: this.call(3) }; }
}

export class Dma extends DmaFace {
  constructor(soc, name) {
    super(soc, name, KIND.DMA);
    DMA_REQUESTS[name].forEach((channels, stream) => channels.forEach((text, channel) => {
      for (const request of (text || '').split(' ').filter(Boolean)) this.call(0, stream, channel, this.requestId(request));
    }));
  }
  // The requests the channel selected on a stream serves.
  requestsOf(stream) { return (DMA_REQUESTS[this.name][stream][(this.call(4, stream, 0) >>> 25) & 7] || '').split(' ').filter(Boolean); }
  _face(what, n, on) {
    if (what === 0) { this.soc.irqNumber(IRQ[`${this.name}_Stream${n}`], `${this.name}s${n}`, !!on); return 0; }
    // A transfer is complete: told to the chip when it listens for it.
    if (this.soc.dmaEot) { const name = this.soc.requestOf?.(this, { requests: () => this.requestsOf(n) }); if (name) this.soc.dmaEot(name); }
    return 0;
  }
}
