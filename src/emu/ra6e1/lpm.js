// RA6E1 low power modes, as FSP r_lpm drives them (r_lpm.c; register offsets from R7FA6E10F.h R_SYSTEM_Type / R_ICU_Type):
//   R_SYSTEM  0x00C SBYCR (SSBY b15: WFI enters Software Standby, 0: Sleep)   0x092 SNZCR (SNZE b7: snooze, not modelled)
//             0x400 DPSBYCR (DEEPCUT b1:0, IOKEEP b6, DPSBY b7: with SSBY, WFI enters Deep Software Standby)
//             0x402-0x405 DPSIER0-3 (cancel source enables)   0x406-0x409 DPSIFR0-3 (cancel flags, cleared by writing 0)
//             0x40A-0x40C DPSIEGR0-2 (edge of the pin sources: 1 rising)   0x410 RSTSR0 (DPSRSTF b7, in soc.resetStatus)
//   R_ICU     0x1A0 WUPEN, 0x1A4 WUPEN1 (Software Standby wake source enables)
// The core's WFI is the entry: when it sleeps and is about to wait for the next event, the mode the registers select starts.
//   Sleep                  the CPU stops, the peripherals run; any enabled interrupt ends it (the core's own WFI rule).
//                          A watchdog with its stop control set (WDTCSTPR.SLCSTP, OFS0 IWDTSTPCTL) stops counting.
//   Software Standby       the PCLK domain stops: the GPT timers, an AGT counting PCLKB and the WDT keep their counts and
//                          go on at wake-up; the RTC, an AGT on LOCO or the sub-clock and the IWDT (without stop control)
//                          run. Only an interrupt request whose WUPEN bit is set reaches the ICU. Requests of other
//                          modules that come up meanwhile (a transfer the model had already timed) are handed over at
//                          wake-up; edges of IRQ pins that are not wake sources are not seen.
//   Deep Software Standby  everything stops but the RTC and (DEEPCUT 0, LOCO or sub-clock) the AGT. A cancel source enabled
//                          in DPSIER — an IRQn-DS pin edge (ra-config.js RA_IRQ_DS), the RTC alarm or periodic request,
//                          the AGT1 / AGT3 underflow — sets its DPSIFR flag and ends the mode with an internal reset:
//                          RSTSR0.DPSRSTF, the program starts from the reset vector. With DPSBYCR.IOKEEP the pins keep
//                          the state they had until software clears the bit (R_LPM_IoKeepClear); writes to the port
//                          registers meanwhile take effect then.
// DPSBYCR, DPSIER, DPSIFR and DPSIEGR are kept across the resets the model makes itself (the deep standby cancel, the
// watchdogs, SYSRESETREQ) and start over at power-on and at a pin reset.
// FSP's comment on lpm_power_supply_t (r_lpm_api.h): with DEEPCUT 1 or 3 the low-speed on-chip oscillator and the AGT
// are not powered in Deep Software Standby, so an RTC counting LOCO and the AGT stop there.
// Simulated time passes in every mode; the entries and wake-ups go to the run log (env.lowPower, ra-lpm.js LpmLog).
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/lpm.rs, feature 62 stage 5 ③); this class is its face. It
// keeps the models the mode stops (the model names them by number), the run log with its texts, and the names of pins.
import { RA_IRQ_DS, RA_IRQ_PINS, RA_LPM_WAKE_BITS, RA_LPM_CANCEL_BITS, RA_GPT_CHANNELS, RA_AGT_CHANNELS } from '../../ra-config.js';
import { LpmLog, lpmWakeLabel, lpmCancelLabel, lpmIrqLabel, lpmReason, lpmDeepDetail } from '../../ra-lpm.js';
import { AGT_EVENT } from './agt.js';
import { RTC_EVENT } from './rtc.js';
import { GPT_EVENT_BASE } from './gpt.js';
import { RaModel, KIND } from './rust.js';

const WUPEN = 0x1a0, WUPEN1 = 0x1a4;
const AGTMR1 = 0x09, RCR1 = 0x22, RCR4 = 0x28;
const MODES = [null, 'SLEEP', 'STANDBY', 'DEEP'], HOWS = ['watchdog', 'systick', 'timer', 'rtc'];
// Why a configured source cannot end the mode now (ra-lpm.js LPM_WHY), by the model's number.
const WHYS = [null, 'OFF', 'STOPPED', 'IDLE', 'UNMODELLED', 'NO_PIN'];
const nameOfBit = (bits, bit) => Object.keys(bits).find(k => bits[k] === bit);
// An ICU event as the vector name vector_data.h gives it (ICU_IRQ1, AGT1_INT, RTC_ALARM …), for the names in the log.
function vectorOf(event) {
  if (event >= 1 && event <= 16) return 'ICU_IRQ' + (event - 1);
  for (const ch of RA_AGT_CHANNELS) if (AGT_EVENT(ch) === event) return `AGT${ch}_INT`;
  for (const ch of RA_GPT_CHANNELS) if (GPT_EVENT_BASE[ch] + 6 === event) return `GPT${ch}_COUNTER_OVERFLOW`;
  for (const [k, v] of Object.entries(RTC_EVENT)) if (v === event) return 'RTC_' + k;
  return null;
}

