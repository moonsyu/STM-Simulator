// RA6E1 CAN module (R_CAN0 at 0x400A_8000) in normal mailbox mode, as FSP r_can drives it, with a virtual CAN node on the
// bus (feature 40). Register offsets and bits follow FSP's R7FA6E10F.h (R_CAN0_Type); the behaviour is what r_can.c (FSP
// 6.6) needs, read from that source. The RA6E1 hardware manual's CAN chapter could not be checked: the points marked
// "assumed" below are guesses at the hardware and are named as such.
//
// Registers: the mailboxes MB0-31 (ID, DL, D0-7, TS), MKR0-7, FIDCR0-1, MKIVLR, MIER, MCTL_TX / MCTL_RX 0-31 (one byte each),
// CTLR, STR (read only), BCR, RFCR / RFPCR / TFCR / TFPCR (kept as written: the FIFO is not modelled), EIER, EIFR, RECR /
// TECR (0: no bus errors here), ECSR, CSSR, MSSR (read only) / MSMR, TSR, AFSR (kept), TCR.
//   CTLR.CANM / SLPM take effect at once (STR's RSTST / HLTST / SLPST follow; assumed: no wait for the bus to go idle),
//   TSRC reads back 0 (the time stamp counter restarts). SLPM is ignored in CAN operation mode (assumed).
//   Entering CAN reset mode clears every MCTL (requests and flags; a frame waiting to go is dropped), EIFR, MSMR, ECSR's
//   error flags and the time stamp counter (assumed); TCR keeps its value (assumed: r_can keeps its own copy of the test
//   mode across a reset-mode transition).
//   MCTL: bit 0 (NEWDATA / SENTDATA) and bit 2 (MSGLOST / TRMABT) are cleared by writing 0, a 1 leaves them; SENTDATA is not
//   cleared by the write that also clears TRMREQ (r_can's transmit ISR writes 0 twice for that); RECREQ, TRMREQ and ONESHOT
//   keep what is written. A mailbox with RECREQ is a receive mailbox.
//   MSSR: the lowest mailbox found by MSMR's mode — 0 receive (NEWDATA), 1 transmit (SENTDATA), 2 message lost (MSGLOST),
//   3 channel search (the lowest set bit of CSSR); SEST (b7) when none.
// The bus (one frame at a time; fixed frame lengths without bit stuffing — standard data frame 47 + 8 × DLC bits with the
// interframe space, extended 67 + 8 × DLC, a remote frame without data; the bit time from BCR and PCLKB):
//   In CAN operation mode a mailbox with TRMREQ goes out, the lowest ID first (CTLR.TPM: the lowest mailbox first); the
//   virtual node's frames take part in the same arbitration. At the end of the frame: SENTDATA, the transmit interrupt
//   (event CAN0_MAILBOX_TX 0xA5 when MIER enables the mailbox). The virtual node is always on the bus and acknowledges, so
//   a frame never fails: TECR / RECR stay 0 and EIFR has only the overrun flag.
//   Reception (the node's frames, and the board's own with a loopback test mode): the receive mailboxes in number order;
//   the first whose IDE (by CTLR.IDFM: standard only, extended only, or the mailbox's IDE in mixed mode — assumed) and RTR
//   match and whose ID matches under the mask (MKR of the mailbox's group of four, all bits when MKIVLR invalidates the
//   mailbox's mask) takes the frame: NEWDATA and the receive interrupt (CAN0_MAILBOX_RX 0xA4). If NEWDATA was still set,
//   MSGLOST (STR.NMLST): with CTLR.MLM 0 (overwrite) the new frame replaces the old and the receive interrupt comes again,
//   with MLM 1 (overrun) the new frame is dropped and EIFR.ORIF raises the error interrupt (CAN0_ERROR 0xA1) when EIER.ORIE
//   is set. In overwrite mode the error interrupt is not raised (r_can.c's error ISR says the hardware fires it for a lost
//   message only in overrun mode; assumed).
//   The receive interrupt is raised before the transmit interrupt of a looped-back frame (both at its end).
//   Test modes (TCR, written in CAN halt mode): internal loopback (TSTM 11b) — the board acknowledges its own frames, takes
//   them into its receive mailboxes and neither sends them to the node nor hears the node; external loopback (10b) — its
//   frames go to the node and into its own receive mailboxes, and it hears the node; listen only (01b) — it hears the node
//   and sends nothing (a transmit request stays pending). The three are assumed (not checked against the manual).
//   CAN halt, reset and sleep modes neither send nor receive; a frame already on the bus ends as if the mode had not changed
//   (assumed); transmit requests wait for CAN operation mode again (CAN reset mode clears them, above).
// The module does nothing in the module-stop state (MSTPCRB bit 2): reads 0, writes are ignored, the node's frames are lost.

