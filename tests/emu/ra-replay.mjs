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
};
/** Runs `ops` on a new chip of `Ra6e1` (on a bus of `RaBus`) and answers [[result, state digest], …]. */
export function replay({ Ra6e1, RaBus }, trace) {
  const warns = [], resets = [], m = new Machine({ bus: new RaBus() });
  // OFS0 of the trace (the watchdogs start by themselves from it).
  if (trace.ofs0 !== undefined) m.bus.optionDV.setUint32(0, trace.ofs0, true);
  const soc = new Ra6e1(m, { warn: w => warns.push(w), onReset: r => resets.push(r) }, trace.options ?? {});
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
