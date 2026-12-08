// RA6E1 RIIC (IIC0/IIC1) in master mode, as FSP r_iic_master drives it from its four interrupts:
//   R_IIC_MASTER_Write/Read → ICCR2.ST → START (ERI: STIE) and TDRE (TXI) → the ISR writes the address to ICDRT, then the
//   data bytes; the last byte's TEND (TEI, TEIE) → ICCR2.SP → STOP (ERI: SPIE) → TX_COMPLETE / RX_COMPLETE callback.
//   Receive: after the address with R/W = 1, RDRF (RXI) asks for a dummy ICDRR read, which starts each next byte; ACKBT
//   (written with ACKWP) answers the last byte with NACK; a NACK from the slave sets NACKF (ERI: NAKIE).
// Bytes reach the parts on the SDA/SCL nets through the session's I²C adapter (soc.i2cBus: the same devices the STM32
// I2C model talks to). Each byte takes nine SCL periods of the ICBRH/ICBRL/CKS setting.
//
// Slave mode, as FSP r_iic_slave drives it (ICSER.SAR0E with the own address in SARL0, ICIER = RXI | TXI after Open).
// The master is another board: its I²C adapter calls the slave interface below (the one the STM32 I2C model has:
// slaveListens / slaveAddress / slaveWrite / slaveRead / slaveNack / slaveStop), and the bus events it stands for are
// played to the registers one at a time, each when the program has taken the one before:
//   address + W → AAS0, START, RDRF with the address byte (RXI: the driver's dummy read), then RDRF per data byte
//     (RXI: RX_REQUEST callback at the first, the byte into the buffer; SCL is held while RDRF is set, ICMR3.WAIT);
//     the ACK of a byte is ICMR3.ACKBT as it stands when the byte arrives.
//   address + R → AAS0, START, TRS and TDRE (TXI: TX_REQUEST callback, ICDRT); ICDRT moves to the shift register at
//     once (TDRE again: one byte ahead), the master's ACK moves the next one, or sets TEND when there is none (TEI:
//     TX_MORE_REQUEST); its NACK sets NACKF (ERI) and, with ICDRT empty, TEND.
//   STOP (or a repeated START, which the adapter reports the same way) → STOP flag (ERI: RX_COMPLETE / TX_COMPLETE).
//   SCL held longer than the time-out (ICFER.TMOE, 2^16 reference clocks in long mode) → TMOF (ERI: ABORTED).
// The registers, the master's and the slave's state machines are on the Rust side (rust/stm-core/src/emu/ra6e1/iic.rs,
// feature 62 stage 5 ③). This class is the model's face: it keeps the device on the bus (the session's I²C adapter) and
// the log of what went over it.
import { wasm, viewOf } from '../core.js';
import { RaModel, KIND } from './rust.js';

export const IIC_EVENT_BASE = Object.freeze({ 0: 0x73, 1: 0x78 }); // + 0 RXI, 1 TXI, 2 TEI, 3 ERI (bsp_elc.h)
const STATES = ['idle', 'active', 'stopping'], SLAVE_STATES = [null, 'rx', 'tx'];
const none = v => (v < 0 ? null : v);

