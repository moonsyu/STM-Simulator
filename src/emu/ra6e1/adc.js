// RA6E1 ADC12 unit 0 (S12AD0) as FSP r_adc drives it: R_ADC_Open (ADCSR mode, ADCER resolution/alignment),
// R_ADC_ScanCfg (ADANSA channel mask), R_ADC_ScanStart (ADCSR.ADST = 1 for a software trigger), R_ADC_StatusGet
// (ADST), R_ADC_Read (ADDRn).
//
// Channels AN000-AN008, AN012, AN013 (BSP_FEATURE_ADC_UNIT_0_CHANNELS_MASK 0x31FF) read the voltage the circuit puts on
// their pin, against VREFH0 = 3.3 V on the FPB-RA6E1. A single scan takes `SCAN_US_PER_CHANNEL` per selected channel,
// then stores every result, clears ADST and raises ADC0_SCAN_END (the scan end interrupt has no enable bit on the RA;
// r_adc links it in the ICU when a callback is set). Continuous scan keeps ADST set: ADDRn reads the pin when read, and
// the scan end event repeats only while the ICU links it.
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/adc.rs, feature 62 stage 5 ③); this class is its face.
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

export const ADC_CHANNEL_PINS = Object.freeze({ 0: 'P000', 1: 'P001', 2: 'P002', 3: 'P003', 4: 'P004', 5: 'P005', 6: 'P006', 7: 'P007', 8: 'P008', 12: 'P014', 13: 'P015' });
export const ADC0_SCAN_END = 0x160;

export class Adc12 extends RaModel {
  constructor(soc) { super(soc, 'ADC0', KIND.RA_ADC, 0x200); this.reset(); }
  // The 16-bit registers: the model's.
  get r() { return viewOf(this, 'r', Uint16Array, wasm.stm_periph_regs(this._ptr), 0x100); }
  get(off) { return this.r[off >> 1]; }
  channels() { const m = this.call(0); return Object.keys(ADC_CHANNEL_PINS).map(Number).filter(ch => m & (1 << ch)); }
  continuous() { return this.call(1) !== 0; }
  bits() { return this.call(2); }
  // A conversion result as ADDRn holds it (resolution, then right or left alignment).
  code(ch) { return this.call(3, ch); }
  scanUs() { return this.call(4); }
  start() { this.call(5); }
  // An ELC link to ELC_PERIPHERAL_ADC0 (group A, feature 36) starts a scan; group B is not modelled.
  elcTrigger(group) { if (group === 'A') this.call(6); }
  get scans() { return this.call(7); }
  get elcScans() { return this.call(8) || undefined; }
  // The scan end that is planned (null when none).
  get ev() { return this.call(9) !== 0 ? {} : null; }
  peek(off, size) { return this.call(10, off, size); }
  // What the model asks of the chip: the voltage on a channel's pin, whether something takes an event, an event to raise.
  _face(what, a) {
    if (what === 0) return this.soc.analogIn(ADC_CHANNEL_PINS[a]) ?? 0;
    if (what === 1) return this.soc.listens(a) ? 1 : 0;
    this.soc.raiseEvent(a);
    return 0;
  }
}
