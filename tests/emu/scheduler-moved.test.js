// The scheduler and the time base of the chips moved to Rust (rust/stm-core/src/emu/timecore.rs, feature 62 stage
// 5 ③): the traces were recorded with the JavaScript scheduler of 1.63.35.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { replay } from './scheduler-replay.mjs';
import { Scheduler } from '../../src/emu/stm32f446/core.js';
import { Machine } from '../../src/emu/machine.js';
import { Stm32f446 } from '../../src/emu/stm32f446/soc.js';

const { traces } = JSON.parse(readFileSync(new URL('../fixtures/moved-emu/sched-1.63.35.json', import.meta.url), 'utf8'));
for (const [i, trace] of traces.entries()) {
  test(`scheduler trace ${i + 1}: ${trace.ops.length} steps give what the JavaScript scheduler gave`, () => {
    const got = replay(Scheduler, trace.ops);
    for (const [n, step] of got.entries()) assert.deepEqual(step, trace.expected[n], `step ${n}: ${JSON.stringify(trace.ops[n])}`);
  });
}

test('the time base turns cycles into microseconds across a clock change and a reset', () => {
  const s = new Scheduler(16e6);
  assert.deepEqual([s.segment, s.offset, s.now(16000), s.nowUs(16000)], [{ cycle: 0, us: 0, hz: 16e6 }, 0, 16000, 1000]);
  s.segment = { cycle: 16000, us: 1000, hz: 8e6 };
  assert.deepEqual([s.nowUs(24000), s.cycleAtUs(1500), s.cycleForUs(1500), s.cycleForUs(1500.01)], [2000, 20000, 20000, 20001]);
  s.offset = 24000;
  assert.deepEqual([s.now(25000), s.offset, s.now(100), s.offset], [1000, 24000, 100, 0]);
});

test('a chip reads and sets its time base through the scheduler', () => {
  const m = new Machine(), soc = new Stm32f446(m, {}, {});
  m.reset();
  assert.deepEqual([soc.segment, soc.cycleOffset, soc.now(), soc.nowUs()], [{ cycle: 0, us: 0, hz: 16e6 }, 0, 0, 0]);
  m.cpu.cycles = 32000;
  assert.deepEqual([soc.now(), soc.nowUs(), soc.cycleAtUs(1000)], [32000, 2000, 16000]);
  const fired = [];
  const event = soc.atUs(2500.5, at => fired.push(at)), gone = soc.after(100, () => fired.push('gone'));
  gone.cancel();
  assert.deepEqual([event.at, soc.scheduler.size, soc.scheduler.next()], [40008, 2, 40008]);
  m.cpu.cycles = 50000; soc.sync();
  assert.deepEqual([fired, soc.scheduler.size], [[40008], 0]);
});
