import { RustPeripheral, KIND, nameIndex } from './rust.js';

// The system blocks. Their models are on the Rust side (rust/stm-core/src/emu/stm32/system.rs, feature 62 stage 5 ③)
// the classes here are their faces.

// FLASH interface registers (RM0390 3.8). Program/erase of the main array is not modeled.
export class FlashInterface extends RustPeripheral {
  constructor(soc) { super(soc, 'FLASH', KIND.FLASH); this.reset(); }
  get latency() { return this.call(0); }
}

// PWR (RM0390 5.4): VOS, backup access, over-drive ready handshake.
export class Pwr extends RustPeripheral {
  constructor(soc) { super(soc, 'PWR', KIND.PWR); this.reset(); }
  get backupAccess() { return this.call(0) !== 0; }
}

// SYSCFG: memory remap, EXTI port selection, compensation cell.
export class Syscfg extends RustPeripheral {
  constructor(soc) { super(soc, 'SYSCFG', KIND.SYSCFG); this.reset(); }
  // Port index (0=A) routed to EXTI line n.
  extiPort(n) { return this.call(0, n); }
}

// EXTI controller (RM0390 10.3): edge detection on GPIO lines selected by SYSCFG.
export class Exti extends RustPeripheral {
  constructor(soc) { super(soc, 'EXTI', KIND.EXTI); this.log = []; this._source = ''; this.reset(); }
  // A selected input changed level at the current time.
  input(line, level, source = '') { this._source = source; this.call(0, line, +level); }
  // GPIO pin (port index, number) changed. Only the port selected in EXTICR drives the line.
  gpioInput(portIndex, n, level) { this.call(1, portIndex, n, +level); }
  routingChanged() { this.call(2); }
  updateIrq() { this.call(3); }
  get levels() { return Array.from({ length: 23 }, (_, n) => this.call(4, n)); }
}

// DBGMCU (0xE0042000) device identification.
export class Dbgmcu extends RustPeripheral {
  constructor(soc) { super(soc, 'DBGMCU', KIND.DBGMCU, 0x10); this.reset(); }
  frozen(name) { return this.call(0, nameIndex(name)); }
}

// System memory window at 0x1FFF7800: OTP (erased), unique ID, flash size, package.
export class SystemMemory {
  constructor(soc) { this.soc = soc; this.name = 'SYSTEM'; const uid = soc.options.uid ?? [0x0032003b, 0x3436510b, 0x36353233]; this.data = new Uint8Array(0x400).fill(0xff); const dv = new DataView(this.data.buffer); dv.setUint32(0x210, uid[0], true); dv.setUint32(0x214, uid[1], true); dv.setUint32(0x218, uid[2], true); dv.setUint16(0x222, 512, true); dv.setUint16(0x3f0, 0x0300, true); this.dv = dv; }
  read(offset, size) { return size === 1 ? this.data[offset] : size === 2 ? this.dv.getUint16(offset, true) : this.dv.getUint32(offset, true); }
  write() {}
}

// CRC calculation unit: CRC-32/MPEG-2 polynomial 0x04C11DB7 over 32-bit words.
export class Crc extends RustPeripheral {
  constructor(soc) { super(soc, 'CRC', KIND.CRC); this.reset(); }
}

// Independent watchdog: LSI (F446 32 kHz, F103 40 kHz) / prescaler, reload counter, reset on expiry.
export class Iwdg extends RustPeripheral {
  constructor(soc) { super(soc, 'IWDG', KIND.IWDG); this.reset(); }
  periodUs() { return this.call(0); }
  reload() { this.call(1); }
  get unlocked() { return this.call(2) !== 0; }
  get running() { return this.call(3) !== 0; }
}

// Window watchdog: 7-bit down counter at PCLK1/4096/2^WDGTB.
export class Wwdg extends RustPeripheral {
  constructor(soc) { super(soc, 'WWDG', KIND.WWDG); this.reset(); }
  tickUs() { return this.call(0); }
  counter() { return this.call(1); }
  schedule() { this.call(2); }
  get anchor() { return { value: this.call(3), us: this.call(4) }; }
}

// RTC calendar (RM0390 22): time/date counters with init mode, shadow registers, wakeup timer and alarms A/B.
export class Rtc extends RustPeripheral {
  constructor(soc) { super(soc, 'RTC', KIND.RTC); this.reset(); }
  running() { return this.call(1) !== 0; }
  seconds() { return this.call(0); }
}
