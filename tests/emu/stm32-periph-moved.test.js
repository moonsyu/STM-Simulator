// The peripheral models that moved to Rust (feature 62 stage 5 ③; the system blocks, the timers, the ADC / DAC / DMA) give what the JavaScript models gave: the traces
// were recorded with the models of the version in the fixture's name, before the move.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { replay } from './periph-replay.mjs';
import { Stm32f446 } from '../../src/emu/stm32f446/soc.js';
import { Stm32f103 } from '../../src/emu/stm32f103/soc.js';

const dir = new URL('../fixtures/moved-emu/', import.meta.url);
for (const file of readdirSync(dir).filter(f => /^(periph|timer|analog)-.*\.json$/.test(f))) {
  const { traces } = JSON.parse(readFileSync(new URL(file, dir), 'utf8'));
  for (const [i, trace] of traces.entries()) {
    test(`${file} trace ${i + 1}: ${trace.ops.length} steps on the ${trace.family} give what the JavaScript models gave`, () => {
      const got = replay(trace.family === 'f103' ? Stm32f103 : Stm32f446, trace);
      for (const [n, step] of got.entries()) assert.deepEqual(step, trace.expected[n], `step ${n}: ${JSON.stringify(trace.ops[n])}`);
    });
  }
}
