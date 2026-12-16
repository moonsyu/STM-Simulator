// The transmit mailboxes and the sleep mode of the bxCAN model (RM0390 30.7, 30.4.3, 30.9.2): which mailbox is free
// (TSR CODE / LOW), one frame on the bus at a time in the order the hardware takes them, the abort, the write protected
// registers of a filled mailbox, and what entering the sleep mode and a frame that wakes are told by.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Machine } from '../../src/emu/machine.js';
import { Stm32f446 } from '../../src/emu/stm32f446/soc.js';

const CAN1 = 0x40006400, CAN2 = 0x40006800, MCR = 0x00, MSR = 0x04, TSR = 0x08, RF0R = 0x0c, IER = 0x14, BTR = 0x1c;
const TIMING = (12 << 16) | (1 << 20) | 1; // 500 kbit/s at 16 MHz

function chip(acknowledge = () => true) {
  const heard = [], m = new Machine({}), soc = new Stm32f446(m, { canLink: () => true, canNode: (can, frame) => { heard.push(frame.ide ? (frame.stid << 18 | frame.exid) : frame.stid); return acknowledge(); } }, {});
  m.reset();
  const w = (addr, v) => m.bus.write32(addr | 0, v >>> 0), r = addr => m.bus.read32(addr | 0) >>> 0;
  const run = us => { for (let i = 0; i < us; i += 10) { m.cpu.cycles += 160; m.syncAll(); m._fireEvents(); } };
  const rcc = 0x40023840; w(rcc, r(rcc) | (3 << 25));
  const start = (base, bank, mcr = 0x10) => {
    w(base + MCR, 1); run(20); w(base + BTR, TIMING);
    w(CAN1 + 0x200, r(CAN1 + 0x200) | 1); w(CAN1 + 0x20c, r(CAN1 + 0x20c) | (1 << bank)); w(CAN1 + 0x240 + 8 * bank, 0); w(CAN1 + 0x244 + 8 * bank, 0);
    w(CAN1 + 0x21c, r(CAN1 + 0x21c) | (1 << bank)); w(CAN1 + 0x200, r(CAN1 + 0x200) & ~1);
    w(base + MCR, mcr); run(100); assert.equal(r(base + MSR) & 3, 0, 'normal mode');
  };
  const fill = (mb, id) => { const at = CAN1 + 0x180 + 16 * mb; w(at + 4, 1); w(at + 8, mb); w(at, (id << 21) | 1); };
  return { w, r, run, start, fill, heard };
}
const code = tsr => (tsr >>> 24) & 3, free = tsr => (tsr >>> 26) & 7, low = tsr => tsr >>> 29;

test('CODE is the next free mailbox, then the one of the lowest priority; LOW tells it among several', () => {
  const c = chip(); c.start(CAN1, 0);
  assert.deepEqual([code(c.r(CAN1 + TSR)), free(c.r(CAN1 + TSR)), low(c.r(CAN1 + TSR))], [0, 7, 0]);
  c.fill(0, 0x300); assert.deepEqual([code(c.r(CAN1 + TSR)), free(c.r(CAN1 + TSR)), low(c.r(CAN1 + TSR))], [1, 6, 0]);
  c.fill(1, 0x200); assert.deepEqual([code(c.r(CAN1 + TSR)), free(c.r(CAN1 + TSR)), low(c.r(CAN1 + TSR))], [2, 4, 1]);
  c.fill(2, 0x400); assert.deepEqual([code(c.r(CAN1 + TSR)), free(c.r(CAN1 + TSR)), low(c.r(CAN1 + TSR))], [2, 0, 4]);
  c.run(1000); assert.deepEqual([code(c.r(CAN1 + TSR)), free(c.r(CAN1 + TSR)), low(c.r(CAN1 + TSR))], [0, 7, 0]);
});
test('one frame at a time: by the identifier, or in the order of the requests (TXFP)', () => {
  for (const [mcr, order] of [[0x10, [0x300, 0x100, 0x200]], [0x14, [0x300, 0x200, 0x100]]]) {
    const c = chip(); c.start(CAN1, 0, mcr);
    c.fill(0, 0x300); c.fill(1, 0x200); c.fill(2, 0x100);
    c.run(150); assert.deepEqual(c.heard, [0x300], 'a frame of one byte takes 110 µs'); c.run(1000); assert.deepEqual(c.heard, order);
  }
});
test('a filled mailbox is write protected; an abort empties one that waits, and ends the retries of one on the bus', () => {
  const c = chip(() => false); c.start(CAN2, 14); c.w(CAN2 + MCR, 2); c.run(20); // CAN2 asleep: nobody acknowledges
  c.start(CAN1, 0, 0); c.fill(0, 0x10); c.fill(1, 0x20);
  c.w(CAN1 + 0x190, 0); c.w(CAN1 + 0x198, 0xff); assert.equal(c.r(CAN1 + 0x190), (0x20 << 21) | 1 | 0); assert.equal(c.r(CAN1 + 0x198), 1);
  c.run(500); assert.ok(c.heard.length > 3 && c.heard.every(id => id === 0x10), 'sent again, the higher priority first');
  c.w(CAN1 + TSR, 0x8000); assert.equal((c.r(CAN1 + TSR) >>> 8) & 0xf, 1, 'RQCP1 without TXOK1'); assert.equal(free(c.r(CAN1 + TSR)), 6);
  c.w(CAN1 + TSR, 0x80); assert.equal(free(c.r(CAN1 + TSR)), 6, 'the frame on the bus is finished first');
  c.run(200); const n = c.heard.length; assert.equal(free(c.r(CAN1 + TSR)), 7); c.run(1000); assert.equal(c.heard.length, n, 'no more retries');
});
test('a request before the normal mode waits for it', () => {
  const c = chip(); c.start(CAN1, 0); c.w(CAN1 + MCR, 0x11); c.run(20); c.fill(0, 0x55); c.run(1000); assert.deepEqual(c.heard, []); assert.equal(free(c.r(CAN1 + TSR)), 6);
  c.w(CAN1 + MCR, 0x10); c.run(1000); assert.deepEqual(c.heard, [0x55]); assert.equal(free(c.r(CAN1 + TSR)), 7);
});
test('entering the sleep mode sets SLAKI; a frame sets WKUI, wakes with AWUM and is not taken', () => {
  for (const awum of [0, 0x20]) {
    const c = chip(); c.start(CAN1, 0); c.start(CAN2, 14, 0x10 | awum); c.w(CAN2 + IER, 0x30000);
    c.w(CAN2 + MCR, 0x12 | awum); c.run(60); assert.equal(c.r(CAN2 + MSR) & 0x1a, 0x12, 'SLAK and SLAKI'); c.w(CAN2 + MSR, 0x10); assert.equal(c.r(CAN2 + MSR) & 0x10, 0);
    c.fill(0, 0x77); c.run(300); assert.equal(c.r(CAN2 + MSR) & 8, 8, 'WKUI'); assert.equal(c.r(CAN2 + MSR) & 2, awum ? 0 : 2); assert.equal(c.r(CAN2 + RF0R) & 3, 0);
    c.w(CAN2 + MSR, 8); assert.equal(c.r(CAN2 + MSR) & 8, 0); c.fill(0, 0x78); c.run(300); assert.equal(c.r(CAN2 + RF0R) & 3, awum ? 1 : 0);
  }
});
