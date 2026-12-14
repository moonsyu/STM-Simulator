// A counter above its period (CNT written above ARR, or ARR brought down below CNT). Counting up, the hardware goes on
// to the top of the counter's width and wraps to 0 with no update event; the model used to pin the counter at the
// period (and read ARR+1 with a large period). Fixed in 1.63.54.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Machine } from '../../src/emu/machine.js';
import { Stm32f446 } from '../../src/emu/stm32f446/soc.js';

const TIM2 = 0x40000000, TIM3 = 0x40000400, RCC_APB1ENR = 0x40023840;
const CR1 = 0x00, DIER = 0x0c, SR = 0x10, CNT = 0x24, PSC = 0x28, ARR = 0x2c;
function chip() {
  const m = new Machine({}), soc = new Stm32f446(m, {});
  m.reset();
  m.bus.write32(RCC_APB1ENR, 0x3); // TIM2, TIM3
  const step = cycles => { m.cpu.cycles += cycles; m.syncAll(); m._fireEvents(); };
  return { m, soc, step, r: a => m.bus.read32(a) >>> 0, w: (a, v) => m.bus.write32(a, v >>> 0) };
}
// Steps until `done()` or the budget runs out; returns whether it was reached.
function until(step, done, budget = 400) {
  for (let i = 0; i < budget; i++) { if (done()) return true; step(50); }
  return done();
}

test('a 16-bit counter written above ARR reads back, runs to 0xFFFF and wraps to 0 without an update', () => {
  const { step, r, w } = chip();
  w(TIM3 + ARR, 100); w(TIM3 + PSC, 0); w(TIM3 + DIER, 1);
  w(TIM3 + CNT, 0xff00); assert.equal(r(TIM3 + CNT), 0xff00, 'stopped: the value written');
  w(TIM3 + SR, 0); w(TIM3 + CR1, 1);
  step(20); const a = r(TIM3 + CNT);
  assert.ok(a > 0xff00 && a <= 0xffff, `it goes on up from the value written: ${a.toString(16)}`);
  assert.equal(r(TIM3 + SR) & 1, 0);
  assert.ok(until(step, () => r(TIM3 + CNT) <= 100), 'it comes round to the period');
  assert.equal(r(TIM3 + SR) & 1, 0, 'the wrap at the top of the width is not an update event');
  assert.ok(until(step, () => r(TIM3 + SR) & 1), 'the update comes at ARR, as usual from here');
  assert.ok(r(TIM3 + CNT) <= 100);
});

test('ARR brought down below a running counter: the counter is not thrown back to 0', () => {
  const { step, r, w } = chip();
  w(TIM3 + ARR, 0xffff); w(TIM3 + PSC, 0); w(TIM3 + CNT, 0xf000); w(TIM3 + CR1, 1);
  step(10); w(TIM3 + SR, 0); w(TIM3 + ARR, 0x100);
  const a = r(TIM3 + CNT); assert.ok(a >= 0xf000, `still where it was: ${a.toString(16)}`);
  assert.ok(until(step, () => r(TIM3 + CNT) <= 0x100, 4000), 'round the top to the new period');
  assert.equal(r(TIM3 + SR) & 1, 0);
});

test('a 32-bit counter above a large ARR reads the value written, not ARR+1', () => {
  const { step, r, w } = chip();
  w(TIM2 + ARR, 0x80000000); w(TIM2 + PSC, 0);
  w(TIM2 + CNT, 0xfffffff0); assert.equal(r(TIM2 + CNT), 0xfffffff0);
  w(TIM2 + SR, 0); w(TIM2 + CR1, 1);
  assert.ok(until(step, () => r(TIM2 + CNT) < 0x10000), 'wraps to 0 at 2^32');
  assert.equal(r(TIM2 + SR) & 1, 0);
});

test('counting down from above ARR comes down to 0 and then reloads with an update', () => {
  const { step, r, w } = chip();
  w(TIM3 + ARR, 100); w(TIM3 + PSC, 0); w(TIM3 + CR1, 0x10);
  w(TIM3 + CNT, 300); assert.equal(r(TIM3 + CNT), 300);
  w(TIM3 + SR, 0); w(TIM3 + CR1, 0x11);
  step(4); const a = r(TIM3 + CNT); assert.ok(a < 300 && a > 100, `down from the value written: ${a}`);
  assert.equal(r(TIM3 + SR) & 1, 0);
  assert.ok(until(step, () => r(TIM3 + SR) & 1), 'the update at the underflow');
  assert.ok(r(TIM3 + CNT) <= 100);
});
