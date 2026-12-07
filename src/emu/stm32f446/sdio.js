import { field } from './core.js';
import { RustPeripheral, KIND } from './rust.js';

// SDIO host (RM0390 section 29): command path state machine with short/long
// responses and timeouts, data path with 32-word FIFO, block transfers,
// polling / interrupt / DMA (DMA2 stream 3/6 channel 4).
// The model is on the Rust side (rust/stm-core/src/emu/stm32/sdio.rs, feature 62 stage 5 ③) and talks to the card's
// model there (sdcard.rs). This class is its face: it answers which card is in the slot and keeps the log.
const POWER = 0x00;
const KINDS = ['none', 'r1', 'r1b', 'r2', 'r3', 'r6', 'r7'];

export class Sdio extends RustPeripheral {
  constructor(soc) { super(soc, 'SDIO', KIND.SDIO); this.log = []; this.reset(); }
  card() { return this.soc.sdCard?.() ?? null; }
  clockHz() { return this.call(0); }
  width() { return this.call(1); }
  afOutput(role) { return role === 'CK' && field(this.get(POWER), 0, 2) === 3 ? { level: 0, value: 1.65 } : role.startsWith('D') || role === 'CMD' ? { level: 1, openDrain: false } : null; }
  // The data transfer under way (null when there is none) and the FIFO's fill.
  get xfer() { const kind = this.call(2); return kind ? { dir: kind === 1 ? 'read' : 'write', remaining: this.call(3) } : null; }
  get fifo() { return { length: this.call(4) }; }
  update() { this.call(5); }
  _face(what, a, b) {
    // The card in the slot, as the model on the Rust side knows it.
    if (what === 0) return this.card()?._ptr ?? 0;
    // A command was answered (a: its index, and above it the kind of answer; 7: none came in time).
    if (what === 1) { this.log.push({ index: a & 255, arg: b, type: KINDS[a >> 8] ?? 'timeout' }); if (this.log.length > 200) this.log.shift(); return 0; }
    this.log = [];
    return 0;
  }
}
