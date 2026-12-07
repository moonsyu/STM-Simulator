import { Peripheral, bit, field } from '../stm32f446/core.js';
import { RustPeripheral, KIND, nameIndex } from '../stm32f446/rust.js';

// GPIO port of the STM32F103 (RM0008 9.2): 4-bit CNF/MODE fields in CRL/CRH, pull direction from ODR,
// IDR/ODR/BSRR/BRR/LCKR. Alternate-function outputs carry whichever peripheral the AFIO remap routes
// to the pin; inputs (including peripheral inputs such as USART RX) are always connected on the F1.
// Pin states use the same shape as the F446 model so the circuit bridge is shared.
export class GpioPortF1 extends Peripheral {
  constructor(soc, port) {
    super(soc, 'GPIO' + port);
    this.port = port; this.index = 'ABCDE'.indexOf(port);
    this.inputs = 0; this.lock = { state: 0, value: 0 };
    this.reset();
  }
  reset() {
    super.reset();
    this.set(0x00, 0x44444444); this.set(0x04, 0x44444444); // floating inputs
    this.lock = { state: 0, value: 0 };
    this.publishAll();
  }
  pin(n) { return `P${this.port}${n}`; }
  cfg(n) { return field(this.get(n < 8 ? 0x00 : 0x04), (n & 7) * 4, 4); }
  // F4-style view used by shared code: 0 input, 1 output, 2 alternate function, 3 analog.
  moder(n) { const c = this.cfg(n), mode = c & 3, cnf = c >> 2; return mode === 0 ? (cnf === 0 ? 3 : 0) : cnf >= 2 ? 2 : 1; }
  pupd(n) { const c = this.cfg(n); return (c & 3) === 0 && c >> 2 === 2 ? (this.outputBit(n) ? 1 : 2) : 0; }
  af() { return 0; }
  // The routed signal driving an alternate-function output: the first remap candidate whose peripheral drives it.
  signal(n) {
    if (this.moder(n) !== 2) return null;
    const candidates = this.soc.pinSignals(this.pin(n));
    return candidates.find(s => this.soc.afOutput(s)) ?? candidates[0] ?? null;
  }
  outputBit(n) { return (this.get(0x0c) >> n) & 1; }
  state(n) {
    const c = this.cfg(n), mode = c & 3, cnf = c >> 2, pull = this.pupd(n);
    if (mode === 0) {
      if (cnf === 0) return { mode: 'ANALOG', value: 0 };
      return { mode: pull === 1 ? 'INPUT_PULLUP' : pull === 2 ? 'INPUT_PULLDOWN' : 'INPUT', value: 0 };
    }
    const openDrain = !!(cnf & 1);
    if (cnf < 2) return { mode: 'OUTPUT', value: this.outputBit(n) ? 3.3 : 0, openDrain, pull: 0 };
    const out = this.soc.afOutput(this.signal(n), this.pin(n));
    if (!out) return { mode: 'INPUT', value: 0 };
    return { mode: 'OUTPUT', value: out.value ?? (out.level ? 3.3 : 0), openDrain: openDrain || !!out.openDrain, pull: 0, ...(out.pwm ? { pwm: out.pwm } : {}), ...(out.clock ? { clock: out.clock } : {}) };
  }
  publish(mask) { for (let n = 0; n < 16; n++) if (mask & (1 << n)) this.soc.pinState(this.pin(n), this.state(n)); }
  publishAll() { this.publish(0xffff); }
  inputBit(n) {
    if (this.moder(n) === 3) return 0;
    const level = this.soc.digitalIn(this.pin(n));
    if (level != null) return level;
    const s = this.state(n);
    if (s.mode === 'OUTPUT' && !(s.openDrain && s.value > 0)) return s.value > 1.65 ? 1 : 0;
    return this.pupd(n) === 1 ? 1 : 0;
  }
  idr() { let v = 0; for (let n = 0; n < 16; n++) v |= this.inputBit(n) << n; return v; }
  readReg(off) {
    if (off === 0x08) { this.soc.beforeInputRead?.(); return this.idr(); }
    if (off === 0x10 || off === 0x14) return 0;
    return this.get(off);
  }
  setOutputs(next) {
    const before = this.get(0x0c); this.set(0x0c, next & 0xffff);
    const changed = before ^ this.get(0x0c);
    if (changed) this.outputsChanged(changed);
  }
  writeReg(off, value, mask) {
    if (off === 0x10) { // BSRR: set wins over reset
      const set = value & 0xffff & (mask & 0xffff), clear = (value >>> 16) & (mask >>> 16);
      this.setOutputs((this.get(0x0c) & ~clear) | set);
      return;
    }
    if (off === 0x14) { this.setOutputs(this.get(0x0c) & ~(value & mask & 0xffff)); return; }
    if (off === 0x08) return;
    if (off === 0x18) { this.lockWrite(this.merge(off, value, mask)); return; }
    let v = this.merge(off, value, mask);
    const old = this.get(off);
    if (off <= 0x04 && (this.lock.value >> 16) & 1) {
      const locked = this.get(0x18) & 0xffff;
      let wide = 0;
      for (let i = 0; i < 8; i++) if ((locked >> ((off === 0 ? 0 : 8) + i)) & 1) wide |= 0xf << (i * 4);
      v = ((old & wide) | (v & ~wide)) >>> 0;
    }
    if (off === 0x0c) { this.setOutputs(v); return; }
    this.set(off, v);
    const diff = (old ^ v) >>> 0;
    if (!diff || off > 0x04) return;
    let pins = 0;
    for (let i = 0; i < 8; i++) if ((diff >>> (i * 4)) & 15) pins |= 1 << ((off === 0 ? 0 : 8) + i);
    this.publish(pins); this.soc.routingChanged(this, pins);
  }
  // ODR drives general-purpose outputs and selects pull-up/pull-down of pulled inputs.
  outputsChanged(mask) {
    let pins = 0;
    for (let n = 0; n < 16; n++) if (mask & (1 << n)) { const c = this.cfg(n); if (((c & 3) && c >> 2 < 2) || ((c & 3) === 0 && c >> 2 === 2)) pins |= 1 << n; }
    if (pins) this.publish(pins);
  }
  lockWrite(v) {
    // LCKR key sequence: LCKK=1, LCKK=0, LCKK=1 with the same LCK[15:0], then read.
    const lckk = (v >> 16) & 1, keys = v & 0xffff, s = this.lock;
    if ((s.value >> 16) & 1) return;
    if (s.state === 0 && lckk) { s.state = 1; s.keys = keys; }
    else if (s.state === 1 && !lckk && keys === s.keys) s.state = 2;
    else if (s.state === 2 && lckk && keys === s.keys) { s.state = 0; s.value = 0x10000 | keys; this.set(0x18, s.value); return; }
    else s.state = 0;
    this.set(0x18, keys);
  }
  refreshInputs() {
    const now = this.idr(), changed = now ^ this.inputs;
    this.inputs = now;
    if (!changed) return;
    for (let n = 0; n < 16; n++) if (changed & (1 << n)) {
      const level = (now >> n) & 1;
      this.soc.exti.gpioInput(this.index, n, level);
      this.soc.inputEdge(this.pin(n), level);
    }
  }
}

