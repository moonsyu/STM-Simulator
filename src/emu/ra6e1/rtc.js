// RA6E1 RTC in calendar count mode, as FSP r_rtc and the BSP drive it (offsets from R7FA6E10F.h R_RTC_Type):
//   0x00 R64CNT, 0x02 RSECCNT, 0x04 RMINCNT, 0x06 RHRCNT, 0x08 RWKCNT, 0x0A RDAYCNT, 0x0C RMONCNT (BCD), 0x0E RYRCNT (16-bit BCD)
//   0x10-0x1E the alarm registers (RSECAR … RYRAR, RYRAREN; ENB b7), 0x22 RCR1 (AIE b0, CIE b1, PIE b2, PES b7:4),
//   0x24 RCR2 (START b0, RESET b1, ADJ30 b2, HR24 b6, CNTMD b7), 0x28 RCR4 (RCKSEL), 0x2A/0x2C RFRH/RFRL, 0x2E RADJ,
//   0x40.. RTCCRn (time capture control: kept, capture not modelled).
// The calendar is a count of seconds since START was last set (the 1 Hz prescaler starts again there), so the
// seconds carry, the periodic interrupt (PES 6 = 1/256 s … 15 = 2 s, from the same prescaler) and the alarm come at
// the same instants as on the chip. The events (bsp_elc.h): RTC_ALARM 0x54, RTC_PERIOD 0x55, RTC_CARRY 0x56, raised
// only while an IELSR slot listens.
// Power-on: the counters hold the PC's local time and count, as if a battery had kept the RTC running (the RTC stack's
// start time "HOST_TIME", the default; soc.options.rtcStart / hostTime) — or, with the start time "SIMULATION",
// 2000-01-01 00:00:00 (a Saturday). The RTC is
// in its own power domain: an MCU reset (watchdog, SYSRESETREQ) keeps the calendar and the registers.
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

export const RTC_EVENT = Object.freeze({ ALARM: 0x54, PERIOD: 0x55, CARRY: 0x56 });
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/rtc.rs, feature 62 stage 5 ③); this class is its face.
// The power-on time is read here (the PC's clock and time zone) and given to the model as calendar seconds.
/** Calendar seconds (Date.UTC based, no time zone) of a date and time. */
export const rtcSeconds = (y, mon, d, h, m, s) => Date.UTC(y, mon - 1, d, h, m, s) / 1000;
/** The power-on calendar of a start mode: 2000-01-01 00:00:00 for "SIMULATION", else (the default) the local time of `hostMs` (Date.now()). */
export function rtcPowerOn(start, hostMs = Date.now()) {
  if (start === 'SIMULATION') return rtcSeconds(2000, 1, 1, 0, 0, 0);
  const d = new Date(hostMs);
  return rtcSeconds(d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds());
}

export class Rtc extends RaModel {
  constructor(soc) { super(soc, 'RTC', KIND.RA_RTC, 0x100); this.call(0, rtcPowerOn(soc.options?.rtcStart, soc.options?.hostTime)); }
  // The bytes of the block as they were written: the model's (the low power model reads RCR1 and RCR4 from them).
  get b() { return viewOf(this, 'b', Uint8Array, wasm.stm_periph_regs(this._ptr), 0x100); }
  now() { return this.soc.nowUs(); }
  _calendar(method) { const v = i => this.call(method, i); return { y: v(0), mon: v(1), day: v(2), h: v(3), m: v(4), s: v(5), wd: v(6) }; }
  // The calendar now: the written fields, plus the whole seconds counted since START.
  fields() { return this._calendar(1); }
  // The counters as written ({y, mon, day, h, m, s, wd}), valid at `anchor` (µs).
  get f() { return this._calendar(2); }
  counter(off) { return this.call(3, off); }
  alarmMatch() { return this.call(4) !== 0; }
  plan() { this.call(5); }
  start() { this.call(6); }
  stop() { this.call(7); }
  setField(off, v) { this.call(13, off, v); }
  clockChanged() { this.plan(); }
  get running() { return this.call(8) !== 0; }
  get anchor() { return this.call(9); }
  // Whether the alarm matched when it was last looked at (the interpreter's adapter sets it after it wrote the alarm).
  get matched() { return this.call(10) !== 0; }
  set matched(v) { this.call(14, v ? 1 : 0); }
  // The 1 Hz work and the periodic interrupt that are planned (null when none).
  get tick() { return this.call(11) !== 0 ? {} : null; }
  get periodic() { return this.call(12) !== 0 ? {} : null; }
  // What the model asks of the chip: whether something takes an event, an event to raise.
  _face(what, a) {
    if (what === 0) return this.soc.listens(a) ? 1 : 0;
    this.soc.raiseEvent(a);
    return 0;
  }
}
