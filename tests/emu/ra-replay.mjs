// Replays a recorded trace of register accesses, time steps and calls on an RA6E1 chip model and answers what each
// step gave and a digest of the state after it. The traces of tests/fixtures/moved-emu/ra-*.json were recorded with
// the JavaScript models as they were before they moved to Rust (feature 62 stage 5 ③); the test (ra-moved.test.js)
// replays them on the models of today. `trace.view` names what a trace compares (`VIEWS`).
import { createHash } from 'node:crypto';
import { Machine } from '../../src/emu/machine.js';

const digest = value => createHash('sha1').update(JSON.stringify(value)).digest('hex').slice(0, 16);
/** What every trace compares: the time, the scheduler, the interrupt lines and the first IELSR slots. */
function common(m, soc, warns) {
  const ielsr = []; for (let n = 0; n < 12; n++) ielsr.push(soc.icu.ielsr(n) >>> 0);
  return { cycles: m.cpu.cycles, us: soc.nowUs(), next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), ielsr, clock: { ...soc.clock }, warns: warns.splice(0) };
}
const fold = (get, size) => { let s = 0; for (let off = 0; off < size; off++) s = (Math.imul(s, 31) + get(off)) >>> 0; return s; };
export const VIEWS = {
  // The low power model: its mode and registers, what it stopped and holds back, its log, and the models it stops
  // (timers, watchdogs, the RTC, SysTick) with the pins and the reset status.
  lpm(m, soc, trace, resets, told, lows) {
    const l = soc.lpm, log = l.log, run = {};
    for (const [ch, t] of Object.entries(soc.gpts)) run['gpt' + ch] = !!t.running;
    for (const [ch, t] of Object.entries(soc.agts)) run['agt' + ch] = [!!t.running, t.count()];
    for (const k of ['wdt', 'iwdt']) run[k] = [!!soc[k].running, !!soc[k].frozen, soc[k].counter()];
    return { lpm: [l.mode, l.since, l.dpsbycr, l.dpsier, l.dpsifr, l.dpsiegr, !!l.hold, l.frozen.map(([dev, how]) => [dev.name ?? '', how]), [...l.deferred], [...l.deferredNmi], !!l.viaLpm, !!l.quiet, l.deepcut, l.iokeep, l.wupen(), (trace.events ?? []).map(e => (l.listens(e) ? 1 : 0)).join('')],
      log: [lows.splice(0), !!log.sleepLogged, Number.isFinite(log.lastStandby) ? log.lastStandby : null, !!log.logged, [...log.stuckSaid]],
      run, rtc: [!!soc.rtc.running, soc.rtc.now()], systick: m.scs.stCtrl, nmisr: soc.icu.nmisr, rst: { ...soc.resetStatus }, resets: resets.splice(0), pins: [...soc.pins].sort(([a], [b]) => (a < b ? -1 : 1)),
      regs: [0x400, 0x402, 0x404, 0x406, 0x408, 0x40a, 0x40c].map(off => soc.system.read(off, 2)) };
  },
  // The chip's own blocks: the system block (clocks, reset status), the ICU, the I/O ports with the pins they publish,
  // and the register files that only keep what is written (`trace.signals`, `trace.events`: what the chip is asked about).
  chip(m, soc, trace, resets) {
    const s = soc.system, i = soc.icu, p = soc.ports, ielsr = [], pfs = [];
    for (let n = 0; n < 96; n++) ielsr.push(i.ielsr(n) >>> 0);
    for (let n = 0; n < 15 * 16; n++) pfs.push(p.peek(0x800 + n * 4, 4) >>> 0);
    const files = ['MSTP', 'FCACHE', 'SRAM', 'BUS', 'CPSCU', 'DEBUG', 'PSCU', 'CACHE'].map(name => { const f = soc.peripheral(name); return fold(off => f.peek(off, 1), f.size); });
    return { system: [fold(off => s.get(off, 1), 0x700), s.oscsf(), s.clocks(), s.peek(0x20, 4), s.peek(0x3fe, 2)], rst: { ...soc.resetStatus }, reason: soc.resetReason ?? null, resets: resets.splice(0),
      icu: [fold(off => i.get(off, 1), 0x500), i.nmisr, ielsr, i.peek(0x120, 2), (trace.events ?? []).map(e => (i.linked(e) ? 1 : 0) + (soc.listens(e) ? 2 : 0)).join('')],
      ports: [pfs, p.pwpr, Array.from(p.inputs), [0, 1, 4, 10].map(port => [p.bits(port, 0), p.bits(port, 2), p.peek(port * 0x20, 4)]), p.cfg(1, 9), p.state(4, 0), p.inputBit(1, 5)],
      pins: [...soc.pins].sort(([a], [b]) => (a < b ? -1 : 1)), files, unknown: [...soc.unknown.values()].map(u => [u.address, u.write, u.count]),
      asked: [(trace.signals ?? []).map(sig => soc.routedPins(sig)), soc.flashWriteEnabled(), soc.iicStopped(0), soc.iicStopped(1), soc.gptRunning()] };
  },
  // The event link controller and the AGT timers.
  elcAgt(m, soc, { events }) {
    const e = soc.elc, agts = {};
    for (const [ch, t] of Object.entries(soc.agts)) agts[ch] = [t.reload, t.counter, t.cma, t.cmb, Array.from(t.b), !!t.running, t.t0, t.underflows, !!t.ev, t.hz(), t.count(), t.period()];
    return { agts, elc: [e.elcr, [...e.elsegr], Array.from(e.elsr), e.links, e.enabled(), events.map(x => e.listens(x) ? 1 : 0).join('')] };
  },
  // The GPT timers with the pins they drive, and the two watchdogs with what they ask of the chip (NMI, reset).
  gptWdt(m, soc, trace, resets) {
    const gpts = {}, dogs = {};
    for (const [ch, t] of Object.entries(soc.gpts)) gpts[ch] = [Array.from(t.r), !!t.running, t.t0, t.c0, t.overflows, !!t.ev, t.hz(), t.count(), t.period(), t.output('GTIOCA'), t.output('GTIOCB'), t.oneShot(), !!t.buffered(), !!t.needsCycle(), t.max];
    for (const k of ['wdt', 'iwdt']) { const d = soc[k]; dogs[k] = [d.cr, d.rcr, d.cstpr, d.flags, !!d.armed, d.step, !!d.running, !!d.frozen, !!d.auto, d.count, d.t0, d.hz0, !!d.ev, d.timeout(), d.hz(), d.counter()]; }
    return { gpts, dogs, nmisr: soc.icu.nmisr, rst: { ...soc.resetStatus }, pins: [...soc.pins].filter(([, s]) => s.mode === 'OUTPUT'), resets: resets.splice(0) };
  },
  // The ADC with the voltages on its pins, and the DTC with the memory its transfers read and write.
  adcDtc(m, soc) {
    const a = soc.adc0, d = soc.dtc;
    let ram = 0; for (const b of m.readMemory(0x20000100, 0x1300)) ram = (Math.imul(ram, 31) + b) >>> 0;
    return { adc: [Array.from(a.r.subarray(0, 0x40)), a.scans, a.elcScans ?? 0, !!a.ev, a.channels(), a.continuous(), a.bits(), a.scanUs(), a.peek(0x20, 2), a.peek(0x21, 1), a.code(0), a.code(13), a.code(9)],
      dtc: [d.dtccr, d.dtcvbr, d.dtcadmod, d.dtcst, d.transfers, d.activations, d.enabled()], elc: soc.elc.links, ram };
  },
  // The DMAC with the memory its transfers move, and the RTC with its calendar (`trace.options` sets where it starts).
  dmacRtc(m, soc, { events }) {
    const d = soc.dmac, r = soc.rtc, ch = [];
    for (let n = 0; n < 8; n++) { const regs = []; for (let off = 0; off < 0x20; off += 4) regs.push(d.reg(n, off) >>> 0); ch.push([regs, d.active(n), d.delsr(n)]); }
    let ram = 0; for (const b of m.readMemory(0x20000800, 0x1000)) ram = (Math.imul(ram, 31) + b) >>> 0;
    return { dmac: [ch, d.dmast, d.transfers, events.map(e => d.listens(e) ? 1 : 0).join(''), Array.from(d.common.subarray(0, 16))],
      rtc: [{ ...r.f }, r.fields(), r.anchor, !!r.running, !!r.matched, !!r.tick, !!r.periodic, Array.from(r.b.subarray(0, 0x48)), [0, 2, 4, 6, 8, 0xa, 0xc, 0xe, 0x10].map(o => r.counter(o)), r.alarmMatch()], ram };
  },
  // The SCI channels 0 and 9 and the two RSPI channels: their registers and state, the pins and lines they drive, and
  // what they told the outside (`trace.spi`: the device on the SPI nets answers a byte XOR a key, or is absent).
  sciSpi(m, soc, trace, resets, told) {
    const scis = {}, spis = {};
    for (const ch of [0, 9]) { const s = soc.scis[ch]; scis[ch] = [Array.from(s.r.subarray(0, 0x14)), !!s.txBusy, s.txPending ?? null, !!s.txEvent, s.rdr, { ...s.stats }, s.lastRx ?? null, s.spiLog.length, s.spiLog.at(-1) ?? null, s.baud(), s.dataBits(), s.parity(), s.stopBits(), s.frameBits(), s.frameUs(), s.sync(), s.syncHz(), s.spiMode(), s.txEnabled(), s.rxEnabled(), s.output('TXD'), s.output('SCK'), s.output('RXD'), s.txPins(), s.rxPins(), s.rxConfig(), s.peek(5), s.peek(4), s.receiver.scanFrom, !!s.receiver.pending]; }
    for (const ch of [0, 1]) { const s = soc.rspis[ch]; spis[ch] = [Array.from(s.r.subarray(0, 0x24)), s.tx ?? null, s.rxBuf, s.frame ? (s.frame.held ? 'held' : 'run') : null, !!s.ssl, { ...s.stats }, s.log.length, s.log.at(-1) ?? null, s.bits(), s.hz(), s.enabled(), s.master(), s.config(), ['RSPCK', 'MOSI', 'SSL0', 'MISO', 'X'].map(r => s.output(r)), s.peek(3, 1), s.peek(0, 4), s.peek(4, 2), s.slaveSelected()]; }
    return { scis, spis, told: told.splice(0), pins: [...soc.pins].filter(([, s]) => s.mode === 'OUTPUT'), sig: [...soc.signals.lines].map(([name, l]) => [name, l.edges.length, l.edges.slice(-4), l.end, l.protocol]), channels: soc.signals.channels(), noise: { ...soc.signals.stats } };
  },
  // The two RIIC channels as masters of a device on the bus (`trace.i2c`) and as slaves of another board's master.
  iic(m, soc, trace, resets, told) {
    const iics = {};
    for (const ch of [0, 1]) { const i = soc.iics[ch]; iics[ch] = [Array.from(i.r.subarray(0, 0x14)), i.state, i.slaveState ?? null, i.tx ?? null, i.rx, !!i.shifting, !!i.addressPhase, !!i.reading, !!i.dummy, !!i.pendingStop, i.ops.length, i.txShift ?? null, i.txHold ?? null, !!i.outstanding, !!i.nacked, !!i.ev, !!i.condition, !!i.pumpEv, !!i.holdEv, i.lastOp, !!i.device, i.log.length, i.log.at(-1) ?? null, i.bitUs(), i.timeoutUs(), i.pins(), i.slaveAddressValue(), i.slaveListens(trace.i2c.own), i.slaveListens(0x30), i.slaveInfo(), i.slaveBusy(), i.slaveSettled(), i.peek(0x13), i.peek(9), i.output()]; }
    return { iics, told: told.splice(0) };
  },
  // The flash sequencer with the data flash it programs.
  faci(m, soc) {
    const f = soc.faci, st = soc.dataFlash, sum = bytes => { let s = 0; for (let i = 0; i < bytes.length; i++) s = (Math.imul(s, 31) + bytes[i]) >>> 0; return s; };
    return { faci: [f.fastat, f.faeint, f.frdyie, f.fsaddr, f.feaddr, f.errors, f.fentryr, f.fbccnt, f.fbcstat, f.fbcaddr, f.fcpsr, f.fpckar, f.fmeprot, f.fsuinitr, f.fcmdr, f.op ? f.op.until : null, !!f.seq, !!f.errLine, f.peek(0x80, 4), f.peek(0x10, 1), f.peek(0x81, 1), !!f.blankNoted, !!f.assignNoted, !!f.outsideNoted], store: [sum(st.bytes), sum(st.blank), !!st.changed] };
  },
  // The CAN module with its mailboxes, the frame on the bus and the virtual node (what it showed, what waits).
  can(m, soc) {
    const c = soc.can, mb = [], b = c.busy; let mem = 0;
    for (let j = 0; j < 32; j++) mb.push(c.mctlByte(j));
    for (const v of c.mem.subarray(0, 0x840)) mem = (Math.imul(mem, 31) + v) >>> 0;
    return { can: [c.mode, c.test, c.ctlr, c.eifr, c.ecsr, c.msmr, c.tcr, c.tsBase, c.canm, c.sleeping, c.idfm, c.hearsBus(), c.str(), c.search(), c.bitUs(), c.tsr(), c.stopped(), c.nextMailbox(), mb, mem, b ? [b.from, b.mailbox ?? null, b.frame, !!b.dropped] : null, c.peek(0x842, 2), c.peek(0x204, 4)],
      node: [c.node.output.length, c.node.output.at(-1) ?? null, c.node.queue.length, c.node.queue[0] ?? null, c.node.queue.at(-1) ?? null] };
  },
  // The USB module with the PC it is plugged into: every register as a debugger sees it, the device state, and the
  // PC's state, record, terminal, waiting bytes and endpoints.
  usb(m, soc) {
    const u = soc.usbfs, h = u.host; let regs = 0;
    for (let off = 0; off < 0x408; off += 2) regs = (Math.imul(regs, 31) + u.peek(off, 2)) >>> 0;
    return { usb: [regs, u.peek(0x40, 2), u.peek(0x60, 2), u.peek(0x22, 2), u.peek(0x2a, 2), u.peek(0x2e, 2), u.peek(0x46, 2), u.peek(0x4a, 2), u.peek(0x50, 2), u.peek(0x3, 1), u.peek(0x30, 4), u.dvsq],
      host: [h.state, [...h.events], [...h.output], h.queue.length, h.endpoints ? JSON.parse(JSON.stringify(h.endpoints)) : null] };
  },
};
/** Runs `ops` on a new chip of `Ra6e1` (on a bus of `RaBus`) and answers [[result, state digest], …]. */
export function replay({ Ra6e1, RaBus }, trace) {
  const warns = [], resets = [], m = new Machine({ bus: new RaBus() });
  // The PC's clock a trace starts at is given as local date and time (`hostLocal`: year, month, day, hour, minute,
  // second), so the RTC's calendar starts the same in every time zone.
  const options = { ...trace.options };
  if (options.hostLocal) { const [y, mon, d, h, min, s] = options.hostLocal; options.hostTime = new Date(y, mon - 1, d, h, min, s).getTime(); delete options.hostLocal; }
  // OFS0 of the trace (the watchdogs start by themselves from it).
  if (trace.ofs0 !== undefined) m.bus.optionDV.setUint32(0, trace.ofs0, true);
  // The voltages on the analog pins of the trace.
  const volts = { ...trace.volts };
  // What the serial models tell the outside, the line an RXD pin listens to (`ext:<pin>`), and the device on the SPI nets.
  const told = [];
  // The levels the circuit holds on input pins (op 'P'); a pin not named is left to the chip (null).
  const levels = {}, lows = [];
  const soc = new Ra6e1(m, { warn: w => warns.push(w), onReset: r => resets.push(r), analogIn: pin => volts[pin] ?? null, digitalIn: pin => levels[pin] ?? null, lowPower: message => lows.push(message),
    uartEvent: e => told.push(['uart', e.instance, e.direction, e.bytes, e.micros]), lineSources: pin => { const l = soc.signals.lines.get('ext:' + pin); return l ? [l] : []; },
    // The device on an I²C bus: it answers its address, acknowledges a number of writes and gives a counter back; a bare
    // one has no stop / restart / nack.
    i2cBus: (name, pins) => {
      const i2c = trace.i2c; told.push(['bus', name, pins]); if (!i2c || i2c.absent) return null;
      let written = 0, reads = 0;
      const device = { address: (a, read) => { told.push(['addr', a, read]); return a === i2c.address; }, write: b => { told.push(['w', b]); return written++ < (i2c.nackAfter ?? Infinity); }, read: () => { reads++; const v = (reads * 17 + 3) & 0xff; told.push(['r', v]); return v; } };
      if (!i2c.bare) Object.assign(device, { stop: () => told.push(['stop']), restart: () => told.push(['restart']), nack: () => told.push(['nack']) });
      return device;
    },
    spiTransfer: (name, pins, byte, cfg) => { told.push(['spi', name, pins, byte, { ...cfg, pins: undefined }]); return trace.spi?.absent ? null : (byte ^ (trace.spi?.key ?? 0)) & 0xff; } }, options);
  m.reset();
  return trace.ops.map(op => {
    let result;
    try {
      if (op[0] === 'w') { m.bus['write' + op[2] * 8](op[1] | 0, op[3]); result = 0; }
      else if (op[0] === 'r') result = m.bus['read' + op[2] * 8](op[1] | 0) >>> 0;
      else if (op[0] === 't') { m.cpu.cycles += op[1]; m.syncAll(); m._fireEvents(); result = m.cpu.cycles; }
      else if (op[0] === 'R') { m.reset(); result = 0; }
      // An event raised on the chip; a method of an AGT timer; an event given to the ELC alone.
      else if (op[0] === 'E') { soc.raiseEvent(op[1]); result = 0; }
      // The circuit's level on an input pin (null: none) and the chip looking at its inputs again; a watchdog's NMI
      // request (or the core taking the NMI); a reset the chip is asked for; what a pin's function drives.
      else if (op[0] === 'P') { if (op[2] == null) delete levels[op[1]]; else levels[op[1]] = op[2]; soc.inputsUpdated(); result = 0; }
      else if (op[0] === 'M') { if (op[1] > 1) m.nvic.clearPendingExc(2); else soc.nmi(op[1]); result = 0; } // 2: the core took the NMI
      else if (op[0] === 'Z') { soc.systemReset(op[1]); result = 0; }
      else if (op[0] === 'O') result = [soc.signalOf(op[1], op[2]), soc.peripheralOutput(op[1], op[2])];
      else if (op[0] === 'A') { const t = soc.agts[op[1]]; result = op[2] === 0 ? (t.plan(), 0) : op[2] === 2 ? (t.start(), 0) : op[2] === 3 ? (t.stop(), 0) : t.count(); }
      // The core sleeps in WFI (0) or WFE (1) and the machine asks for the next event: the low power mode begins. The
      // core leaves the wait for exception op[1].
      else if (op[0] === 'S') { m.cpu.sleeping = true; m.cpu.sleepWfe = !!op[1]; if (!op[1] && !soc.lpm.mode && !m._resetPending) soc.lpm.enter(); result = soc.lpm.mode; }
      else if (op[0] === 'W') { m.cpu.sleeping = false; soc.lpm.wake(op[1]); result = soc.lpm.mode; }
      // A voltage on a pin; an ELC trigger of the ADC or its start; an activation of the DTC.
      else if (op[0] === 'V') { volts[op[1]] = op[2]; result = 0; }
      else if (op[0] === 'X') { const a = soc.adc0; result = op[1] === 0 ? (a.elcTrigger('A'), 0) : op[1] === 1 ? (a.elcTrigger('B'), 0) : (a.start(), 0); }
      else if (op[0] === 'T') result = soc.dtc.activate(op[1]);
      // Frames from outside on the line an SCI channel's RXD pin listens to: in the channel's own format (op[4]) or the given one.
      else if (op[0] === 'U') { const port = soc.scis[op[1]], pin = port.rxPins()[0]; if (!pin) result = 'nopin'; else { const cfg = op[4] && port.baud() ? { baud: port.baud(), dataBits: port.frameBits(), parity: port.parity(), stopBits: port.stopBits() } : op[5], line = soc.signals.line('ext:' + pin); line.protocol = 'uart'; let at = Math.max(soc.nowUs(), line.end); for (let i = 0; i < op[2]; i++) at = soc.signals.uartFrame(line, at + op[6], (op[3] + 77 * i) & 511, cfg); result = at; } }
      // Another board's master on an RIIC channel as a slave: the address (write, read), a byte written, a byte read, a NACK, a stop, the state.
      else if (op[0] === 'I') { const p = soc.iics[op[1]]; result = op[2] === 0 ? (p.slaveListens(op[3]) ? p.slaveAddress(false) : 'deaf') : op[2] === 1 ? (p.slaveListens(op[3]) ? p.slaveAddress(true) : 'deaf') : op[2] === 2 ? p.slaveWrite(op[3]) : op[2] === 3 ? p.slaveRead() : op[2] === 4 ? (p.slaveNack(), 0) : op[2] === 5 ? (p.slaveStop(), 0) : [p.slaveBusy(), p.slaveSettled()]; }
      // The virtual CAN node sends a line typed in the serial monitor; a method of the CAN model.
      else if (op[0] === 'N') result = soc.can.node.send(op[1]);
      else if (op[0] === 'K') { const c = soc.can; result = op[1] === 0 ? (c.kick(), 0) : op[1] === 1 ? c.receive(op[2]) : c.peek(op[2], 1); }
      // Bytes typed in the serial monitor for the USB device.
      else if (op[0] === 'H') result = soc.usbfs.host.send(op[1]);
      // A method of the flash sequencer.
      else if (op[0] === 'F') { const f = soc.faci; result = op[1] === 0 ? f.busyUs() : op[1] === 1 ? (f.settle(), 0) : f.peek(0x80, 2); }
      // A method of the RTC, and a request on a DMAC channel (by itself, or as its software start).
      else if (op[0] === 'C') { const r = soc.rtc; result = op[1] === 0 ? (r.plan(), 0) : op[1] === 1 ? (r.stop(), 0) : (r.start(), 0); }
      else if (op[0] === 'Q') result = op[2] ? (soc.dmac.software(op[1]), 0) : soc.dmac.request(op[1]);
      // A method of a GPT timer, and of a watchdog.
      else if (op[0] === 'G') { const t = soc.gpts[op[1]]; result = op[2] === 0 ? (t.plan(), 0) : op[2] === 1 ? t.count() : op[2] === 3 ? (t.start(), 0) : op[2] === 4 ? (t.stop(), 0) : (t.setCount(op[3]), t.outputKey()); }
      else if (op[0] === 'D') { const d = soc[op[1]]; result = op[2] === 0 ? d.freeze() : op[2] === 1 ? (d.thaw(), 0) : (d.clockChanged(), 0); }
      else { soc.elc.event(op[1]); result = soc.elc.links; }
    } catch (e) { result = 'throw:' + (e?.constructor?.name ?? e) + ':' + (e?.address ?? e?.message); }
    // A requested reset is done as the run loop would.
    if (m._resetPending) { m.cpu.stop = 0; m._doReset(); }
    return JSON.parse(JSON.stringify([result, digest({ ...common(m, soc, warns), ...VIEWS[trace.view](m, soc, trace, resets, told, lows) })]));
  });
}
