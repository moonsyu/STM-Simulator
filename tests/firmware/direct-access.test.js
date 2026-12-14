// Feature 62 stage 5 ③ (1.63.57): the core reads and writes the registers of the peripheral models on the Rust side
// without going through the JavaScript bus (bus.attach). Every firmware fixture of the three boards runs twice — with
// that, and with every access through the JavaScript bus as before — and must print, send and drive the same, and
// stand at the same place when the time is up.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { FirmwareSession } from '../../src/firmware-session.js';
import { directAccess } from '../../src/emu/bus.js';

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../fixtures');
const DIRS = ['firmware', 'firmware-f103', 'firmware-ra6e1'];
const digest = bytes => { let h = 0; for (let i = 0; i < bytes.length; i++) h = (Math.imul(h, 31) + bytes[i]) >>> 0; return h; };

function run(dir, name, direct, ms) {
  directAccess.on = direct;
  try {
    const project = JSON.parse(fs.readFileSync(path.join(ROOT, dir, name + '.json'), 'utf8')), elf = new Uint8Array(fs.readFileSync(path.join(ROOT, dir, name + '.elf')));
    const log = { print: [], uart: [], trace: [] };
    const session = new FirmwareSession(project, { elf, print: t => log.print.push(t), uart: e => log.uart.push(e), trace: e => log.trace.push(e) });
    // A tick may stop short of its time under its wall-clock budget (after a whole chunk): it is asked again until the
    // simulated clock is there, so both runs end at the same time whatever the load of the PC.
    // A program that ends in a fault stops the session with an error: what it says is compared too.
    let stopped = null;
    const live = () => !session.runtime.finished && !session.runtime.debug.paused;
    try { for (let t = 5; t <= ms && live(); t += 5) for (let guard = 0; guard < 10000 && live() && session.now < t * 1000 - 1; guard++) session.tick(t); } catch (e) { stopped = String(e?.message ?? e); }
    const m = session.machine, soc = session.soc, ram = m.bus.sram;
    return {
      log, stopped, cycles: m.cpu.cycles, instructions: m.cpu.instructions, registers: m.registers(), now: session.now, ram: digest(ram),
      pins: [...soc.pins].sort(([a], [b]) => (a < b ? -1 : 1)), pending: Array.from(m.nvic.pending), next: soc.scheduler.next(), events: soc.scheduler.size,
      lines: [...soc.signals.lines].map(([id, line]) => [id, line.edges.length, line.edges.at(-1) ?? null]), fault: m.describeFault(),
    };
  } finally { directAccess.on = true; }
}

for (const dir of DIRS) {
  const names = fs.readdirSync(path.join(ROOT, dir)).filter(f => f.endsWith('.elf')).map(f => f.slice(0, -4)).filter(name => fs.existsSync(path.join(ROOT, dir, name + '.json')));
  test(`${dir}: ${names.length} programs run the same with the core reaching the models directly and through the JavaScript bus`, { timeout: 600000 }, () => {
    assert.ok(names.length >= 10, 'the fixtures are there');
    for (const name of names) {
      const direct = run(dir, name, true, 250), through = run(dir, name, false, 250);
      assert.ok(direct.cycles > 1000, `${name} ran`);
      assert.deepEqual(JSON.parse(JSON.stringify(direct)), JSON.parse(JSON.stringify(through)), name);
    }
  });
}

test('with direct access off no model is told to the Rust side; a missing peripheral is a bus fault either way', async () => {
  const { Machine } = await import('../../src/emu/machine.js'), { Stm32f446 } = await import('../../src/emu/stm32f446/soc.js');
  for (const direct of [true, false]) {
    directAccess.on = direct;
    try {
      const m = new Machine(); new Stm32f446(m, {}, {}); m.reset();
      assert.equal((m.bus._attached ?? []).length > 0, direct);
      // … and the slices of a run are on the Rust side only then (1.63.59): with it off the loop is the JavaScript one.
      assert.equal(m._slicesOnRustSide(), direct);
      // ldr r1, [r0] at an address the chip has nothing at (SAI1): the core takes a bus fault.
      m.bus.write16(0x20000100, 0x6801); m.bus.write16(0x20000102, 0xe7fe); m.cpu.pc = 0x20000100; m.cpu.r[0] = 0x40015800;
      m.run(64);
      assert.match(m.describeFault(), /0x40015800.*SAI1/, 'direct ' + direct);
      // An unclocked block reads 0 and keeps nothing; a clocked one keeps the write (GPIOA ODR).
      const n = new Machine(); new Stm32f446(n, {}, {}); n.reset();
      n.bus.write16(0x20000100, 0x6001); n.bus.write16(0x20000102, 0x6802); n.bus.write16(0x20000104, 0xe7fe); // str r1,[r0]; ldr r2,[r0]; b .
      n.cpu.pc = 0x20000100; n.cpu.r[0] = 0x40020014; n.cpu.r[1] = 0x55aa; n.run(8);
      assert.equal(n.cpu.r[2], 0, 'unclocked, direct ' + direct);
      n.bus.write32(0x40023830, 1); n.cpu.pc = 0x20000100; n.cpu.r[2] = 7; n.run(8);
      assert.equal(n.cpu.r[2], 0x55aa, 'clocked, direct ' + direct);
    } finally { directAccess.on = true; }
  }
});

// 1.63.59: the slices of machine.run on the Rust side (cpu.runSlices) and here give the same run.
test('the slices of a run on the Rust side stop where the JavaScript loop stops: an event of the machine, the budget, SysTick', async () => {
  const { Machine } = await import('../../src/emu/machine.js'), { Stm32f446 } = await import('../../src/emu/stm32f446/soc.js');
  const run = rustSlices => {
    const m = new Machine(); new Stm32f446(m, {}, {}); m.reset(); m.rustSlices = rustSlices;
    assert.equal(m._slicesOnRustSide(), rustSlices);
    // adds r1, #1; b . - 2, with SysTick every 1000 cycles (its handler is not there: the count of pended ticks is read).
    m.bus.write16(0x20000100, 0x3101); m.bus.write16(0x20000102, 0xe7fd); m.cpu.pc = 0x20000100;
    m.bus.write32(0xe000e014 | 0, 999); m.bus.write32(0xe000e010 | 0, 5);
    const seen = [];
    // An event scheduled before the run, one scheduled from inside it, and one in the same slice as the first.
    m.schedule(150, () => { seen.push(['a', m.cpu.cycles, m.cpu.r[1]]); m.schedule(37, () => seen.push(['c', m.cpu.cycles, m.cpu.r[1]])); });
    m.schedule(160, () => seen.push(['b', m.cpu.cycles, m.cpu.r[1]]));
    const first = m.run(5000), mid = [first.reason, m.cpu.cycles, m.cpu.r[1], m.bus.read32(0xe000e018 | 0) >>> 0, m.scs.cyccnt];
    const second = m.run(12345);
    return { seen, mid, end: [second.reason, m.cpu.cycles, m.cpu.instructions, m.cpu.r[1], m.bus.read32(0xe000e018 | 0) >>> 0, (m.bus.read32(0xe000e010 | 0) >>> 16) & 1] };
  };
  const here = run(false), there = run(true);
  assert.equal(here.seen.length, 3); assert.ok(here.seen[0][1] >= 150 && here.seen[0][1] < 150 + 64, 'the event is fired within its slice');
  assert.deepEqual(there, here);
});
