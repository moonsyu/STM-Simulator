// RA6E1 RSPI (SPI0/SPI1) as a master, as FSP's r_spi drives it without DTC (registers from R7FA6E10F.h R_SPI0_Type):
//   R_SPI_Open writes SPCR (SPRIE, SPTIE, SPEIE, MSTR, SPMS), SSLP, SPBR, SPCMD0 (CPHA, CPOL, BRDV, SSLA, SSLKP, LSBF),
//   SPCR2 (SCKASE) and SPCR3 (CENDIE); R_SPI_Write/Read/WriteRead set the frame length (SPDCR SPBYT/SPLW, SPCMD0.SPB) and
//   then SPCR |= SPTIE | SPE, which requests TXI with the transmit buffer empty (SPTEF). The TXI ISR writes SPDR; the buffer
//   moves to the shift register at once when it is idle (SPTEF again: TXI for the next frame), each finished frame fills the
//   receive buffer (SPRF, RXI), and when the last frame is out with nothing buffered the communication ends (CENDF, TEI).
//   The TEI ISR checks SPSR.IDLNF = 0 and clears SPE.
// Each frame is exchanged with the SPI parts on the RSPCK/MOSI/MISO nets through soc.spiTransfer (the same devices the
// STM32 SPI model reaches, byte by byte, MSB byte first) and drawn on the logic analyzer. In SPI operation (SPMS = 0)
// SSL0 is driven active from the first frame and, with SSLKP set as r_spi does in master mode, kept until SPE is cleared.
// With SPCR2.SCKASE (RSPCK auto-stop, set by r_spi in master mode) a frame waits before its last bit while the receive
// buffer is full, so a fast bit rate cannot overrun the RXI ISR.
// The frame length comes from SPCMD0.SPB alone; SPDCR (SPBYT/SPLW) only says which SPDR access width software uses.
// The registers and the order of the flags and events are on the Rust side (rust/stm-core/src/emu/ra6e1/spi.rs, feature
// 62 stage 5 ③). The class below is the model's face: it exchanges a frame with the SPI parts and draws it.
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

const SPCR = 0x00, SPCMD0 = 0x10;
const SPE = 0x40, MSTR = 0x08, SPMS = 0x01;
// ELC events (FSP bsp_elc.h, RA6E1): + 0 RXI, 1 TXI, 2 IDLE, 3 ERI, 4 TEI.
export const SPI_EVENT_BASE = Object.freeze({ 0: 0x1c4, 1: 0x1c9 });
const reverse = (v, bits) => { let r = 0; for (let i = 0; i < bits; i++) r |= ((v >>> i) & 1) << (bits - 1 - i); return r >>> 0; };

/** Draws one frame on the logic analyzer lines (SCK, MOSI, MISO) and names the channel, like the STM32 SPI model. */
export function spiWave(soc, name, t0, tx, rx, bits, us, cfg) {
  const { sck, mosi, miso, nss } = cfg.pins; if (!sck) return;
  const sig = soc.signals, S = sig.line(sck, cfg.cpol), half = us / bits / 2;
  S.protocol = 'spi';
  const M = mosi ? sig.line(mosi) : null, I = miso ? sig.line(miso) : null;
  if (M) M.protocol = 'spi'; if (I) I.protocol = 'spi';
  const start = Math.max(t0, S.end ?? 0);
  for (let i = 0; i < bits; i++) {
    const k = cfg.lsbFirst ? i : bits - 1 - i, t = start + i * 2 * half, setup = cfg.cpha ? t + half * 0.05 : t - half * 0.1;
    if (cfg.cpha) S.push(t, cfg.cpol ^ 1);
    M?.push(setup, (tx >>> k) & 1); I?.push(setup, (rx >>> k) & 1);
    if (cfg.cpha) S.push(t + half, cfg.cpol); else { S.push(t + half, cfg.cpol ^ 1); S.push(t + 2 * half, cfg.cpol); }
  }
  S.end = start + us; if (M) M.end = S.end; if (I) I.end = S.end;
  sig.channel(name, name, 'spi', [{ id: sck, label: `SCK (${sck})`, role: 'sck' }, { id: mosi, label: `MOSI (${mosi})`, role: 'mosi' }, { id: miso, label: `MISO (${miso})`, role: 'miso' }, { id: nss ?? null, label: `NSS (${nss ?? '-'})`, role: 'nss' }], { cpol: cfg.cpol, cpha: cfg.cpha, bits, lsbFirst: cfg.lsbFirst });
  sig.annotate(name, { t: start, protocol: 'spi', mosi: tx, miso: rx });
}

