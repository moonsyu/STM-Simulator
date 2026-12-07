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
export const VIEWS = {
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
};
/** Runs `ops` on a new chip of `Ra6e1` (on a bus of `RaBus`) and answers [[result, state digest], …]. */
export function replay({ Ra6e1, RaBus }, trace) {
  const warns = [], resets = [], m = new Machine({ bus: new RaBus() });
  // OFS0 of the trace (the watchdogs start by themselves from it).
  if (trace.ofs0 !== undefined) m.bus.optionDV.setUint32(0, trace.ofs0, true);
  // The voltages on the analog pins of the trace.
  const volts = { ...trace.volts };
  const soc = new Ra6e1(m, { warn: w => warns.push(w), onReset: r => resets.push(r), analogIn: pin => volts[pin] ?? null }, trace.options ?? {});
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
      else if (op[0] === 'A') { const t = soc.agts[op[1]]; result = op[2] === 0 ? (t.plan(), 0) : t.count(); }
      // A voltage on a pin; an ELC trigger of the ADC or its start; an activation of the DTC.
      else if (op[0] === 'V') { volts[op[1]] = op[2]; result = 0; }
      else if (op[0] === 'X') { const a = soc.adc0; result = op[1] === 0 ? (a.elcTrigger('A'), 0) : op[1] === 1 ? (a.elcTrigger('B'), 0) : (a.start(), 0); }
      else if (op[0] === 'T') result = soc.dtc.activate(op[1]);
      // A method of the RTC, and a request on a DMAC channel (by itself, or as its software start).
      else if (op[0] === 'C') { const r = soc.rtc; result = op[1] === 0 ? (r.plan(), 0) : op[1] === 1 ? (r.stop(), 0) : (r.start(), 0); }
      else if (op[0] === 'Q') result = op[2] ? (soc.dmac.software(op[1]), 0) : soc.dmac.request(op[1]);
      // A method of a GPT timer, and of a watchdog.
      else if (op[0] === 'G') { const t = soc.gpts[op[1]]; result = op[2] === 0 ? (t.plan(), 0) : op[2] === 1 ? t.count() : (t.setCount(op[3]), t.outputKey()); }
      else if (op[0] === 'D') { const d = soc[op[1]]; result = op[2] === 0 ? d.freeze() : op[2] === 1 ? (d.thaw(), 0) : (d.clockChanged(), 0); }
      else { soc.elc.event(op[1]); result = soc.elc.links; }
    } catch (e) { result = 'throw:' + (e?.constructor?.name ?? e) + ':' + (e?.address ?? e?.message); }
    // A requested reset is done as the run loop would.
    if (m._resetPending) { m.cpu.stop = 0; m._doReset(); }
    return JSON.parse(JSON.stringify([result, digest({ ...common(m, soc, warns), ...VIEWS[trace.view](m, soc, trace, resets) })]));
  });
}