export class Iic extends RaModel {
  constructor(soc, channel) { super(soc, 'IIC' + channel, KIND.RA_IIC, 0x100); this.channel = channel; this.call(0, channel); this.log = []; this.device = null; this.reset(); }
  // The bytes of the block: the model's.
  get r() { return viewOf(this, 'r', Uint8Array, wasm.stm_periph_regs(this._ptr), 0x20); }
  bitUs() { return this.call(1); }
  timeoutUs() { return this.call(2); }
  pins() { const [scl] = this.soc.routedPins(this.name + '_SCL'), [sda] = this.soc.routedPins(this.name + '_SDA'); return { scl, sda }; }
  // ------------------------------------------------------------ slave side (the master is another board's I²C adapter)
  slaveAddressValue() { return this.call(22); }
  slaveListens(addr) { return this.call(3, addr) !== 0; }
  /** {address, sda, scl} while this channel answers as a slave (for a master that asks once per transfer). */
  slaveInfo() { const a = this.slaveAddressValue(); if (!this.slaveListens(a)) return null; const p = this.pins(); return p.sda && p.scl ? { address: a, ...p } : null; }
  slaveBusy() { return this.call(4) !== 0; }
  /** The program has taken every byte the master sent so far (or the transfer is gone): the next byte's ACK is known. */
  slaveSettled() { return this.call(5) !== 0; }
  slaveAddress(read) { this.call(6, read ? 1 : 0); return true; }
  slaveWrite(byte) { return this.call(7, byte & 0xff) !== 0; }
  // null: no byte in the shift register yet (the program has not written ICDRT) — SCL is held, the master asks again.
  slaveRead() { return none(this.call(8)); }
  slaveNack() { this.call(9); }
  slaveStop() { this.call(10); }
  peek(off) { return this.call(11, off); }
  output() { return { level: 1, openDrain: true }; } // SCL/SDA are released between transfers (the bus pull-ups hold them high)
  // ------------------------------------------------------------ what the model keeps
  get state() { return STATES[this.call(12)]; }
  get slaveState() { return SLAVE_STATES[this.call(13)]; }
  get tx() { return none(this.call(14)); }
  get rx() { return this.call(15); }
  get shifting() { return this.call(16, 0) !== 0; }
  get addressPhase() { return this.call(16, 1) !== 0; }
  get reading() { return this.call(16, 2) !== 0; }
  get dummy() { return this.call(16, 3) !== 0; }
  get pendingStop() { return this.call(16, 4) !== 0; }
  get outstanding() { return this.call(16, 5) !== 0; }
  get nacked() { return this.call(16, 6) !== 0; }
  // The bus events of the other board's master that wait for the program (their number).
  get ops() { return { length: this.call(17) }; }
  get txShift() { return none(this.call(18)); }
  get txHold() { return none(this.call(19)); }
  get ev() { return this.call(20, 0) !== 0 ? {} : null; }
  get condition() { return this.call(20, 1) !== 0 ? {} : null; }
  get pumpEv() { return this.call(20, 2) !== 0 ? {} : null; }
  get holdEv() { return this.call(20, 3) !== 0 ? {} : null; }
  get lastOp() { return this.call(21); }
  // What the model asks of this side: PCLKB, an event to raise, the device on the bus, a line of the log.
  _face(what, a, b) {
    const soc = this.soc;
    if (what === 0) return soc.clock.pclkb;
    if (what === 1) { soc.raiseEvent(a); return 0; }
    if (what === 2) {
      const d = this.device;
      switch (a) {
        case 0: this.device = soc.i2cBus(this.name, this.pins()); return this.device ? 1 : 0;
        case 1: d?.restart?.(); return 0;
        case 2: d?.stop?.(); this.device = null; return 0;
        case 3: return !!d && d.address(b >> 1, !!(b & 1)) !== false ? 1 : 0;
        case 4: return !!d && d.write(b) !== false ? 1 : 0;
        case 5: return d ? d.read() & 0xff : 0xff;
        case 6: d?.nack?.(); return 0;
        default: this.device = null; return 0;
      }
    }
    if (what === 3) {
      const us = soc.nowUs(), byte = b & 0xff, read = !!(b & 0x100), ack = !!(b & 0x200);
      this.log.push(a === 0 ? { us, type: 'start' } : a === 1 ? { us, type: 'restart' } : a === 2 ? { us, type: 'stop' }
        : a === 3 ? { us, type: 'address', addr: byte, read, ack } : a === 4 ? { us, type: 'write', byte, ack } : a === 5 ? { us, type: 'read', byte, ack }
        : a === 6 ? { us, type: 'slave-tx', byte } : a === 7 ? { us, type: 'slave-address', addr: byte, read } : a === 8 ? { us, type: 'slave-rx', byte }
        : a === 9 ? { us, type: 'slave-stop' } : { us, type: 'slave-timeout' });
      return 0;
    }
    if (what === 4) return soc.iicStopped?.(this.channel) ? 1 : 0;
    this.log = [];
    return 0;
  }
}