import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

export const CAN_EVENT = Object.freeze({ ERROR: 0xa1, FIFO_RX: 0xa2, FIFO_TX: 0xa3, MAILBOX_RX: 0xa4, MAILBOX_TX: 0xa5 });
const SIZE = 0x85c, OUTPUT_LINES = 1000;
const MODES = ['operation', 'halt', 'reset', 'sleep'], TESTS = ['normal', 'listen', 'external', 'internal'];
// A frame the model gives in four numbers (the ID, the flags, the data as two words): null when the ID is below 0.
const frameOf = get => {
  const id = get(0); if (id < 0) return null;
  const flags = get(1), remote = !!(flags & 2), dlc = flags >>> 2, low = get(2), high = get(3), data = [];
  for (let i = 0; i < (remote ? 0 : Math.min(8, dlc)); i++) data.push(((i < 4 ? low : high) >>> (8 * (i & 3))) & 0xff);
  return { id, extended: !!(flags & 1), remote, dlc, data };
};
const word = (data, at) => ((data[at] ?? 0) | ((data[at + 1] ?? 0) << 8) | ((data[at + 2] ?? 0) << 16) | ((data[at + 3] ?? 0) << 24)) >>> 0;

/** Bits a frame takes on the bus, with the interframe space and without stuff bits. */
export const canFrameBits = f => (f.extended ? 67 : 47) + (f.remote ? 0 : 8 * Math.min(8, f.dlc));

/** A line the serial monitor sends to the virtual CAN node as a frame, or null when it is not one: hexadecimal tokens —
 *  the ID (an extended 29-bit ID when written with 4 or more digits or above 0x7FF), then 0-8 data bytes, or R and the
 *  DLC (0-8) for a remote frame. A 0x prefix is allowed, letters in either case; the line's CR / LF are ignored. */
export function parseCanLine(text) {
  const tokens = String(text).replace(/[\r\n]+/g, ' ').trim().split(/\s+/).filter(Boolean);
  const hexOf = t => { const m = /^(?:0x)?([0-9a-f]+)$/i.exec(t); return m ? { digits: m[1].length, value: parseInt(m[1], 16) } : null; };
  if (!tokens.length) return null;
  const id = hexOf(tokens[0]); if (!id || id.digits > 8 || id.value > 0x1fffffff) return null;
  const extended = id.digits >= 4 || id.value > 0x7ff, rest = tokens.slice(1);
  if (rest.length && /^r$/i.test(rest[0])) {
    if (rest.length !== 2 || !/^[0-8]$/.test(rest[1])) return null;
    return { id: id.value, extended, remote: true, dlc: Number(rest[1]), data: [] };
  }
  if (rest.length > 8) return null;
  const data = [];
  for (const t of rest) { const b = hexOf(t); if (!b || b.digits > 2) return null; data.push(b.value); }
  return { id: id.value, extended, remote: false, dlc: data.length, data };
}
/** A frame as the virtual node shows it: "123 [3] 01 02 03", "1ABCDEF0 [0]", "123 [4] R". */
export function formatCanFrame(f) {
  const id = f.id.toString(16).toUpperCase().padStart(f.extended ? 8 : 3, '0');
  return `${id} [${f.dlc}]${f.remote ? ' R' : f.data.slice(0, Math.min(8, f.dlc)).map(b => ' ' + b.toString(16).toUpperCase().padStart(2, '0')).join('')}`;
}