export class LowPower extends RaModel {
  constructor(soc) {
    super(soc, 'LPM', KIND.RA_LPM, 0);
    this.log = new LpmLog(message => soc.env.lowPower?.(message));
    this.powerOn();
  }
  /** Power-on or a pin reset: the Deep Software Standby registers start over (DPSBYCR: DEEPCUT 01b). */
  powerOn() { this.call(15); }
  // The mode ends: an RTC stopped for it (LOCO without its supply) counts again — it is not reset, whatever ends the mode.
  clear() { this.call(30); }
  // reset(): an MCU reset — the mode ends (the reset cancels it), the Deep Software Standby registers and the I/O hold stay.
  /** null, 'SLEEP', 'STANDBY' or 'DEEP'. */
  get mode() { return MODES[this.call(0)]; }
  get since() { return this.call(1); }
  get dpsbycr() { return this.call(2); }
  set dpsbycr(v) { this.call(31, 0, v); }
  get dpsier() { return this.call(3); }
  set dpsier(v) { this.call(31, 1, v); }
  get dpsifr() { return this.call(4); }
  set dpsifr(v) { this.call(31, 2, v); }
  get dpsiegr() { return this.call(5); }
  set dpsiegr(v) { this.call(31, 3, v); }
  /** The pins keep the state they had (IOKEEP after a cancel) until software clears the bit. */
  get hold() { return this.call(6) !== 0; }
  /** What the mode stopped: [model, 'watchdog' | 'systick' | 'timer' | 'rtc'], in the order it was stopped. */
  get frozen() { const out = []; for (let i = 0, n = this.call(7); i < n; i++) { const v = this.call(8, i); out.push([this._dev(v >> 3), HOWS[v & 7]]); } return out; }
  /** The events and NMI requests held back until the clocks run again. */
  get deferred() { return Array.from({ length: this.call(9) }, (_, i) => this.call(10, i)); }
  get deferredNmi() { return Array.from({ length: this.call(11) }, (_, i) => this.call(12, i)); }
  get viaLpm() { return this.call(13) !== 0; }
  get quiet() { return this.call(14) !== 0; }
  get deepcut() { return this.dpsbycr & 3; }
  get iokeep() { return (this.dpsbycr >> 6) & 1; }
  has(dev) { return this.frozen.some(([d]) => d === dev); }
  // ------------------------------------------------------------ registers (R_SYSTEM, called by the System block)
  read(off, size) { const v = this.call(16, off, size); return Number.isNaN(v) ? undefined : v >>> 0; }
  write(off, size, value) { this.call(17, off, size, value >>> 0); }
  wupen() { const icu = this.soc.icu; return [icu.get(WUPEN, 4), icu.get(WUPEN1, 4)]; }
  // ------------------------------------------------------------ events
  /** Whether a model should time `event` although no IELSR slot links it: an enabled Deep Software Standby cancel source. */
  listens(event) { return this.call(18, event) !== 0; }
  /** A peripheral's event request: false when the mode keeps it from the ICU. */
  event(event) { return this.call(19, event) !== 0; }
  /** A watchdog's NMI request (0 IWDT, 1 WDT): in Software Standby only the IWDT with its WUPEN bit ends the mode. */
  nmi(bit) { return this.call(25, bit) !== 0; }
  /** An input pin changed level: an IRQn-DS pin with its DPSIER bit and the edge DPSIEGR selects requests the cancel. */
  pinEdge(pin, level) { if (RA_IRQ_DS.includes(pin)) this.call(26, RA_IRQ_PINS[pin], level); }
  /** The core sleeps in WFI and waits for the next event: the mode SBYCR / DPSBYCR select begins. */
  enter() { this.call(27); }
  /** The core left WFI for exception `exc`: Sleep or Software Standby ends. (In Deep Software Standby the requests of the
   *  ICU do not reach the core and SysTick is stopped; should an exception of the core itself come all the same, the
   *  program goes on without a reset, and the log says so instead of the cancel's reset.) */
  wake(exc) { this.call(28, exc); }
  // ------------------------------------------------------------ what the model asks
  // A model by the model's number: the watchdogs, SysTick (the core's SCS), the RTC, the GPT and AGT timers by channel.
  _dev(code) { const soc = this.soc; return code === 0 ? soc.wdt : code === 1 ? soc.iwdt : code === 2 ? soc.machine.scs : code === 3 ? soc.rtc : code >= 20 ? soc.agts?.[code - 20] : soc.gpts?.[code - 10]; }
  _op(op, code) {
    const dev = this._dev(code), systick = code === 2;
    switch (op) {
      case 0: return systick ? (dev ? dev.stCtrl & 1 : 0) : dev?.running ? 1 : 0;
      case 1: if (systick) dev.stCtrl &= ~1; else dev.stop(); return 0;
      case 2: if (systick) dev.stCtrl |= 1; else dev.start(); return 0;
      case 3: return dev.freeze() ? 1 : 0;
      case 4: dev.thaw(); return 0;
      case 5: return dev.cstpr;
      // Whether an AGT counts LOCO or the sub-clock (AGTMR1.TCK 4 / 6): those go on in Software Standby.
      case 6: { const tck = (dev.b[AGTMR1] >> 4) & 7; return tck === 4 || tck === 6 ? 1 : 0; }
      case 7: return dev.b[RCR4];
      case 8: return dev.b[RCR1];
      case 9: dev?.plan(); return 0;
      default: return dev ? 1 : 0;
    }
  }
  // The entry in the log: the configured sources by their names, and why none of them can end the mode.
  _logEnter(mode) {
    const labels = [], reasons = [], bits = mode === 'STANDBY' ? RA_LPM_WAKE_BITS : RA_LPM_CANCEL_BITS, label = mode === 'STANDBY' ? lpmWakeLabel : lpmCancelLabel;
    for (let i = 0, n = this.call(20); i < n; i++) { const v = this.call(21, i), text = label(nameOfBit(bits, v >> 3)), why = WHYS[v & 7]; labels.push(text); if (why) reasons.push(lpmReason(text, why)); }
    const extra = this.call(22);
    if (extra === 1) reasons.push('켜진 인터럽트가 없습니다'); else if (extra === 2) reasons.push('설정된 소스가 없습니다');
    this.log.enter(mode, this.since, { sources: labels, detail: mode === 'DEEP' ? lpmDeepDetail(this.deepcut, this.iokeep) : '' });
    if (!this.call(23)) this.log.stuck(mode, reasons);
  }
  // The wake-up in the log. The interrupt by its vector name: from the project's vector table (soc.options.vectorNames,
  // every module), else from the event number for the modules known here.
  _logWake(mode, exc) {
    const soc = this.soc, event = exc >= 16 ? soc.icu.ielsr(exc - 16) & 0x1ff : 0, vector = (exc >= 16 && soc.options.vectorNames?.[exc - 16]) || vectorOf(event);
    const source = exc === 2 ? 'NMI' : exc === 15 ? 'SysTick' : exc >= 16 ? (vector ? lpmIrqLabel(vector) : `ELC 이벤트 0x${event.toString(16).toUpperCase().padStart(3, '0')}`) : '이벤트(WFE)';
    this.log.wake(mode, source, this.call(24), { core: true });
  }
  _face(what, a, b) {
    const soc = this.soc;
    switch (what) {
      case 0: return soc.system.get(a, b);
      case 1: return soc.icu.get(a ? WUPEN1 : WUPEN, 4);
      case 2: return soc.icu.ielsr(a);
      case 3: return soc.machine.nvic.isEnabled?.(a) ? 1 : 0;
      case 4: return this._op(Math.floor(a / 100), a % 100);
      // IOKEEP cleared: the pins take what the port registers say now.
      case 5: soc.ports.publishAll(); return 0;
      // What the stopped modules asked for meanwhile reaches the ICU at wake-up.
      case 6: soc.icu.raise(a); return 0;
      case 7: soc.icu.nmi(a); return 0;
      case 8: this._logEnter(MODES[a]); return 0;
      case 9: this._logWake(MODES[a], b); return 0;
      // A Deep Software Standby cancel request: the internal reset, with the I/O hold when IOKEEP is set.
      case 10: this.log.wake('DEEP', lpmCancelLabel(nameOfBit(RA_LPM_CANCEL_BITS, a)), this.call(24), { hold: this.hold }); return 0;
      case 11: this.log.reset(); return 0;
      default: soc.env.warn?.('[LPM] Snooze 모드는 에뮬레이터 모델에 없습니다 — Software Standby로 동작하고 스누즈 요청은 오지 않습니다.'); return 0;
    }
  }
}
