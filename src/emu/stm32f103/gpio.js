import { RustPeripheral, KIND, nameIndex } from '../stm32f446/rust.js';

// GPIO port of the STM32F103 (RM0008 9.2): 4-bit CNF/MODE fields in CRL/CRH, pull direction from ODR,
// IDR/ODR/BSRR/BRR/LCKR. Alternate-function outputs carry whichever peripheral the AFIO remap routes
// to the pin; inputs (including peripheral inputs such as USART RX) are always connected on the F1.
// Pin states use the same shape as the F446 model so the circuit bridge is shared.
// The registers, the set / reset writes and the lock are on the Rust side (rust/stm-core/src/emu/stm32/gpio.rs,
// feature 62 stage 5 ③); this class is the port's face, as the F446's is.
export class GpioPortF1 extends RustPeripheral {
  constructor(soc, port) {
    super(soc, 'GPIO' + port, KIND.GPIO_F1);
    this.port = port; this.index = 'ABCDE'.indexOf(port);
    this.call(0, this.index);
    this.reset();
  }
  // What the model keeps for the class: the levels at the last look, and the lock sequence.
  get inputs() { return this.call(4); }
  get lock() { return { state: this.call(5), value: this.call(6) }; }
  pin(n) { return `P${this.port}${n}`; }
  // A pin in one number (the model's `describe`): mode, pull, open drain, output bit, alternate function / CNF+MODE.
  _pin(n) { return this.call(1, n); }
  moder(n) { return this._pin(n) & 3; }
  pupd(n) { return (this._pin(n) >> 2) & 3; }
  outputBit(n) { return (this._pin(n) >> 5) & 1; }
  locked(n) { return this.call(2, n); }
  publish(mask) {
    for (let n = 0; n < 16; n++) if (mask & (1 << n)) this.soc.pinState(this.pin(n), this.state(n));
  }
  publishAll() { this.publish(0xffff); }
  idr() { let v = 0; for (let n = 0; n < 16; n++) v |= this.inputBit(n) << n; return v; }
  // Called after the circuit is re-solved: detect input edges for EXTI and timers.
  refreshInputs() {
    const now = this.idr(), changed = this.call(3, now);
    if (!changed) return;
    for (let n = 0; n < 16; n++) if (changed & (1 << n)) {
      const level = (now >> n) & 1;
      this.soc.exti.gpioInput(this.index, n, level);
      this.soc.inputEdge(this.pin(n), level);
    }
  }
  _face(what, a, b) {
    // The model tells each pin a write changed (with its description), and reads the inputs through the class.
    if (what === 0) { this.soc.pinState(this.pin(a), this.state(a, b)); return 0; }
    if (what === 1) { this.soc.routingChanged(this, a); return 0; }
    this.soc.beforeInputRead?.();
    return this.idr();
  }
  cfg(n) { return (this._pin(n) >> 6) & 15; }
  af() { return 0; }
  // The routed signal driving an alternate-function output: the first remap candidate whose peripheral drives it.
  signal(n) {
    if (this.moder(n) !== 2) return null;
    const candidates = this.soc.pinSignals(this.pin(n));
    return candidates.find(s => this.soc.afOutput(s)) ?? candidates[0] ?? null;
  }
  state(n, d = this._pin(n)) {
    const c = (d >> 6) & 15, mode = c & 3, cnf = c >> 2, pull = (d >> 2) & 3;
    if (mode === 0) {
      if (cnf === 0) return { mode: 'ANALOG', value: 0 };
      return { mode: pull === 1 ? 'INPUT_PULLUP' : pull === 2 ? 'INPUT_PULLDOWN' : 'INPUT', value: 0 };
    }
    const openDrain = !!(cnf & 1);
    if (cnf < 2) return { mode: 'OUTPUT', value: (d >> 5) & 1 ? 3.3 : 0, openDrain, pull: 0 };
    const out = this.soc.afOutput(this.signal(n), this.pin(n));
    if (!out) return { mode: 'INPUT', value: 0 };
    return { mode: 'OUTPUT', value: out.value ?? (out.level ? 3.3 : 0), openDrain: openDrain || !!out.openDrain, pull: 0, ...(out.pwm ? { pwm: out.pwm } : {}), ...(out.clock ? { clock: out.clock } : {}) };
  }
  inputBit(n) {
    const d = this._pin(n);
    if ((d & 3) === 3) return 0;
    const level = this.soc.digitalIn(this.pin(n));
    if (level != null) return level;
    const s = this.state(n);
    if (s.mode === 'OUTPUT' && !(s.openDrain && s.value > 0)) return s.value > 1.65 ? 1 : 0;
    return ((d >> 2) & 3) === 1 ? 1 : 0;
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
