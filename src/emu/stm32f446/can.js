import { RustPeripheral, KIND } from './rust.js';
import { wasm } from '../core.js';
import { IRQ } from './tables.js';

// bxCAN1/2 (RM0390 section 30): init/normal/sleep handshake, 3 TX mailboxes,
// 2 RX FIFOs, identifier filters (32/16-bit, mask/list), loopback and silent
// test modes. In normal mode a frame is acknowledged only by another active
// CAN controller on the same bus (CAN1⇄CAN2 through the env hook); otherwise
// an ACK error is reported, as with the interpreter's catalog model.
// The model is on the Rust side (rust/stm-core/src/emu/stm32/can.rs, feature 62 stage 5 ③); this class is its face.
// A frame is an object here ({tir, ide, rtr, stid, exid, dlc, tdlr, tdhr}): the bus and the other controller hold it
// so, and it crosses to the model as its eight numbers.
const FIELDS = ['tir', 'ide', 'rtr', 'stid', 'exid', 'dlc', 'tdlr', 'tdhr'];

export class Can extends RustPeripheral {
  constructor(soc, name) {
    super(soc, name, KIND.CAN);
    this.irqs = name === 'CAN1' ? [IRQ.CAN1_TX, IRQ.CAN1_RX0, IRQ.CAN1_RX1, IRQ.CAN1_SCE] : [IRQ.CAN2_TX, IRQ.CAN2_RX0, IRQ.CAN2_RX1, IRQ.CAN2_SCE];
    this.sent = [];
    this.call(0, name === 'CAN1' ? 1 : 0);
    this.reset();
  }
  filterBank() { return this.name === 'CAN1' ? this : this.soc.can1; }
  bitrate() { return this.call(1); }
  initMode() { return this.call(2) !== 0; }
  get stats() { return { tx: this.call(5, 0), rx: this.call(5, 1), ackErrors: this.call(5, 2) }; }
  // The frames waiting in the two receive FIFOs, as the registers show them.
  get fifos() { return [0, 1].map(n => Array.from({ length: this.call(6, n, -1) }, (_, i) => ({ rir: this.call(6, n, i * 4), rdtr: this.call(6, n, i * 4 + 1), rdlr: this.call(6, n, i * 4 + 2), rdhr: this.call(6, n, i * 4 + 3) }))); }
  update() { this.call(7); }
  // A frame from the bus: whether this controller took it.
  receive(frame) {
    const list = FIELDS.map(k => frame[k]);
    new Float64Array(wasm.memory.buffer, wasm.stm_sig_input(8), 8).set(list);
    return this.call(3) !== 0;
  }
  // The frame the model is telling of.
  _frame() { return Object.fromEntries(FIELDS.map((k, i) => [k, this.call(4, i)])); }
  _face(what, a, b) {
    if (what === 0) return this.filterBank().get(a) ?? 0;
    // The frame goes on the bus: whether another controller acknowledged it.
    if (what === 1) return (this.soc.canBus?.(this, this._frame()) ?? false) ? 1 : 0;
    if (what === 2) { this.sent.push(this._frame()); return 0; }
    if (what === 3) { this.soc.irqNumber(this.irqs[a], this.name + a, !!b); return 0; }
    this.sent = [];
    return 0;
  }
}
