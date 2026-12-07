// The RA6E1 peripheral models that moved to Rust (feature 62 stage 5 ③; the ELC, the AGT and GPT timers, the watchdogs, the ADC, the DTC) give what the
// JavaScript models gave: the traces were recorded with the models of the version in the fixture's name.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { replay } from './ra-replay.mjs';
import { Machine } from '../../src/emu/machine.js';
import { Ra6e1, RaBus } from '../../src/emu/ra6e1/soc.js';

// The faces keep what the chip, the low power model and the session read from a model.
test('the faces of the moved RA6E1 models keep the members other code reads', () => {
  const m = new Machine({ bus: new RaBus() }), soc = new Ra6e1(m, {}, {});
  m.reset();
  const elc = soc.elc;
  assert.deepEqual([elc.name, elc.size, elc.enabled(), elc.listens(0x40), elc.links, elc.elcr, elc.elsegr, elc.elsr.length], ['ELC', 0x80, false, false, 0, 0, [0, 0], 23]);
  const agt = Object.values(soc.agts)[0];
  assert.deepEqual([agt.name, agt.size, agt.running, agt.b.length, agt.b[9], agt.reload, agt.counter, agt.count(), agt.period(), agt.underflows, agt.ev, agt.hz()], ['AGT' + agt.channel, 0x100, false, 16, 0, 0xffff, 0xffff, 0xffff, 0x10000, 0, null, soc.clock.pclkb]);
  assert.equal(typeof agt.plan, 'function');
  // The ports read what a GPT drives on its pins; the low power model stops the timers and the watchdogs.
  const gpt = Object.values(soc.gpts)[0];
  assert.deepEqual([gpt.name, gpt.running, gpt.r.length, gpt.reg(0x64), gpt.ccr(0), gpt.count(), gpt.period(), gpt.overflows, gpt.ev, gpt.output('GTIOCA'), gpt.outputKey(), gpt.oneShot(), gpt.buffered()], ['GPT' + gpt.channel, false, 0x40, gpt.max, gpt.max, 0, gpt.max + 1, 0, null, null, '[null,null]', false, false]);
  for (const name of ['start', 'stop', 'halt', 'setCount', 'plan', 'transfer']) assert.equal(typeof gpt[name], 'function', name);
  const wdt = soc.wdt;
  assert.deepEqual([wdt.name, wdt.kind, soc.iwdt.kind, wdt.running, wdt.cstpr, wdt.cr, wdt.rcr, wdt.flags, wdt.auto, wdt.armed, wdt.frozen, wdt.counter(), wdt.timeout(), wdt.freeze(), wdt.ev], ['WDT', 'WDT', 'IWDT', false, 0x80, 0x33f3, 0x80, 0, false, false, false, 0, 16384, false, null]);
  for (const name of ['thaw', 'restart', 'clockChanged', 'refresh', 'hz']) assert.equal(typeof wdt[name], 'function', name);
  // The ELC triggers the ADC; the ICU hands an event to the DTC.
  const adc = soc.adc0;
  assert.deepEqual([adc.name, adc.size, adc.r.length, adc.get(0), adc.channels(), adc.continuous(), adc.bits(), adc.code(0), adc.scanUs(), adc.scans, adc.elcScans, adc.ev, adc.peek(0x1c, 2), adc.elcTrigger('A')], ['ADC0', 0x200, 0x100, 0, [], false, 12, 0, 1, 0, undefined, null, 0, undefined]);
  const dtc = soc.dtc;
  assert.deepEqual([dtc.name, dtc.enabled(), dtc.dtccr, dtc.dtcvbr, dtc.dtcadmod, dtc.dtcst, dtc.transfers, dtc.activations, dtc.activate(0)], ['DTC', false, 0x08, 0, 0, 0, 0, 0, { cpu: true, clearDtce: false }]);
});

const dir = new URL('../fixtures/moved-emu/', import.meta.url);
for (const file of readdirSync(dir).filter(f => /^ra-.*\.json$/.test(f))) {
  const { traces } = JSON.parse(readFileSync(new URL(file, dir), 'utf8'));
  for (const [i, trace] of traces.entries()) {
    test(`${file} trace ${i + 1}: ${trace.ops.length} steps give what the JavaScript models gave`, () => {
      const got = replay({ Ra6e1, RaBus }, trace);
      for (const [n, step] of got.entries()) assert.deepEqual(step, trace.expected[n], `step ${n}: ${JSON.stringify(trace.ops[n])}`);
    });
  }
}
