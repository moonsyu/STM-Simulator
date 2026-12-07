// The RA6E1 peripheral models that moved to Rust (feature 62 stage 5 ③; the ELC and the AGT timers) give what the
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