// The system blocks below are on the Rust side (rust/stm-core/src/emu/stm32/f1sys.rs, feature 62 stage 5 ③); these
// classes are their faces.

// AFIO (RM0008 9.4): MAPR selects pin remaps, EXTICR1..4 the port of each EXTI line.
// Stands in for the F4 SYSCFG so the shared EXTI model finds the routing (`extiPort`).
export class Afio extends RustPeripheral {
  constructor(soc) { super(soc, 'AFIO', KIND.AFIO); this.reset(); }
  get mapr() { return this.get(4); }
  extiPort(n) { return this.call(0, n); }
}

// FLASH interface (RM0008 3.3.3): ACR latency / prefetch; programming of the array is not modeled.
export class FlashF1 extends RustPeripheral {
  constructor(soc) { super(soc, 'FLASH', KIND.FLASH_F1); this.reset(); }
  get latency() { return this.call(0); }
}

// DBGMCU of the medium-density F1: IDCODE (DEV_ID 0x410) and peripheral freeze bits in CR.
export class DbgmcuF1 extends RustPeripheral {
  constructor(soc) { super(soc, 'DBGMCU', KIND.DBGMCU_F1, 0x10); this.reset(); }
  frozen(name) { return this.call(0, nameIndex(name)); }
}

// PWR: backup domain access (DBP) and the PVD; the F1 has no voltage scaling.
export class PwrF1 extends RustPeripheral {
  constructor(soc) { super(soc, 'PWR', KIND.PWR_F1); this.reset(); }
  get backupAccess() { return this.call(0) !== 0; }
}
