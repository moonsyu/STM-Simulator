// RA6E1 Data Transfer Controller (DTC) as FSP r_dtc drives it (RA6E1 User's Manual 17 Data Transfer Controller; offsets
// from R7FA6E10F.h R_DTC_Type): DTCCR (RRS b4) 0x00, DTCVBR 0x04, DTCADMOD 0x08, DTCST (b0) 0x0C, DTCSTS 0x0E (the DTC is
// never seen busy: a transfer runs within the event). r_dtc in a flat (secure) project writes DTCCR_SEC 0x10 and
// DTCVBR_SEC 0x14: the same registers here (one vector table; TrustZone attribution is not modelled).
//
// An ICU slot n whose IELSRn.DTCE (b24) is set hands its event to the DTC instead of the CPU: the DTC reads the address of
// the transfer information from the vector table (DTCVBR + 4n) and runs it. The transfer information in memory is what
// FSP's transfer_info_t is: word 0 = MRA (b31:24: MD b7:6, SZ b5:4, SM b3:2) and MRB (b23:16: CHNE b7, CHNS b6, DISEL b5,
// DTS b4, DM b3:2), then SAR, DAR, CRB (+12) and CRA (+14). After the transfer SAR, DAR, CRA and CRB are written back.
//   normal: one unit per activation, CRA counts down (0 = 65536); at 0 the transfer ends.
//   repeat: one unit, CRAL counts down; at 0 it reloads from CRAH and the repeat area's address (DTS: source or
//           destination) goes back to where it started. A repeat transfer never ends.
//   block:  CRAH units (0 = 256) per activation, the block area's address back after each block, CRB counts the blocks.
// Chain (CHNE): the next information (+16) runs in the same activation, every time (CHNS 0) or when the counter reached 0
// (CHNS 1).
// The CPU gets the interrupt (IR stays set) when an information with DISEL set ran, or when a normal or block transfer
// ended; an end without DISEL also clears DTCE. (Assumption: for a chain the rule is applied to each information that ran
// — the manual's wording for chains could not be checked.)
// Transfer sizes 1, 2 and 4 bytes; an access the bus refuses stops the transfer.
// The model is on the Rust side (rust/stm-core/src/emu/ra6e1/dtc.rs, feature 62 stage 5 ③); this class is its face.
import { RaModel, KIND } from './rust.js';

export class Dtc extends RaModel {
  constructor(soc) { super(soc, 'DTC', KIND.RA_DTC, 0x400); this.reset(); }
  enabled() { return this.call(0) !== 0; }
  /** An activation from ICU slot `slot`. Returns {cpu, clearDtce}: whether the IR flag is set for the CPU, and DTCE cleared. */
  activate(slot) { const r = this.call(1, slot); return { cpu: !!(r & 1), clearDtce: !!(r & 2) }; }
  get transfers() { return this.call(2); }
  get activations() { return this.call(3); }
  get dtccr() { return this.call(4); }
  get dtcvbr() { return this.call(5); }
  get dtcadmod() { return this.call(6); }
  get dtcst() { return this.call(7); }
}
