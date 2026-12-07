// RA6E1 AGT0-5 (16-bit Low Power Asynchronous General Purpose Timer) in timer mode, as FSP r_agt drives it:
// R_AGT_Open (AGTCR = 0 and wait for TCSTF = 0, AGTMR1 count source TCK, AGTMR2 LOCO divider, AGT = period - 1),
// R_AGT_Start (AGTCR = 0xF1, wait for TCSTF = 1), R_AGT_Stop (AGTCR = 0xF0).
//
// The counter counts down from the reload value (the AGT register) and underflows to it again; each underflow sets
// TUNDF and raises AGTn_INT. Underflows are scheduled only while the ICU links that event (the count is computed when
// read otherwise).
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/agt.rs, feature 62 stage 5 ③); this class is its face.
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

export const AGT_EVENT = ch => 0x40 + 3 * ch; // ELC_EVENT_AGTn_INT (bsp_elc.h)

export class Agt extends RaModel {
  constructor(soc, channel) { super(soc, 'AGT' + channel, KIND.RA_AGT, 0x100); this.channel = channel; this.call(0, channel); this.reset(); }
  // The sixteen bytes of the block as they were written (the low power model reads the count source from them).
  get b() { return viewOf(this, 'b', Uint8Array, wasm.stm_periph_regs(this._ptr), 16); }
  hz() { return this.call(1); }
  period() { return this.call(2); }
  count() { return this.call(3); }
  plan() { this.call(4); }
  get running() { return this.call(5) !== 0; }
  get underflows() { return this.call(6); }
  get reload() { return this.call(7); }
  get counter() { return this.call(8); }
  get cma() { return this.call(9); }
  get cmb() { return this.call(10); }
  get t0() { return this.call(11); }
  // The underflow that is planned (null when none).
  get ev() { return this.call(12) !== 0 ? {} : null; }
  start() { this.call(13); }
  stop() { this.call(14); }
  // What the model asks of the chip: PCLKB, whether something takes an event, an event to raise.
  _face(what, a) {
    if (what === 0) return this.soc.clock.pclkb;
    if (what === 1) return this.soc.listens(a) ? 1 : 0;
    this.soc.raiseEvent(a);
    return 0;
  }
}
