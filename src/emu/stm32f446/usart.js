import { bit } from './core.js';
import { RustPeripheral, KIND } from './rust.js';
import { UartReceiver } from './signals.js';
import { IRQ } from './tables.js';

// USART1/2/3/6 and UART4/5 (RM0390 section 25): asynchronous frames with
// baud from BRR and the APB clock, status flags, interrupts, DMA requests and
// synchronous master mode (CLKEN) clocking a CK pin.
// The registers, the flags and the transmit / receive state are on the Rust side
// (rust/stm-core/src/emu/stm32/usart.rs, feature 62 stage 5 ③). This class is the model's face and keeps what is of
// this side: the pins, the frames drawn on the signal lines (objects the session holds by name), the receiver's
// wiring, and the outside (the terminal, a device on the synchronous bus).
const CR2 = 0x10;
const APB2 = new Set(['USART1', 'USART6']);
const PARITY = ['none', 'even', 'odd'];
const errorsOf = f => (f.parityError ? 1 : 0) | (f.framingError ? 2 : 0) | (f.noise ? 4 : 0);

export class Usart extends RustPeripheral {
  constructor(soc, name) {
    super(soc, name, KIND.USART);
    this.synchronous = name.startsWith('USART');
    this.call(0, this.synchronous ? 1 : 0, APB2.has(name) ? 1 : 0, IRQ[name]);
    this.reset();
    this.receiver = new UartReceiver(soc.signals, soc, {
      sources: () => this.rxSources(),
      config: () => this.rxConfig(),
      onFrame: f => this.received(f),
      onIdle: () => { this.call(13); },
    });
  }
  pclk() { return APB2.has(this.name) ? this.soc.clock.pclk2 : this.soc.clock.pclk1; }
  baud() { return this.call(1); }
  frameBits() { return this.call(2); }
  stopBits() { return this.call(3); }
  parity() { return PARITY[this.call(4)]; }
  enabled() { return this.call(5) !== 0; }
  txEnabled() { return this.call(6) !== 0; }
  rxEnabled() { return this.call(7) !== 0; }
  syncMode() { return this.call(8) !== 0; }
  frameUs() { return this.call(9); }
  get stats() { return { tx: this.call(14, 0), rx: this.call(14, 1), errors: this.call(14, 2) }; }
  get rdr() { return this.call(17); }
  get txBusy() { return this.call(18) !== 0; }
  // ------------------------------------------------------------- pins
  txPins() { return this.soc.routedPins(this.name + '_TX'); }
  rxPins() { return this.soc.routedPins(this.name + '_RX'); }
  afOutput(role) {
    const i = ['TX', 'CK', 'RTS'].indexOf(role); if (i < 0) return null;
    const level = this.call(10, i);
    return level < 0 ? null : { level };
  }
  publishTx() { this.soc.afChanged?.(this.name + '_TX'); this.soc.afChanged?.(this.name + '_CK'); this.soc.afChanged?.(this.name + '_RTS'); }
  rxSources() {
    if (!this.rxEnabled() || this.syncMode()) return [];
    const pins = this.rxPins(); if (!pins.length) return [];
    return this.soc.lineSources(pins[0]);
  }
  rxConfig() {
    const baud = this.baud(); if (!baud || !this.rxEnabled()) return null;
    return { baud, dataBits: this.frameBits(), parity: this.parity(), stopBits: this.stopBits() };
  }
  // ------------------------------------------------------------- what the model is told and asks
  // A frame the receiver decoded.
  received(f) { this.call(11, f.value, errorsOf(f)); }
  storeRx(value, f) { this.call(12, value, errorsOf(f)); }
  updateIrq() { this.call(15); }
  dmaLines() { this.call(16); }
  _face(what, a, b) {
    if (what === 0) { this.publishTx(); return 0; }
    // A frame goes out from time b: the answer is when it ends.
    if (what === 1) { const baud = this.baud() || 9600; return this.syncMode() ? this.syncTransfer(a, b, baud) : this.asyncTransfer(a, b, baud); }
    // A break: the line is low for a frame and a bit (a: the bit time, b: the frame's bits).
    if (what === 2) {
      const t = this.soc.nowUs();
      for (const pin of this.txPins()) { const line = this.soc.signals.line(pin); line.protocol ??= 'uart'; this.soc.signals.drive(line, t, [[a * (b + 1), 0], [a, 1]], { noisy: false }); }
      return 0;
    }
    // A byte left (a = 1) or was read by the program (a = 0): the terminal is told.
    if (what === 3) { this.soc.uartEvent?.({ instance: this.name, direction: a ? 'TX' : 'RX', bytes: [b], micros: this.soc.nowUs() }); return 0; }
    this.receiver.start(this.soc.nowUs());
    return 0;
  }
  // ------------------------------------------------------------- the frame on the lines
  asyncTransfer(frame, t0, baud) {
    let end = t0 + (1 + this.frameBits() + this.stopBits()) * 1e6 / baud;
    for (const pin of this.txPins()) {
      this.soc.signals.channel(`${this.name}_TX`, `${this.name} TX`, 'uart', [{ id: pin, label: `TX (${pin})`, role: 'tx' }]);
      end = Math.max(end, this.soc.signals.uartFrame(this.soc.signals.line(pin), t0, frame, { baud, dataBits: this.frameBits(), stopBits: this.stopBits(), parity: this.parity() }));
    }
    return end;
  }
  // Synchronous master: CK pulses for each data bit (LBCL adds the last one);
  // the connected device answers through the env hook, data is LSB first.
  syncTransfer(frame, t0, baud) {
    const n = this.frameBits(), bitUs = 1e6 / baud, cpol = bit(this.get(CR2), 10), cpha = bit(this.get(CR2), 9), lbcl = bit(this.get(CR2), 8);
    const sig = this.soc.signals, [txPin] = this.txPins(), [ckPin] = this.soc.routedPins(this.name + '_CK'), [rxPin] = this.rxPins();
    let answer = this.soc.usartSync?.(this.name, { tx: txPin, rx: rxPin, ck: ckPin, cpol, cpha }, frame & 0xff) ?? 0xff;
    let rxValue = 0;
    for (let i = 0; i < 8; i++) { let b = (answer >> i) & 1; if (sig.flip()) b ^= 1; rxValue |= b << i; }
    if (txPin) sig.uartFrame(sig.line(txPin), t0, frame, { baud, dataBits: n, stopBits: this.stopBits() });
    if (ckPin) {
      const ck = sig.line(ckPin, cpol); ck.protocol ??= 'usart-sync';
      const cells = [[bitUs * (cpha ? 1 : 1.5), cpol]];
      for (let i = 0; i < n; i++) { const last = i === n - 1; if (last && !lbcl) { cells.push([bitUs, cpol]); break; } cells.push([bitUs / 2, cpol ^ 1], [bitUs / 2, cpol]); }
      sig.drive(ck, t0, cells, { noisy: false });
    }
    if (rxPin) { const rx = sig.line(rxPin + ':miso'); rx.protocol ??= 'usart-sync'; sig.uartFrame(rx, t0, rxValue, { baud, dataBits: 8, stopBits: 1 }); }
    if (this.rxEnabled()) this.soc.atUs(t0 + (1 + n) * bitUs, () => this.storeRx(rxValue, {}));
    sig.channel(this.name + '_SYNC', this.name + ' 동기', 'usart-sync', [{ id: ckPin, label: `CK (${ckPin})`, role: 'ck' }, { id: txPin, label: `TX (${txPin})`, role: 'tx' }, { id: rxPin ? rxPin + ':miso' : null, label: `RX (${rxPin})`, role: 'rx' }], { cpol, cpha, bits: 8, lsbFirst: true });
    return t0 + (1 + n + this.stopBits()) * bitUs;
  }
}
