// RA6E1 watchdog timers as FSP r_wdt / r_iwdt drive them (registers from R7FA6E10F.h R_WDT_Type / R_IWDT_Type, the
// field codes from r_wdt.c / r_iwdt.c):
//   +0x00 WDTRR   refresh: 0x00 then 0xFF
//   +0x02 WDTCR   TOPS b1:0, CKS b7:4, RPES b9:8 (window end), RPSS b13:12 (window start)
//   +0x04 WDTSR   CNTVAL b13:0 (the down-counter), UNDFF b14, REFEF b15 (cleared by writing 0)
//   +0x06 WDTRCR  RSTIRQS b7: 1 reset, 0 NMI
//   +0x08 WDTCSTPR SLCSTP b7: stop while sleeping
// The WDT counts PCLKB / CKS; the IWDT its own 15 kHz clock (BSP_FEATURE_IWDT_CLOCK_FREQUENCY). Register-start mode
// (WDT only on the RA6E1: BSP_FEATURE_IWDT_SUPPORTS_REGISTER_START_MODE 0) takes the settings from the registers and
// starts at the first refresh; auto-start mode (OFS0 WDTSTRT b17 / IWDTSTRT b1 = 0) takes them from OFS0 and counts
// from the reset on. An underflow, or a refresh outside the window, sets UNDFF / REFEF and then resets the MCU
// (RSTSR1 WDTRF / IWDTRF) or, with RSTIRQS 0, raises the NMI (ICU NMISR WDTST b1 / IWDTST b0).
// The count stops in the low power modes that stop its clock (freeze / thaw, called by lpm.js): with SLCSTP (the IWDT:
// OFS0 IWDTSTPCTL) in Sleep, and the WDT always in Software Standby.
// Not modelled: the debugger stop (DBGSTOPCR: time does not pass while the debugger holds the core anyway).
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/wdt.rs, feature 62 stage 5 ③); this class is its face.
import { RaModel, KIND } from './rust.js';

// CKS code → divider (wdt_clock_division_t: the hardware field values).
export const WDT_CKS = Object.freeze({ 0: 1, 1: 4, 2: 16, 3: 32, 4: 64, 15: 128, 5: 256, 6: 512, 7: 2048, 8: 8192 });
// TOPS code → timeout in clocks.
export const WDT_TOPS = Object.freeze({ WDT: [1024, 4096, 8192, 16384], IWDT: [128, 512, 1024, 2048] });
export const IWDT_HZ = 15000;

export class Watchdog extends RaModel {
  constructor(soc, kind) { super(soc, kind, KIND.RA_WDT, 0x100); this.kind = kind; this.call(0, kind === 'IWDT' ? 1 : 0); this.reset(); }
  timeout() { return this.call(1); }
  hz() { return this.call(2); }
  // The counter now: it counts down from timeout - 1 at hz, and stops at 0 once it has underflowed.
  counter() { return this.call(3); }
  // A low power mode stops the count clock (lpm.js): the counter keeps its value and goes on from it when the mode ends.
  freeze() { return this.call(4) !== 0; }
  thaw() { this.call(5); }
  restart() { this.call(6); }
  plan() { this.call(7); }
  // The core clock changed (the BSP's clock set-up): the underflow is planned again.
  clockChanged() { this.call(8); }
  refresh() { this.call(9); }
  get cr() { return this.call(10); }
  get rcr() { return this.call(11); }
  get cstpr() { return this.call(12); }
  get flags() { return this.call(13); }
  get armed() { return this.call(14) !== 0; }
  get step() { return this.call(15); }
  get running() { return this.call(16) !== 0; }
  get frozen() { return this.call(17) !== 0; }
  get auto() { return this.call(18) !== 0; }
  get count() { return this.call(19); }
  get t0() { return this.call(20); }
  get hz0() { return this.call(21); }
  // The underflow that is planned (null when none).
  get ev() { return this.call(22) !== 0 ? {} : null; }
  // What the model asks of the chip: OFS0, PCLKB, a reset of the MCU (with the line of the log that says why), the NMI.
  _face(what, a, b) {
    if (what === 0) return (this.soc.bus?.ofs0 ?? 0xffffffff) >>> 0;
    if (what === 1) return this.soc.clock.pclkb;
    if (what === 2) {
      const why = a < 0 ? '시간 초과(언더플로)' : `창 밖에서 새로 고침(남은 카운트 ${a.toFixed(1)} %, 허용 ${Math.floor(b / 1000)}~${b % 1000} %)`;
      this.soc.env?.warn?.(`[${this.kind}] ${why} — MCU를 리셋합니다(RSTSR1.${this.kind}RF).`);
      this.soc.systemReset(this.kind);
      return 0;
    }
    this.soc.nmi?.(this.kind === 'IWDT' ? 0 : 1);
    return 0;
  }
}
