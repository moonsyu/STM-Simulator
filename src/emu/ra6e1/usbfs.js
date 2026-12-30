// RA6E1 USB 2.0 Full-Speed module (USBFS, R_USB_FS0 at 0x4009_0000) in peripheral (function) mode as FSP r_usb_basic
// drives it, with the PC it is plugged into (feature 41). Register offsets and bits follow FSP's R7FA6E10F.h and
// r_usb_bitdefine.h; the behaviour is what the r_usb_basic / r_usb_pcdc sources (FSP 6.6, peripheral mode, Full-Speed,
// class PCDC) need, read from those sources. The RA6E1 hardware manual's USBFS chapter could not be checked: the points
// marked "assumed" below are guesses at the hardware and are named as such.
//
// Device side (the registers the driver reaches): SYSCFG, SYSSTS0, DVSTCTR0, the FIFO ports CFIFO / D0FIFO / D1FIFO with
// their FIFOSEL / FIFOCTR, INTENB0/1, BRDYENB / NRDYENB / BEMPENB, INTSTS0/1, BRDYSTS / NRDYSTS / BEMPSTS, FRMNUM, USBADDR,
// USBREQ / USBVAL / USBINDX / USBLENG, DCPCFG / DCPMAXP / DCPCTR, PIPESEL and the pipe window (PIPECFG / PIPEMAXP / PIPEPERI),
// PIPEnCTR, PIPEnTRE / PIPEnTRN; every other offset of the 0x408-byte block keeps what is written (DPUSR0R_FS, UCKSEL …).
// Pipes 0-9: pipe 0 (DCP) has one buffer of DCPMAXP bytes, pipes 1-5 two buffers when PIPECFG.DBLB is set, pipes 6-9 one.
//   CPU side: FRDY when the current buffer can be written (transmit) or holds a packet (receive); writing MXPS bytes or
//   BVAL ends a packet; reading all of a packet (or BCLR) frees the buffer.
//   BRDYSTS bit: the CPU side's current buffer became ready (assumed: also when the CPU moves on to the other, ready
//   buffer); BEMPSTS bit: a transmit pipe's buffers all went out. INTSTS0.BRDY / NRDY / BEMP are the ORs of the status bits
//   that are enabled (assumed: r_usb_basic's handler relies on it).
//   PID BUF lets the host move a packet; a short packet on a pipe with SHTNAK, or the transaction counter (TRENB) reaching
//   0, sets PID to NAK (assumed).
// Interrupt USBFS_INT (ELC event 0x6D): a level — while an enabled status remains after a write, the event is raised again
// (the driver's handler clears one cause per entry). USBFS_RESUME (0x6E) is never raised: suspend/resume is not modelled.
// The module does nothing in the module-stop state (MSTPCRB bit 11).
//
// The host (UsbHost): VBUS is present from power-on (INTSTS0.VBSTS, VBINT). When the device turns on the D+ pull-up
// (SYSCFG.DPRPU) the host resets the bus and enumerates in a fixed order: GET_DESCRIPTOR(Device, 18), SET_ADDRESS(1)
// (answered by the hardware: USBADDR, DVSQ Address — assumed, without a control transfer interrupt), GET_DESCRIPTOR(Device,
// 18), GET_DESCRIPTOR(Configuration, 9), GET_DESCRIPTOR(Configuration, wTotalLength), SET_CONFIGURATION (DVSQ Configured at
// its status stage), SET_LINE_CODING (115200 bps, 1 stop bit, no parity, 8 data bits), SET_CONTROL_LINE_STATE (DTR, RTS).
// A STALL or a descriptor it cannot read stops it there. Then it moves the bytes the serial monitor typed into the bulk OUT
// endpoint, in packets of its maximum packet size (the last one short), takes what the device puts in the bulk IN endpoint
// (the monitor's output) and drops what comes on the interrupt IN endpoint. The endpoints are the ones the configuration
// descriptor names.
// Timing (fixed, so a run is the same each time): reset 1 ms after the pull-up, the first request 10 ms after the reset,
// 1 ms between requests, and each transaction HOST_LATENCY_US after what the device did last.

// The model — the device and its PC — is on the Rust side (rust/stm-core/src/emu/ra6e1/usbfs.rs, feature 62 stage 5 ③);
// the classes here are its face. The PC's terminal (`output`) and its record (`events`) are kept here: the model hands
// them over byte by byte and line by line.
import { wasm } from '../core.js';
import { within } from '../stm32f446/rust.js';
import { RaModel, KIND } from './rust.js';
import { SERIAL_LIMIT, keepSerial, bytesText } from '../../uart-text.js';

