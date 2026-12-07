// The signal lines, noise, decoders and UART receiver that moved to Rust (feature 62 stage 5 ③) give what the
// JavaScript ones gave: the traces were recorded with the module of the version in the fixture's name.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { replaySignals } from './signals-replay.mjs';
import * as signals from '../../src/emu/stm32f446/signals.js';

const dir = new URL('../fixtures/moved-emu/', import.meta.url);
for (const file of readdirSync(dir).filter(f => /^signals-.*\.json$/.test(f))) {
  const { traces } = JSON.parse(readFileSync(new URL(file, dir), 'utf8'));
  for (const [i, trace] of traces.entries()) {
    test(`${file} trace ${i + 1}: ${trace.ops.length} steps give what the JavaScript signals gave`, () => {
      const got = JSON.parse(JSON.stringify(replaySignals(signals, trace.ops)));
      for (const [n, step] of got.entries()) assert.deepEqual(step, trace.expected[n], `step ${n}: ${JSON.stringify(trace.ops[n]).slice(0, 200)}`);
    });
  }
}

test('a line stands alone and keeps the fields other code hangs on it', () => {
  const line = new signals.Line('x');
  line.push(10, 0); line.push(20, 1);
  assert.deepEqual(line.edges, [[10, 0], [20, 1]]);
  assert.deepEqual([line.name, line.idle, line.limit, line.end, line.dropped, line.protocol], ['x', 1, 50000, 0, 0, null]);
  line.rx = 'PA3'; line.protocol = 'uart'; line.end = 25;
  assert.deepEqual([line.rx, line.protocol, line.end, line.levelAt(15), line.nextEdgeAfter(10)], ['PA3', 'uart', 25, 0, [20, 1]]);
  line.edges = line.edges.filter(e => e[0] <= 10);
  assert.deepEqual(line.samples(), [[0, 1], [10, 0]]);
});
