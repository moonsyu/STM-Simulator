import { RustPeripheral, KIND } from './rust.js';
import { IRQ } from './tables.js';

// I2C1..3 master mode (RM0390 section 24): START/SB, address phase with
// ADDR or AF, TxE/BTF transmit pipelining, RxNE/BTF receive with ACK/POS,
// deferred STOP/RESTART after the byte in progress, interrupts and DMA (LAST).
// Devices are reached through soc.i2cBus(name) (session adapter over the
// existing transaction-level device models).
// Slave mode, for another emulated board's master: own address OAR1 with ACK set,
// ADDR/TRA, RxNE (bytes the program has not read yet wait, like a stretched clock),
// TxE (the master's read waits for the program to write DR), STOPF and AF.
// The registers and the sequencing are on the Rust side (rust/stm-core/src/emu/stm32/i2c.rs, feature 62 stage 5 ③).
// This class is the model's face and keeps what is of this side: the pins, the device on the bus (an object of the
// session), the waveform on the signal lines and the log.
const STATES = ['idle', 'address', 'nack', 'tx-addr', 'rx-addr', 'tx', 'rx'];
const SLAVE_STATES = [null, 'tx-addr', 'rx-addr', 'tx', 'rx'];

export class I2c extends RustPeripheral {
  constructor(soc, name) { super(soc, name, KIND.I2C); this.device = null; this.log = []; this.reset(); }
  pclk() { return this.soc.clock.pclk1; }
  sclHz() { return this.call(0); }
  bitUs() { return 1e6 / this.sclHz(); }
  pins() { return { scl: this.soc.routedPins(this.name + '_SCL')[0] ?? null, sda: this.soc.routedPins(this.name + '_SDA')[0] ?? null }; }
  afOutput(role) { return role === 'SCL' || role === 'SDA' ? { level: 1, openDrain: true } : null; }
  enabled() { return this.call(1) !== 0; }
  get state() { return STATES[this.call(2)]; }
  get slaveState() { return SLAVE_STATES[this.call(3)]; }
  busy() { return this.call(4) !== 0; }
  update() { this.call(11); }
  // ------------------------------------------------------------ slave side (soc.i2cPeers on the master's board)
  slaveListens(addr) { return this.call(5, addr) !== 0; }
  slaveAddress(read) { this.call(6, read ? 1 : 0); return true; }
  slaveWrite(byte) { return this.call(7, byte) !== 0; }
  // null: the program has not written DR yet; the master keeps the clock low and asks again.
  slaveRead() { const byte = this.call(8); return byte < 0 ? null : byte; }
  slaveNack() { this.call(9); }
  slaveStop() { this.call(10); }
  corrupt(byte) { let b = byte; for (let i = 0; i < 8; i++) if (this.soc.signals.flip() || this.soc.signals.glitch()) b ^= 1 << i; return b; }
  // ------------------------------------------------------------ what the model asks
  _face(what, a, b) {
    switch (what) {
      case 0: this.device = null; this.log = []; return 0;
      // A start condition (a: repeated).
      case 1: if (a) this.device?.restart?.(); this.device = this.soc.i2cBus(this.name, this.pins()); this.wave('start', !!a); return 0;
      case 2: this.wave('stop'); this.device?.stop?.(); this.device = null; return 0;
      case 3: this.device?.stop?.(); this.device = null; return 0;
      // The address byte: whether a device acknowledged it.
      case 4: {
        const read = a & 1, addr = a >> 1, wire = this.corrupt(a);
        const ack = !!this.device && wire >> 1 === addr && this.device.address(wire >> 1, !!(wire & 1));
        this.wave('byte', a, ack);
        this.log.push({ us: this.soc.nowUs(), type: 'address', addr, read: !!read, ack });
        return ack ? 1 : 0;
      }
      // A data byte: whether the device acknowledged it.
      case 5: { const wire = this.corrupt(a), ack = this.device ? this.device.write(wire) !== false : false; this.wave('byte', a, ack); return ack ? 1 : 0; }
      // The device gives a byte: -1 while it stretches the clock.
      case 6: { const byte = this.device ? this.device.read() : 0xff; return byte == null ? -1 : byte; }
      case 7: return this.corrupt(a);
      // The byte read, with the acknowledge the master gave.
      case 8: this.wave('byte', a, !!b, true); if (!b) this.device?.nack?.(); return 0;
      default: this.soc.irqNumber(IRQ[this.name + (a ? '_ER' : '_EV')], this.name + (a ? 'er' : ''), !!b); return 0;
    }
  }
  // ------------------------------------------------------------ waveforms
  wave(kind, value, ack, fromDevice) {
    const { scl, sda } = this.pins(); if (!scl || !sda) return;
    const sig = this.soc.signals, S = sig.line(scl), D = sig.line(sda), T = this.bitUs(), t0 = Math.max(this.soc.nowUs(), S.end, D.end);
    S.protocol = D.protocol = 'i2c';
    sig.channel(this.name, this.name, 'i2c', [{ id: sda, label: `SDA (${sda})`, role: 'sda' }, { id: scl, label: `SCL (${scl})`, role: 'scl' }]);
    if (kind === 'start') {
      if (value) { D.push(t0, 1); S.push(t0 + T * 0.25, 1); }
      D.push(t0 + T * 0.5, 0); S.push(t0 + T * 0.75, 0); S.end = D.end = t0 + T;
    } else if (kind === 'stop') {
      D.push(t0, 0); S.push(t0 + T * 0.25, 1); D.push(t0 + T * 0.5, 1); S.end = D.end = t0 + T;
    } else {
      let t = t0;
      for (let i = 7; i >= -1; i--) {
        const level = i >= 0 ? (value >> i) & 1 : (ack ? 0 : 1);
        D.push(t + T * 0.1, level); S.push(t + T * 0.5, 1); S.push(t + T, 0); t += T;
      }
      D.push(t + T * 0.05, fromDevice ? 1 : D.levelAt(t)); S.end = D.end = t;
      sig.annotate(this.name, { t: t0, protocol: 'i2c', value, ack });
    }
    for (const r of sig.receivers) r.poke(D);
  }
}
