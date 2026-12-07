// RA6E1 Event Link Controller (ELC) as FSP r_elc drives it (RA6E1 User's Manual 18 Event Link Controller; register
// offsets from R7FA6E10F.h R_ELC_Type): ELCR (ELCON b7) at 0x00, ELSEGR0/1 (software events: WI b7, WE b6, SEG b0) at 0x02 /
// 0x04, ELSRn (ELS b8:0, one per elc_peripheral_t) at 0x10 + 4n.
//
// An event a peripheral raises (soc.raiseEvent) reaches the ELSRn slots that select it while ELCON is set. The modelled
// consumer is ADC0 (ELSR8, ELC_PERIPHERAL_ADC0: the group A start trigger ADSTRGR.TRSA = ELC_AD0); a link to another
// peripheral (GPT start/stop, ADC group B, DAC, I/O ports) is kept as written and does nothing.
// R_ELC_SoftwareEventGenerate writes ELSEGRn 0x00 → 0x40 → 0x41: the SEG write with WE set raises
// ELC_SOFTWARE_EVENT_n (0xB5 + n), which goes to every consumer of events (ICU, DTC, DMAC, other ELC links).
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/elc.rs, feature 62 stage 5 ③); this class is its face.
import { RaModel, KIND } from './rust.js';

export const ELC_SOFTWARE_EVENT = n => 0xb5 + n;
const ELSR_COUNT = 23;

export class Elc extends RaModel {
  constructor(soc) { super(soc, 'ELC', KIND.RA_ELC, 0x80); this.reset(); }
  enabled() { return this.call(0) !== 0; }
  /** Whether a link takes `event` (a model schedules an event only when something consumes it). */
  listens(event) { return this.call(1, event) !== 0; }
  event(event) { this.call(2, event); }
  get links() { return this.call(3); }
  get elcr() { return this.call(4); }
  get elsegr() { return [this.call(5, 0), this.call(5, 1)]; }
  get elsr() { return Uint16Array.from({ length: ELSR_COUNT }, (_, n) => this.call(6, n)); }
  // What the model asks of the chip: the links changed, an event is raised, the link to ADC0 fired.
  _face(what, a) {
    if (what === 0) this.soc.listenersChanged?.();
    else if (what === 1) this.soc.raiseEvent(a);
    else this.soc.adc0.elcTrigger('A');
    return 0;
  }
}
