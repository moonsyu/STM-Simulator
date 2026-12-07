// RA6E1 DMA Controller (DMAC, 8 channels) as FSP r_dmac drives it (RA6E1 User's Manual 16 DMA Controller; offsets from
// R7FA6E10F.h R_DMAC0_Type / R_DMA_Type). Channel n at 0x40005000 + 0x40 n: DMSAR 0x00, DMDAR 0x04, DMCRA 0x08 (DMCRAL
// b15:0, DMCRAH b25:16), DMCRB 0x0C, DMTMD 0x10 (DCTG b1:0, SZ b9:8, DTS b13:12, MD b15:14), DMINT 0x13 (DTIE b4, ESIE b3,
// RPTIE b2), DMAMD 0x14 (DM b7:6, SM b15:14), DMOFR 0x18, DMCNT 0x1C (DTE), DMREQ 0x1D (SWREQ b0, CLRS b4), DMSTS 0x1E
// (ESIF b0, DTIF b4, ACT b7), DMSRR/DMDRR/DMSBS/DMDBS/DMBWR kept as written. DMAST (DMST) at 0x40005200.
// The activation event of channel n is ICU DELSRn (0x40006280 + 4n: the RA6E1 has no DELSR in the DMA block,
// BSP_FEATURE_DMAC_HAS_DELSR 0).
//
// A request (the DELSR event with DCTG = 01b, or DMREQ.SWREQ with DCTG = 00b) moves:
//   normal: one unit, DMCRA counts down; at 0 the transfer ends;
//   repeat: one unit, DMCRAL counts down; at 0 it reloads from DMCRAH, the repeat area (DTS) goes back to its start and
//           DMCRB counts down (the end at 0); with RPTIE each repeat-size end stops the channel (DTE 0, ESIF) and interrupts;
//   block:  DMCRAH units per request, the block area back after each block, DMCRB counts the blocks; RPTIE as above.
// The end clears DTE, sets DTIF and, with DTIE, raises DMACn_INT (event 0x20 + n). A software start with CLRS = 1
// (TRANSFER_START_MODE_REPEAT) keeps requesting until the channel stops. Transfers take no time. Repeat-block mode
// (MD 11b) is not modelled (nothing moves). Address modes: fixed, offset (DMOFR), increment, decrement.
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/dmac.rs, feature 62 stage 5 ③); this class is its face.
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

export const DMAC_EVENT = n => 0x20 + n;

export class Dmac extends RaModel {
  constructor(soc) { super(soc, 'DMAC', KIND.RA_DMAC, 0x300); this.reset(); }
  // The channels' bytes (0x40 each) and the common block: the model's.
  get bytes() { return viewOf(this, 'bytes', Uint8Array, wasm.stm_periph_regs(this._ptr), 0x300); }
  get common() { return this.bytes.subarray(0x200, 0x300); }
  reg(n, off, size = 4) { return this.call(2, n, off, size); }
  delsr(n) { return this.soc.icu.get(0x280 + n * 4, 4) & 0x1ff; }
  active(n) { return this.call(3, n) !== 0; }
  /** Whether a channel waits for `event` (DELSR with DCTG = 01b and DTE set). */
  listens(event) { return this.call(0, event) !== 0; }
  event(event) { this.call(1, event); }
  // DMREQ.SWREQ with DCTG = 00b: one request, or (CLRS) requests until the channel stops.
  software(n) { this.call(4, n); }
  // One request on channel n; returns the units moved.
  request(n) { return this.call(5, n); }
  get dmast() { return this.call(6); }
  get transfers() { return this.call(7); }
  // What the model asks of the chip: a channel's activation event, a change of who listens, an event to raise.
  _face(what, a) {
    if (what === 0) return this.delsr(a);
    if (what === 1) this.soc.listenersChanged?.();
    else this.soc.raiseEvent(a);
    return 0;
  }
}