// The registers, the mailboxes and the bus (arbitration, frame times, reception) are on the Rust side
// (rust/stm-core/src/emu/ra6e1/can.rs, feature 62 stage 5 ③). This class is the model's face; the lines the virtual node
// shows are kept by `CanNode` below.
export class Can extends RaModel {
  constructor(soc) { super(soc, 'CAN0', KIND.RA_CAN, SIZE); this.node = new CanNode(this); this.reset(); }
  // The bytes of the block as they were written: the model's.
  get mem() { return viewOf(this, 'mem', Uint8Array, wasm.stm_periph_regs(this._ptr), SIZE); }
  stopped() { const m = this.soc.mstp; return !!m && !!(m.peek(0x4, 4) & (1 << 2)); }
  // The debugger's view (no time passes).
  peek(off, size) { return this._read(off, size); }
  // ------------------------------------------------------------ state
  get ctlr() { return this.call(8, 0); }
  get eifr() { return this.call(8, 1); }
  get ecsr() { return this.call(8, 2); }
  get msmr() { return this.call(8, 3); }
  get tcr() { return this.call(8, 4); }
  get tsBase() { return this.call(8, 5); }
  get canm() { return (this.ctlr >> 8) & 3; }
  get sleeping() { return !!(this.ctlr & 0x400) && this.canm !== 0; }
  /** 'operation', 'halt', 'reset' or 'sleep'. */
  get mode() { return MODES[this.call(0)]; }
  /** The test mode TCR selects: 'normal', 'listen', 'external' (loopback) or 'internal' (loopback). */
  get test() { return TESTS[this.call(1)]; }
  get idfm() { return (this.ctlr >> 1) & 3; }
  /** Whether the board takes the node's frames now (CAN operation mode, not internal loopback, the module running). */
  hearsBus() { return this.call(2) !== 0; }
  str() { return this.call(3); }
  mctlByte(j) { return this.call(4, j); }
  // The message control of each mailbox, as its byte says it.
  get mctl() { return Array.from({ length: 32 }, (_, j) => { const b = this.mctlByte(j); return { flag: b & 1, lost: (b >> 2) & 1, oneshot: (b >> 4) & 1, recreq: (b >> 6) & 1, trmreq: (b >> 7) & 1, active: (b >> 1) & 1 }; }); }
  search() { return this.call(5); }
  bitUs() { return this.call(6); }
  tsr() { return this.call(7); }
  /** The transmit mailbox that wins the bus next, or -1. */
  nextMailbox() { return this.call(20); }
  /** Starts the next frame when the bus is free: the board's best mailbox or the node's next frame, by arbitration. */
  kick() { this.call(9); }
  // The frame on the bus (null when it is free).
  get busy() { const who = this.call(16); if (!who) return null; const frame = frameOf(k => this.call(15, 0, k)); return who === 1 ? { from: 'board', mailbox: this.call(17), frame, dropped: this.call(18) !== 0 } : { from: 'node', frame }; }
  _stage(f) { this.call(10, word(f.data, 0), word(f.data, 4)); return (f.extended ? 1 : 0) | (f.remote ? 2 : 0) | (f.dlc << 2); }
  /** A frame on the bus at its end: into the first receive mailbox that accepts it (its number, or -1). */
  receive(f) { const flags = this._stage(f); return this.call(19, f.id, flags); }
  // A frame of the node goes on the bus.
  _send(f) { const flags = this._stage(f); this.call(11, f.id, flags); }
  // What the model asks of this side: PCLKB, an event to raise, the module-stop state, a frame the node heard.
  _face(what, a) {
    if (what === 0) return this.soc.clock?.pclkb ?? 0;
    if (what === 1) { this.soc.raiseEvent(a); return 0; }
    if (what === 2) return this.stopped() ? 1 : 0;
    this.node.heard(frameOf(k => this.call(14, 0, k)));
    return 0;
  }
}

// The other node on the bus: it acknowledges every frame, keeps what the board sent as lines for the serial monitor, and
// puts the frames typed there on the bus. Its bit rate is the board's. What it shows stays across a reset of the board;
// what it had not sent yet is dropped (the frames that wait are the model's).
export class CanNode {
  constructor(can) { this.can = can; this.output = []; }
  // The frames that wait for the bus (at most OUTPUT_LINES, the oldest first).
  get queue() { const can = this.can; return Array.from({ length: can.call(12) }, (_, i) => frameOf(k => can.call(13, i, k))); }
  reset() { /* the model drops the waiting frames when it is reset */ }
  heard(f) { this.output.push(formatCanFrame(f)); if (this.output.length > OUTPUT_LINES) this.output.splice(0, this.output.length - OUTPUT_LINES); }
  /** A line typed in the serial monitor: the frame goes on the bus (lost when the board does not hear the bus); 0 when the
   *  line is not a frame, else the line's length. */
  send(text) {
    const f = parseCanLine(text); if (!f) return 0;
    if (this.can.hearsBus()) this.can._send(f);
    return String(text).length;
  }
}
