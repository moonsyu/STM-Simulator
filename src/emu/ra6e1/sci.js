// RA6E1 SCI in asynchronous mode (UART), as FSP's r_sci_uart drives it without FIFO or DTC (RA6E1 User's Manual
// 28 Serial Communications Interface): SMR (CHR, PE/PM, STOP, CKS), BRR, SEMR (ABCS, ABCSE, BGDM, BRME), MDDR, SCR
// (TIE, RIE, TE, RE, TEIE), SSR (TDRE, RDRF, ORER, FER, PER, TEND), TDR/RDR. TXI is requested when TDR moves to the
// shift register (TDRE = 1), TEI when the last frame has gone (TEND with TEIE), RXI when RDR fills, ERI on errors;
// each request sets the IELSR slot linked to it (ICU). Frames are drawn on the TXD pin's signal line and read from
// the lines driving RXD, the same way as the STM32 USART model (logic analyzer, UART parts, other boards).
// Simple SPI (SMR.CM = 1, FSP r_sci_spi as a master): a TDR write shifts one byte out on TXD (MOSI) with the clock on SCK
// while RXD (MISO) is read, through the circuit's SPI parts (soc.spiTransfer); SPMR.CKPH/CKPOL give the SPI mode and
// SCMR.SDIR the bit order; the clock is PCLKA / (4 x 4^CKS x (BRR + 1)). TXI, RXI and TEI are the UART's events.
import { UartReceiver } from '../stm32f446/signals.js';
import { spiWave, exchangeFrame } from './spi.js';

// The registers and the order of the flags and events are on the Rust side (rust/stm-core/src/emu/ra6e1/sci.rs, feature
// 62 stage 5 ③). This class is the model's face: it draws a frame on the TXD pins, owns the receiver that reads the RXD
// line, and exchanges a byte with the SPI parts of the circuit.
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

const SCR = 0x02, RDR = 0x05;
const PARITY = ['none', 'even', 'odd'];
// ELC events (FSP bsp_elc.h, RA6E1): RXI, TXI, TEI, ERI of each channel.
export const SCI_EVENTS = { 0: 0x180, 1: 0x186, 2: 0x18c, 3: 0x192, 4: 0x198, 9: 0x1b6 };

export class Sci extends RaModel {
  constructor(soc, channel) {
    super(soc, 'SCI' + channel, KIND.RA_SCI, 0x100);
    this.channel = channel; this.call(0, channel); this.spiLog = [];
    this.reset();
    this.receiver = new UartReceiver(soc.signals, soc, { sources: () => this.rxSources(), config: () => this.rxConfig(), onFrame: f => this.received(f) });
  }
  reset() { super.reset(); this.spiLog = []; }
  // The bytes of the block: the model's.
  get r() { return viewOf(this, 'r', Uint8Array, wasm.stm_periph_regs(this._ptr), 0x40); }
  scr() { return this.r[SCR]; }
  txEnabled() { return !!(this.scr() & 0x20); }
  rxEnabled() { return !!(this.scr() & 0x10); }
  baud() { return this.call(1); }
  dataBits() { return this.call(2); }
  parity() { return PARITY[this.call(3)]; }
  stopBits() { return this.call(4); }
  frameBits() { return this.call(5); }
  frameUs() { return this.call(6); }
  txPins() { return this.soc.routedPins(this.name + '_TXD'); }
  rxPins() { return this.soc.routedPins(this.name + '_RXD'); }
  output(role) { const level = role === 'TXD' ? this.call(10, 0) : role === 'SCK' ? this.call(10, 1) : -1; return level < 0 ? null : { level }; }
  // ------------------------------------------------------------ simple SPI (clock synchronous)
  sync() { return this.call(7) !== 0; }
  syncHz() { return this.call(8); }
  spiMode() { const m = this.call(9); return { cpha: m & 1, cpol: (m >> 1) & 1, lsbFirst: !!(m & 4) }; }
  spiPins() { const one = role => this.soc.routedPins(`${this.name}_${role}`)[0]; return { sck: one('SCK'), mosi: one('TXD'), miso: one('RXD') }; }
  startSync() { this.call(16); }
  rxSources() { if (!this.rxEnabled()) return []; const [pin] = this.rxPins(); return pin ? this.soc.lineSources(pin) : []; }
  rxConfig() { const baud = this.baud(); return baud && this.rxEnabled() ? { baud, dataBits: this.frameBits(), parity: this.parity(), stopBits: this.stopBits() } : null; }
  event(k) { this.call(24, k); } // 0 RXI, 1 TXI, 2 TEI, 3 ERI
  peek(off) { return this.call(14, off); }
  readRdr() { return this.call(13); }
  writeTdr(data) { this.call(12, data); }
  startTx() { this.call(15); }
  // A frame the receiver read from the RXD line.
  received(f) { this.call(11, f.value, (f.framingError ? 1 : 0) | (f.parityError ? 2 : 0)); }
  get txBusy() { return this.call(17) !== 0; }
  get txPending() { const v = this.call(18); return v < 0 ? null : v; }
  // The end of the frame on its way (null when none is planned).
  get txEvent() { return this.call(19) !== 0 ? {} : null; }
  get rdr() { return this.call(20); }
  get stats() { return { tx: this.call(21), rx: this.call(22) }; }
  get lastRx() { const v = this.call(23); return v < 0 ? undefined : v; }
  // What the model asks of this side.
  _face(what, a, b) {
    const soc = this.soc;
    if (what === 0) return soc.clock.pclka;
    if (what === 1) { soc.raiseEvent(a); return 0; }
    if (what === 2) { soc.peripheralChanged?.(this.name); return 0; }
    if (what === 3) { this.receiver.start(soc.nowUs()); return 0; }
    if (what === 4) { soc.uartEvent?.({ instance: this.name, direction: a ? 'TX' : 'RX', bytes: [b], micros: soc.nowUs() }); return 0; }
    if (what === 5) {
      // The frame `a` (data and parity bit) on every TXD pin: when it ends.
      const baud = this.baud() || 9600, t0 = soc.nowUs();
      let end = t0 + this.frameUs();
      for (const pin of this.txPins()) {
        soc.signals.channel(`${this.name}_TXD`, `${this.name} TXD`, 'uart', [{ id: pin, label: `TXD (${pin})`, role: 'tx' }]);
        end = Math.max(end, soc.signals.uartFrame(soc.signals.line(pin), t0, a, { baud, dataBits: this.frameBits(), stopBits: this.stopBits(), parity: this.parity() }));
      }
      return end;
    }
    // Simple SPI: the byte `a` goes out on TXD (MOSI) with the clock on SCK while RXD (MISO) is read.
    const cfg = { ...this.spiMode(), hz: this.syncHz(), pins: this.spiPins() }, us = 8e6 / cfg.hz, t0 = soc.nowUs();
    const rx = exchangeFrame(soc, this.name, cfg.pins, a, 8, cfg);
    spiWave(soc, this.name, t0, a, rx, 8, us, cfg);
    this.spiLog.push({ us: t0, tx: a, rx });
    return rx;
  }
}