export const USBFS_EVENT = Object.freeze({ INT: 0x6d, RESUME: 0x6e });
/** Line coding the host sets: 115200 bps, 1 stop bit, no parity, 8 data bits (usb_pcdc_linecoding_t). */
export const USB_HOST_LINE_CODING = Object.freeze([0x00, 0xc2, 0x01, 0x00, 0x00, 0x00, 0x08]);

const STATES = ['detached', 'attached', 'reset', 'enumerating', 'configured', 'ready', 'stalled'];
// The lines of the PC's record the model names by number.
const LOG = ['RESET', 'DETACH', 'STALL', 'TIMEOUT', 'SET_ADDRESS(1)', 'SET_CONFIGURATION', 'SET_LINE_CODING', 'SET_CONTROL_LINE_STATE'];

// A pipe as tests reach it: its number, for `inPacket` / `outPacket`, and whether a buffer of it holds a packet.
class Pipe {
  constructor(dev, n) { this.dev = dev; this.n = n; }
  anyValid() { return this.dev.call(10, this.n) !== 0; }
}

export class UsbFs extends RaModel {
  constructor(soc) {
    super(soc, 'USBFS', KIND.RA_USBFS, 0x408);
    this.host = new UsbHost(this);
    this.pipes = Array.from({ length: 10 }, (_, n) => new Pipe(this, n));
    this.reset();
  }
  // The debugger's view: no FIFO data is taken.
  peek(off, size) { return within(this, () => wasm.stm_periph_read_reg(this._ptr, off, size, 1)) >>> 0; }
  stopped() { const m = this.soc.mstp; return !!m && !!(m.peek(0x4, 4) & (1 << 11)); }
  get dvsq() { return this.call(7); }
  setLatched(bits) { this.call(8, bits); }
  busReset() { this.call(9); }
  /** An IN transaction: the packet of the pipe's next full buffer, or null (NAK; 'STALL'). */
  inPacket(p) {
    const n = this.call(14, p.n);
    if (n === -2) return 'STALL';
    if (n < 0) return null;
    const data = []; for (let i = 0; i < n; i++) data.push(this.call(13, i));
    return data;
  }
  /** An OUT transaction: true when the pipe took the packet, null (NAK) or 'STALL'. */
  outPacket(p, data) {
    this.call(11); for (const b of data) this.call(12, b & 0xff);
    const r = this.call(15, p.n);
    return r === 1 ? true : r === 2 ? 'STALL' : null;
  }
  // What the model asks: the module-stop state, the interrupt request, a line of the PC's record, a byte for its terminal.
  _face(what, a, b) {
    if (what === 0) return this.stopped() ? 1 : 0;
    if (what === 1) this.soc.raiseEvent(USBFS_EVENT.INT);
    else if (what === 2) this.host.events.push(LOG[a]);
    else if (what === 3) this.host.events.push(`GET_DESCRIPTOR(${a === 1 ? 'Device' : 'Configuration'}, ${b})`);
    else if (what === 4) this.host.output.push(a);
    else { const out = this.host.output; if (out.length > SERIAL_LIMIT) out.splice(0, out.length - keepSerial(bytesText(out)).length); }
    return 0;
  }
}

// The PC: enumeration, then the serial monitor's bytes over the bulk endpoints (see the top of the file).
export class UsbHost {
  // The PC's terminal (`output`) and its record of what it did (`events`) stay across a reset of the device.
  constructor(dev) { this.dev = dev; this.output = []; this.events = []; }
  get soc() { return this.dev.soc; }
  /** What it had not sent yet is dropped (the device left the bus). */
  reset() { this.dev.call(0); }
  get state() { return STATES[this.dev.call(1)]; }
  /** The bytes that wait for the bulk OUT endpoint. */
  get queue() { const n = this.dev.call(2), bytes = []; for (let i = 0; i < n; i++) bytes.push(this.dev.call(3, i)); return bytes; }
  /** The endpoints the configuration descriptor named (null before it was read). */
  get endpoints() {
    if (this.dev.call(6, 3) < 0) return null;
    const ep = which => { const n = this.dev.call(6, which, 0); return n < 0 ? null : { ep: n, maxp: this.dev.call(6, which, 1) }; };
    return { bulkIn: ep(0), bulkOut: ep(1), intIn: ep(2) };
  }
  /** Bytes typed in the serial monitor for the device (host to device). */
  send(bytes) { for (const b of bytes) this.dev.call(4, b & 0xff); this.dev.call(5); return bytes.length; }
}
