// The CAN bus of a circuit on the emulator (feature 65): the chip asks its session whether CAN1 and CAN2 are on one bus
// (env.canLink) and tells it of every frame (env.canNode — the virtual node, which acknowledges when a transceiver is
// there). The controllers are driven through their registers, as a firmware's HAL does.
import test from 'node:test';
import assert from 'node:assert/strict';
import { Machine } from '../../src/emu/machine.js';
import { BusF103 } from '../../src/emu/bus.js';
import { Stm32f446 } from '../../src/emu/stm32f446/soc.js';
import { Stm32f103 } from '../../src/emu/stm32f103/soc.js';

const CAN1 = 0x40006400, CAN2 = 0x40006800, MCR = 0x00, MSR = 0x04, TSR = 0x08, RF0R = 0x0c, ESR = 0x18, BTR = 0x1c;
// 16 MHz / (2 × 16 tq) = 500 kbit/s, normal mode.
const TIMING = (12 << 16) | (1 << 20) | 1;

function chip(Soc, env, f103 = false) {
  const m = new Machine(f103 ? { bus: new BusF103() } : {}), soc = new Soc(m, env, {});
  m.reset();
  const w = (addr, v) => m.bus.write32(addr | 0, v >>> 0), r = addr => m.bus.read32(addr | 0) >>> 0;
  const run = cycles => { m.cpu.cycles += cycles; m.syncAll(); m._fireEvents(); };
  // RCC APB1ENR: CAN1 (bit 25), CAN2 (bit 26). The F103's RCC has APB1ENR at 0x1c, the F446's at 0x40.
  const rcc = f103 ? 0x40021000 + 0x1c : 0x40023800 + 0x40;
  w(rcc, r(rcc) | (1 << 25) | (f103 ? 0 : 1 << 26));
  // Init mode out of sleep, the bit timing, one filter that takes everything into FIFO 0, normal mode.
  const start = (base, bank) => {
    w(base + MCR, 0x1); run(1000); assert.equal(r(base + MSR) & 3, 1, 'init mode');
    w(base + BTR, TIMING);
    w(CAN1 + 0x200, r(CAN1 + 0x200) | 1); w(CAN1 + 0x20c, r(CAN1 + 0x20c) | (1 << bank)); w(CAN1 + 0x240 + 8 * bank, 0); w(CAN1 + 0x244 + 8 * bank, 0);
    w(CAN1 + 0x21c, r(CAN1 + 0x21c) | (1 << bank)); w(CAN1 + 0x200, r(CAN1 + 0x200) & ~1);
    w(base + MCR, 0x10); run(16000 * 5); assert.equal(r(base + MSR) & 3, 0, 'normal mode');
  };
  const send = (base, id, bytes) => { w(base + 0x184, bytes.length); w(base + 0x188, bytes.reduce((v, b, i) => v | (b << (8 * i)), 0)); w(base + 0x18c, 0); w(base + 0x180, (id << 21) | 1); run(16000 * 10); };
  return { m, soc, w, r, run, start, send };
}

test('F446: CAN1 → CAN2 only when the circuit joins them; the node hears and acknowledges; alone nobody does', () => {
  for (const [linked, node, wantRx, wantAck] of [[true, true, 1, true], [false, true, 0, true], [true, false, 1, true], [false, false, 0, false]]) {
    const heard = [];
    const c = chip(Stm32f446, { canLink: (a, b) => { assert.deepEqual([a, b], ['CAN1', 'CAN2']); return linked; }, canNode: (can, frame) => { heard.push([can.name, frame.stid, frame.dlc, frame.tdlr]); return node; } });
    c.start(CAN1, 0); c.start(CAN2, 14);
    c.send(CAN1, 0x123, [0x11, 0x22]);
    const label = `linked ${linked}, node ${node}`;
    assert.deepEqual(heard[0], ['CAN1', 0x123, 2, 0x2211], label);
    assert.equal(c.r(CAN2 + RF0R) & 3, wantRx, label + ': CAN2 FIFO 0');
    assert.equal(!!(c.r(CAN1 + TSR) & 2), wantAck, label + ': TXOK0');
    assert.equal((c.r(CAN1 + ESR) >> 4) & 7, wantAck ? 0 : 3, label + ': LEC (3 = ACK error)');
    assert.equal(c.r(CAN1 + RF0R) & 3, 0, 'the sender does not hear its own frame');
  }
});

test('F446 without the circuit hooks: as before (CAN1 and CAN2 always share the bus)', () => {
  const c = chip(Stm32f446, {});
  c.start(CAN1, 0); c.start(CAN2, 14);
  c.send(CAN1, 0x7ff, [1]);
  assert.equal(c.r(CAN2 + RF0R) & 3, 1); assert.equal(c.r(CAN1 + TSR) & 2, 2);
});

test('F103: its only controller is acknowledged by the node, or by nobody', () => {
  for (const node of [true, false]) {
    const heard = [];
    const c = chip(Stm32f103, { canNode: (can, frame) => { heard.push([can.name, frame.stid]); return node; } }, true);
    c.start(CAN1, 0);
    c.send(CAN1, 0x55, [9, 8, 7]);
    assert.deepEqual(heard[0], ['CAN1', 0x55]);
    assert.equal(!!(c.r(CAN1 + TSR) & 2), node, 'TXOK0');
  }
});
