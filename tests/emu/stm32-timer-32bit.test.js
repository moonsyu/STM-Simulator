// The 32-bit timers (TIM2, TIM5 on the F446) with a period, count or compare value that has its top bit set — the reset
// value of ARR, 0xFFFFFFFF, is one. The model took such a value as a negative number: the period had no length and,
// with the update interrupt on, working out the next update never ended (found in 1.63.26, fixed in 1.63.53).
import test from 'node:test';
import assert from 'node:assert/strict';
import { Machine } from '../../src/emu/machine.js';
import { Stm32f446 } from '../../src/emu/stm32f446/soc.js';

const TIM2 = 0x40000000, TIM3 = 0x40000400, RCC_APB1ENR = 0x40023840;
const CR1 = 0x00, DIER = 0x0c, SR = 0x10, EGR = 0x14, CNT = 0x24, PSC = 0x28, ARR = 0x2c, CCR1 = 0x34;
function chip() {
  const m = new Machine({}), soc = new Stm32f446(m, {});
  m.reset();
  m.bus.write32(RCC_APB1ENR, 0x3); // TIM2, TIM3
  const step = cycles => { m.cpu.cycles += cycles; m.syncAll(); m._fireEvents(); };
  return { m, soc, step, r: a => m.bus.read32(a) >>> 0, w: (a, v) => m.bus.write32(a, v >>> 0) };
}

test('TIM2 with ARR 0xFFFFFFFF and the update interrupt on counts up and does not hang', () => {
  const { soc, step, r, w } = chip(), t = soc.timers.TIM2;
  assert.equal(r(TIM2 + ARR), 0xffffffff, 'the reset value');
  assert.equal(t.arr, 4294967295, 'the period is the largest one, not -1');
  w(TIM2 + ARR, 0xffffffff); w(TIM2 + PSC, 0); w(TIM2 + DIER, 1); w(TIM2 + CR1, 1);
  assert.equal(t.arr, 4294967295);
  step(1000); const a = r(TIM2 + CNT); step(5000); const b = r(TIM2 + CNT);
  assert.ok(a > 0 && b > a, `the counter goes up: ${a}, ${b}`);
  assert.equal(r(TIM2 + SR) & 1, 0, 'no update yet: the period is 2^32 counts');
  // The counter near the top: the update comes when it wraps.
  w(TIM2 + CNT, 0xfffffff0); assert.equal(r(TIM2 + CNT) >>> 0 >= 0xfffffff0, true);
  step(soc.clock.tim1 ? 400 : 400);
  assert.equal(r(TIM2 + SR) & 1, 1, 'the update flag after the wrap');
  assert.ok(r(TIM2 + CNT) < 0x1000, 'counting from 0 again');
});

test('ARR, CNT and CCR with the top bit set keep their value; a byte written into ARR joins the rest of it', () => {
  const { m, soc, step, r, w } = chip(), t = soc.timers.TIM2;
  w(TIM2 + ARR, 0x80000000); assert.equal(r(TIM2 + ARR), 0x80000000); assert.equal(t.arr, 2147483648);
  w(TIM2 + CCR1, 0xc0000000); assert.equal(r(TIM2 + CCR1), 0xc0000000);
  w(TIM2 + CNT, 0x70000000); assert.equal(r(TIM2 + CNT), 0x70000000);
  w(TIM2 + ARR, 0xffffffff); w(TIM2 + CNT, 0x90000000); assert.equal(r(TIM2 + CNT), 0x90000000);
  // One byte of ARR: the other three stay 0xFF.
  m.bus.write8(TIM2 + ARR, 0x10); assert.equal(r(TIM2 + ARR), 0xffffff10); assert.equal(t.arr, 0xffffff10);
  w(TIM2 + DIER, 1); w(TIM2 + CR1, 1); step(2000);
  assert.ok(r(TIM2 + CNT) > 0x90000000, 'it runs');
  // A one-shot update by software still works with the largest period.
  w(TIM2 + EGR, 1); assert.equal(r(TIM2 + SR) & 1, 1); assert.ok(r(TIM2 + CNT) < 0x1000);
});

test('the 16-bit timers are as before: a value is cut to 16 bits', () => {
  const { soc, r, w } = chip();
  w(TIM3 + ARR, 0x12345678); assert.equal(r(TIM3 + ARR), 0x5678); assert.equal(soc.timers.TIM3.arr, 0x5678);
  w(TIM3 + CNT, 0xffff1234); assert.equal(r(TIM3 + CNT), 0x1234);
});
