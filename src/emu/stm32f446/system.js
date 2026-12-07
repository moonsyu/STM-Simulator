import { Peripheral, bit } from './core.js';
import { RustPeripheral, KIND, nameIndex } from './rust.js';

// The system blocks. Their models are on the Rust side (rust/stm-core/src/emu/stm32/system.rs, feature 62 stage 5 ③)
// except the RTC calendar; the classes here are their faces.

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

const bcd = n => ((Math.floor(n / 10) << 4) | (n % 10));
const unbcd = n => (n >> 4) * 10 + (n & 15);
// RTC calendar (RM0390 22): time/date counters with init mode, shadow registers, wakeup timer and alarms A/B.
export class Rtc extends Peripheral {
  constructor(soc) { super(soc, 'RTC'); this.reset(); }
  reset() {
    super.reset();
    this.set(0x04, 0x00002101); this.set(0x0c, 0x00000007); this.set(0x10, 0x007f00ff); this.set(0x14, 0xffff);
    this.epoch = { seconds: Date.UTC(2000, 0, 1) / 1000, us: 0 };
    this.unlock = 0; this.wakeup?.cancel(); this.wakeup = null; this.alarmTimer?.cancel(); this.alarmTimer = null;
  }
  running() { return bit(this.soc.rcc.get(0x70), 15) && !bit(this.get(0x0c), 7); }
  seconds() { return this.epoch.seconds + (this.running() ? Math.floor((this.soc.nowUs() - this.epoch.us) / 1e6) : 0); }
  calendar() {
    const d = new Date(this.seconds() * 1000);
    const tr = (bcd(d.getUTCHours()) << 16) | (bcd(d.getUTCMinutes()) << 8) | bcd(d.getUTCSeconds());
    const wd = d.getUTCDay() || 7, dr = (bcd(d.getUTCFullYear() % 100) << 16) | (wd << 13) | (bcd(d.getUTCMonth() + 1) << 8) | bcd(d.getUTCDate());
    return { tr, dr };
  }
  readReg(off) {
    if (off === 0x00) return this.calendar().tr;
    if (off === 0x04) return this.calendar().dr;
    if (off === 0x28) { const prediv = this.get(0x10) & 0x7fff, frac = this.running() ? ((this.soc.nowUs() - this.epoch.us) % 1e6) / 1e6 : 0; return Math.floor(prediv - frac * (prediv + 1)) & 0xffff; }
    return this.get(off);
  }
  locked() { return this.unlock < 2; }
  // Every write may change the calendar, the alarm registers or their enables: re-arm the alarm check after it.
  writeReg(off, value, mask) { this.writeRtc(off, value, mask); this.scheduleAlarms(); }
  writeRtc(off, value, mask) {
    const v = this.merge(off, value, mask);
    if (off === 0x24) { const k = v & 0xff; this.unlock = k === 0xca ? 1 : k === 0x53 && this.unlock === 1 ? 2 : 0; return; }
    if (off >= 0x50 && off < 0xa0) { this.set(off, v); return; } // backup registers
    // RTC_ISR[13:8] (ALRAF, ALRBF, WUTF, TSF, TSOVF, TAMP1F) is not write protected (RM0390 22.6.4): the HAL interrupt
    // handlers clear these flags without unlocking.
    if (this.locked() && off === 0x0c) {
      this.clearBits(0x0c, ~v & 0x3f00);
      if (!(this.get(0x0c) & 0x0300)) this.soc.exti?.input(17, 0);
      if (!(this.get(0x0c) & 0x0400)) this.soc.exti?.input(22, 0);
      return;
    }
    if (this.locked()) return;
    if (off === 0x0c) {
      let isr = this.get(0x0c);
      isr = (isr & ~0x80) | (v & 0x80); // INIT
      if (bit(v, 7)) isr |= 0x40; else isr &= ~0x40; // INITF
      isr &= ~(~v & 0x3f20); // flags: write 0 to clear (RSF, ALRAF, ALRBF, WUTF, TSF...)
      if (!bit(v, 5)) this.soc.after(30, () => this.setBits(0x0c, 0x20)); // RSF after shadow sync
      this.set(0x0c, isr);
      if (!bit(v, 7) && this.pending) { this.epoch = { seconds: this.pending, us: this.soc.nowUs() }; this.pending = null; }
      if (!(isr & 0x0100)) this.soc.exti?.input(17, 0);
      if (!(isr & 0x0400)) this.soc.exti?.input(22, 0);
      return;
    }
    if (off === 0x00 || off === 0x04) {
      if (!bit(this.get(0x0c), 6)) return;
      const cal = this.calendar(), tr = off === 0 ? v : cal.tr, dr = off === 4 ? v : cal.dr;
      const year = 2000 + unbcd(dr >> 16 & 0xff), month = unbcd(dr >> 8 & 0x1f) - 1, day = unbcd(dr & 0x3f);
      let hours = unbcd(tr >> 16 & 0x3f);
      if (bit(this.get(0x08), 6)) hours = hours % 12 + (bit(tr, 22) ? 12 : 0); // 12-hour format
      this.pending = Date.UTC(year, month, day, hours, unbcd(tr >> 8 & 0x7f), unbcd(tr & 0x7f)) / 1000;
      this.epoch = { seconds: this.pending, us: this.soc.nowUs() };
      return;
    }
    if (off === 0x08) {
      const old = this.get(0x08); this.set(0x08, v);
      if (!bit(v, 10)) this.setBits(0x0c, 0x04); else this.clearBits(0x0c, 0x04); // WUTWF
      if (bit(v, 10) !== bit(old, 10)) this.scheduleWakeup();
      return;
    }
    this.set(off, v);
  }
  // Alarms are compared at each 1 Hz calendar update (RM0390 22.3.7): a field is ignored when its MSKx bit is set; the
  // date field is the day of the month, or with WDSEL the day of the week (computed from the date here).
  scheduleAlarms() {
    this.alarmTimer?.cancel(); this.alarmTimer = null;
    if (!(this.get(0x08) & 0x300) || !this.running()) return;
    const into = (this.soc.nowUs() - this.epoch.us) % 1e6;
    this.alarmTimer = this.soc.after(1e6 - into + 1, () => { this.alarmTimer = null; this.checkAlarms(); this.scheduleAlarms(); });
  }
  alarmMatches(alr) {
    const { tr, dr } = this.calendar(), weekday = (dr >> 13) & 7;
    if (!bit(alr, 7) && (alr & 0x7f) !== (tr & 0x7f)) return false;
    if (!bit(alr, 15) && ((alr >> 8) & 0x7f) !== ((tr >> 8) & 0x7f)) return false;
    if (!bit(alr, 23) && ((alr >> 16) & 0x7f) !== ((tr >> 16) & 0x7f)) return false;
    if (!bit(alr, 31) && (bit(alr, 30) ? ((alr >> 24) & 0xf) !== weekday : ((alr >> 24) & 0x3f) !== (dr & 0x3f))) return false;
    return true;
  }
  checkAlarms() {
    const cr = this.get(0x08);
    for (const n of [0, 1]) {
      if (!bit(cr, 8 + n) || !this.alarmMatches(this.get(0x1c + 4 * n))) continue;
      this.setBits(0x0c, 0x100 << n);
      if (bit(cr, 12 + n)) this.soc.exti?.input(17, 1, n ? 'RTC alarm B' : 'RTC alarm A');
    }
  }
  scheduleWakeup() {
    this.wakeup?.cancel(); this.wakeup = null;
    if (!bit(this.get(0x08), 10)) return;
    const sel = this.get(0x08) & 7, reload = (this.get(0x14) & 0xffff) + 1;
    const hz = sel < 4 ? 32768 / (16 >> sel) : 1;
    const period = reload / hz * 1e6;
    this.wakeup = this.soc.after(period, () => { this.setBits(0x0c, 0x400); if (bit(this.get(0x08), 14)) this.soc.exti?.input(22, 1); this.scheduleWakeup(); });
  }
}