/** One frame of `bits` (8/16/20/24/32) through byte-wide devices: MSB byte first on the wire, bits reversed for LSB first. */
export function exchangeFrame(soc, name, pins, value, bits, cfg) {
  const wire = cfg.lsbFirst ? reverse(value, bits) : value, bytes = Math.ceil(bits / 8);
  let rx = 0;
  for (let b = bytes - 1; b >= 0; b--) rx = (rx * 256 + ((soc.spiTransfer(name, pins, (wire >>> (b * 8)) & 0xff, cfg) ?? 0xff) & 0xff)) >>> 0;
  if (bits % 8) rx &= (2 ** bits - 1);
  return cfg.lsbFirst ? reverse(rx, bits) : rx;
}

export class Rspi extends RaModel {
  constructor(soc, channel) { super(soc, 'SPI' + channel, KIND.RA_SPI, 0x100); this.channel = channel; this.call(0, channel); this.log = []; this.reset(); }
  reset() { super.reset(); this.log = []; }
  // The bytes of the block: the model's.
  get r() { return viewOf(this, 'r', Uint8Array, wasm.stm_periph_regs(this._ptr), 0x40); }
  // ------------------------------------------------------------ settings
  spcr() { return this.r[SPCR]; }
  spcmd() { return this.r[SPCMD0] | (this.r[SPCMD0 + 1] << 8); }
  enabled() { return !!(this.spcr() & SPE); }
  master() { return !!(this.spcr() & MSTR); }
  bits() { return this.call(1); }
  hz() { return this.call(2); }
  config() { const c = this.spcmd(); return { cpha: c & 1, cpol: (c >> 1) & 1, lsbFirst: !!(c & 0x1000), hz: this.hz(), pins: this.pins() }; }
  pins() {
    const one = role => this.soc.routedPins(`${this.name}_${role}`)[0];
    return { sck: one('RSPCK'), mosi: one('MOSI'), miso: one('MISO'), nss: this.spcr() & SPMS ? undefined : one('SSL0') };
  }
  slaveSelected() { return false; } // master only (the session asks every SPI of a peer board)
  raise(k) { this.call(14, k); }
  // The level the module drives on its pins: RSPCK idles at CPOL, SSL0 is active (SSLP) while selected; MISO is an input.
  output(role) { const n = ['RSPCK', 'MOSI', 'SSL0'].indexOf(role), level = n < 0 ? -1 : this.call(3, n); return level < 0 ? null : { level }; }
  selectSlave(on) { this.call(5, on ? 1 : 0); }
  peek(off, size = 1) { return this.call(4, off, size); }
  writeData(value) { this.call(6, value); }
  startFrame() { this.call(7); }
  endFrame(rx, bit = 0) { this.call(8, rx, bit); }
  get tx() { const v = this.call(9); return v < 0 ? null : v; }
  get rxBuf() { return this.call(10); }
  // The frame on its way: null, or an object (`held` when RSPCK is stopped before the last bit).
  get frame() { const k = this.call(11); return k === 0 ? null : k === 2 ? { held: true } : {}; }
  get ssl() { return this.call(12) !== 0; }
  get stats() { return { frames: this.call(13) }; }
  // What the model asks of this side: PCLKA, an event to raise, a change of the pins, and a frame to exchange.
  _face(what, a, b) {
    const soc = this.soc;
    if (what === 0) return soc.clock.pclka;
    if (what === 1) { soc.raiseEvent(a); return 0; }
    // SSL0 asserted or negated: through selectSlave, so what watches that method sees every change.
    if (what === 4) { this.selectSlave(!!a); return 0; }
    if (what === 2) { soc.peripheralChanged?.(this.name); return 0; }
    // The frame `a` of `b` bits (nothing to send: NaN) through the SPI parts on the nets, drawn on the lines.
    const send = Number.isNaN(a) ? null : a, cfg = this.config(), us = b * 1e6 / cfg.hz, t0 = soc.nowUs();
    const rx = exchangeFrame(soc, this.name, cfg.pins, send, b, cfg);
    spiWave(soc, this.name, t0, send, rx, b, us, cfg);
    this.log.push({ us: t0, tx: send, rx, bits: b });
    return rx;
  }
}
