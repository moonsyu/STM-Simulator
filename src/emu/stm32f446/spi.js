import { bit } from './core.js';
import { RustPeripheral, KIND } from './rust.js';
import { IRQ } from './tables.js';

// SPI1..4 (RM0390 section 26): master full duplex / receive-only, 8/16-bit
// frames at PCLK/2^(BR+1), CPOL/CPHA, LSB first, hardware NSS output,
// TXE/RXNE/BSY/OVR/MODF flags, interrupts and DMA. Slave mode (software NSS) for
// another emulated board's master: each byte it clocks lands in DR (OVR when the
// program has not read the last one) and takes the byte the program wrote. I2S master transmit
// (SPI2/SPI3 I2SMOD) produces audio samples for a connected I2S amplifier.
// The registers, the flags, the frame timing and the CRC are on the Rust side
// (rust/stm-core/src/emu/stm32/spi.rs, feature 62 stage 5 ③). This class is the model's face and keeps what is of
// this side: the pins, the exchange with the device on the bus, the frame drawn on the signal lines, the audio samples.
const CR1 = 0x00;
const APB2 = new Set(['SPI1', 'SPI4']);

export class Spi extends RustPeripheral {
  constructor(soc, name) {
    super(soc, name, KIND.SPI);
    this.i2sBlock = [];
    this.call(0, APB2.has(name) ? 1 : 0, IRQ[name]);
    this.reset();
  }
  pclk() { return APB2.has(this.name) ? this.soc.clock.pclk2 : this.soc.clock.pclk1; }
  i2s() { return this.call(1) !== 0; }
  master() { return this.call(2) !== 0; }
  enabled() { return this.call(3) !== 0; }
  bits() { return this.call(4); }
  sckHz() { return this.call(5); }
  receiveOnly() { return this.call(6) !== 0; }
  get stats() { return { frames: this.call(10) }; }
  get busy() { return this.call(14) !== 0; }
  get rxBuf() { return this.call(15); }
  get txBuf() { const v = this.call(16); return v < 0 ? null : v; }
  i2sRate() { return this.call(11); }
  updateIrq() { this.call(12); }
  dmaLines() { this.call(13); }
  pins() { const p = r => this.soc.routedPins(`${this.name}_${r}`)[0] ?? null; return { sck: p('SCK'), mosi: p('MOSI'), miso: p('MISO'), nss: p('NSS') }; }
  afOutput(role) {
    const i = ['SCK', 'MOSI', 'NSS'].indexOf(role); if (i < 0) return null;
    const level = this.call(7, i);
    return level < 0 ? null : { level };
  }
  publish() { for (const r of ['SCK', 'MOSI', 'NSS']) this.soc.afChanged(`${this.name}_${r}`); }
  // Another board's master clocks a byte through this slave.
  slaveSelected() { return this.call(8) !== 0; }
  slaveExchange(byte) { return this.call(9, byte); }
  config() { const c = this.get(CR1); return { cpol: bit(c, 1), cpha: bit(c, 0), lsbFirst: !!bit(c, 7), hz: this.sckHz(), pins: this.pins() }; }
  _face(what, a, b) {
    if (what === 0) { this.soc.afChanged?.(this.name + '_NSS'); return 0; }
    if (what === 1) { this.publish(); return 0; }
    // A frame goes out at time b: the bytes are exchanged with the device on the bus and the frame is drawn.
    if (what === 2) {
      const bits = this.bits(), cfg = this.config(), us = bits * 1e6 / this.sckHz();
      // Byte-oriented device models: 16-bit frames are exchanged MSB byte first.
      const rx = bits === 16 ? ((this.exchange(a >> 8 & 0xff, cfg) << 8) | this.exchange(a & 0xff, cfg)) & 0xffff : this.exchange(a & 0xff, cfg);
      this.wave(b, a, rx, bits, us, cfg);
      return rx;
    }
    if (what === 3) return this.soc.i2sClock?.() ?? this.soc.clock.pclk1;
    if (what === 4) { this.i2sBlock.push(a); return 0; }
    // A block of samples is full (a: the sample rate).
    if (what === 5) { this.soc.i2sSamples?.(this.name, this.i2sBlock, a); this.i2sBlock = []; return 0; }
    this.i2sBlock = [];
    return 0;
  }
  exchange(byte, cfg) {
    let wire = byte;
    for (let i = 0; i < 8; i++) if (this.soc.signals.flip()) wire ^= 1 << i;
    let rx = this.soc.spiTransfer(this.name, cfg.pins, wire, cfg) ?? 0xff;
    for (let i = 0; i < 8; i++) if (this.soc.signals.flip()) rx ^= 1 << i;
    return rx & 0xff;
  }
  wave(t0, tx, rx, bits, us, cfg) {
    const { sck, mosi, miso, nss } = cfg.pins; if (!sck) return;
    const sig = this.soc.signals, S = sig.line(sck, cfg.cpol), half = us / bits / 2;
    S.protocol = 'spi';
    const M = mosi ? sig.line(mosi) : null, I = miso ? sig.line(miso + (mosi === miso ? ':miso' : '')) : null;
    if (M) M.protocol = 'spi'; if (I) I.protocol = 'spi';
    const start = Math.max(t0, S.end);
    for (let i = 0; i < bits; i++) {
      const k = cfg.lsbFirst ? i : bits - 1 - i, t = start + i * 2 * half;
      const setup = cfg.cpha ? t + half * 0.05 : t - half * 0.1;
      if (cfg.cpha) S.push(t, cfg.cpol ^ 1);
      M?.push(setup + (cfg.cpha ? 0 : 0), (tx >> k) & 1); I?.push(setup, (rx >> k) & 1);
      if (cfg.cpha) S.push(t + half, cfg.cpol); else { S.push(t + half, cfg.cpol ^ 1); S.push(t + 2 * half, cfg.cpol); }
    }
    S.end = start + us; if (M) M.end = S.end; if (I) I.end = S.end;
    const misoId = miso ? miso + (mosi === miso ? ':miso' : '') : null, cs = nss ?? this.soc.chipSelect?.(this.name) ?? null;
    sig.channel(this.name, this.name, 'spi', [{ id: sck, label: `SCK (${sck})`, role: 'sck' }, { id: mosi, label: `MOSI (${mosi})`, role: 'mosi' }, { id: misoId, label: `MISO (${miso})`, role: 'miso' }, { id: cs, label: `NSS (${cs?.replace('gpio:', '')})`, role: 'nss' }], { cpol: cfg.cpol, cpha: cfg.cpha, bits, lsbFirst: cfg.lsbFirst });
    sig.annotate(this.name, { t: start, protocol: 'spi', mosi: tx, miso: rx });
  }
}
