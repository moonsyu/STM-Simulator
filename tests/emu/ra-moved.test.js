// The RA6E1 peripheral models that moved to Rust (feature 62 stage 5 ③; the ELC, the AGT and GPT timers, the watchdogs, the ADC, the DTC, the DMAC, the RTC, the SCI, the RSPI, the RIIC, the flash sequencer, the CAN, the USBFS with its PC) give what the
// JavaScript models gave: the traces were recorded with the models of the version in the fixture's name.
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { replay } from './ra-replay.mjs';
import { Machine } from '../../src/emu/machine.js';
import { Ra6e1, RaBus } from '../../src/emu/ra6e1/soc.js';

// The faces keep what the chip, the low power model and the session read from a model.
test('the faces of the moved RA6E1 models keep the members other code reads', () => {
  const m = new Machine({ bus: new RaBus() }), soc = new Ra6e1(m, {}, { rtcStart: 'SIMULATION' });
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
  // The chip gives an event to the DMAC; the low power model and the interpreter's adapter read and set the RTC.
  const dmac = soc.dmac;
  assert.deepEqual([dmac.name, dmac.size, dmac.listens(0x20), dmac.active(0), dmac.reg(0, 0x10, 2), dmac.delsr(0), dmac.dmast, dmac.transfers, dmac.common.length, typeof dmac.request, typeof dmac.software], ['DMAC', 0x300, false, false, 0, 0, 0, 0, 0x100, 'function', 'function']);
  const rtc = soc.rtc;
  assert.deepEqual([rtc.name, rtc.running, rtc.b.length, rtc.b[0x24], rtc.f, rtc.fields(), rtc.anchor, rtc.matched, rtc.tick, rtc.periodic, rtc.counter(0x0e), rtc.alarmMatch(), rtc.now()], ['RTC', true, 0x100, 0x41, { y: 2000, mon: 1, day: 1, h: 0, m: 0, s: 0, wd: 6 }, { y: 2000, mon: 1, day: 1, h: 0, m: 0, s: 0, wd: 6 }, 0, false, null, null, 0, false, 0]);
  rtc.matched = true; assert.equal(rtc.matched, true); rtc.matched = false;
  for (const name of ['start', 'stop', 'plan', 'setField', 'clockChanged']) assert.equal(typeof rtc[name], 'function', name);
  // The session's UART parts and links between boards read a SCI channel; the ports ask both what they drive.
  const sci = soc.scis[9];
  assert.deepEqual([sci.name, sci.r.length, sci.r[4], sci.txEnabled(), sci.rxEnabled(), sci.dataBits(), sci.parity(), sci.stopBits(), sci.frameBits(), sci.sync(), sci.spiMode(), sci.output('TXD'), sci.txPins(), sci.rxPins(), sci.rxConfig(), sci.stats, sci.txBusy, sci.txPending, sci.txEvent, sci.rdr, sci.lastRx, sci.spiLog, sci.peek(5)],
    ['SCI9', 0x40, 0x84, false, false, 8, 'none', 1, 8, false, { cpha: 1, cpol: 1, lsbFirst: true }, null, [], [], null, { tx: 0, rx: 0 }, false, null, null, 0, undefined, [], 0]);
  assert.equal(typeof sci.receiver.start, 'function'); assert.ok(sci.baud() > 0);
  const rspi = soc.rspis[1];
  assert.deepEqual([rspi.name, rspi.r.length, rspi.spcr(), rspi.spcmd(), rspi.enabled(), rspi.master(), rspi.bits(), rspi.slaveSelected(), rspi.output('RSPCK'), rspi.tx, rspi.rxBuf, rspi.frame, rspi.ssl, rspi.stats, rspi.log, rspi.peek(3)],
    ['SPI1', 0x40, 0, 0x070d, false, false, 8, false, null, null, 0, null, false, { frames: 0 }, [], 0x20]);
  // A test of built firmware watches selectSlave: the model changes SSL0 through it.
  const seen = [], select = rspi.selectSlave.bind(rspi); rspi.selectSlave = on => { seen.push(on); select(on); };
  rspi.write(0x00, 0x48, 1); rspi.write(0x04, 0x55, 1); rspi.write(0x00, 0x08, 1);
  assert.deepEqual([seen, rspi.ssl, rspi.log.length], [[true, false], false, 1]);
  // Another board's I²C master asks a channel whether it listens; the ports ask what it drives.
  const iic = soc.iics[0];
  assert.deepEqual([iic.name, iic.r.length, iic.r[0x10], iic.state, iic.slaveState, iic.device, iic.log, iic.tx, iic.rx, iic.shifting, iic.ops.length, iic.slaveListens(0x48), iic.slaveInfo(), iic.slaveBusy(), iic.slaveSettled(), iic.slaveRead(), iic.output(), iic.peek(0x13), Object.keys(iic.pins())],
    ['IIC0', 0x20, 0xff, 'idle', null, null, [], null, 0xff, false, 0, false, null, false, true, 0xff, { level: 1, openDrain: true }, 0xff, ['scl', 'sda']]);
  assert.ok(iic.bitUs() > 0 && iic.timeoutUs() > 0);
  // The interpreter's adapter drives the flash sequencer through its registers and the command area, and keeps the notes it gave.
  const faci = soc.faci;
  assert.deepEqual([faci.name, faci.fastat, faci.faeint, faci.frdyie, faci.fentryr, faci.fpckar, faci.fmeprot, faci.fcmdr, faci.errors, faci.op, faci.seq, faci.busyUs(), faci.read(0x80, 2), faci.store === soc.dataFlash, faci.blankNoted],
    ['FACI', 0, 0x98, 0, 0, 0, 1, 0xffff, 0, null, null, 0, 0x8000, true, undefined]);
  faci.blankNoted = true; assert.equal(faci.blankNoted, true);
  for (const name of ['command', 'dataRead', 'assigned', 'outside', 'settle', 'warn']) assert.equal(typeof faci[name], 'function', name);
  // The session sends lines to the virtual CAN node and shows what it heard; the interpreter's adapter keeps the node's lines.
  const can = soc.can;
  assert.deepEqual([can.name, can.size, can.mem.length, can.mode, can.test, can.ctlr, can.canm, can.sleeping, can.idfm, can.hearsBus(), can.str(), can.search(), can.busy, can.nextMailbox(), can.mctl.length, can.mctl[0], can.node.output, can.node.queue, can.node.send('zz'), can.node.send('123 01')],
    ['CAN0', 0x85c, 0x85c, 'sleep', 'normal', 0x0500, 1, true, 0, false, 0x0500, 0x80, null, -1, 32, { flag: 0, lost: 0, oneshot: 0, recreq: 0, trmreq: 0, active: 0 }, [], [], 0, 6]);
  const kept = ['100 [1] 07']; can.node.output = kept; assert.equal(can.node.output, kept);
  // The session reads the PC's terminal and sends the monitor's bytes; tests reach the pipes and the PC's state.
  const usb = soc.usbfs, host = usb.host;
  assert.deepEqual([usb.name, usb.size, usb.dvsq, usb.pipes.length, usb.pipes[0].n, usb.pipes[3].anyValid(), usb.inPacket(usb.pipes[1]), usb.outPacket(usb.pipes[2], [1]), usb.stopped(), usb.peek(0x40, 2), host.state, host.events, host.output, host.queue, host.endpoints, host.soc === soc],
    ['USBFS', 0x408, 0, 10, 0, false, null, null, true, 0, 'detached', [], [], [], null, true]);
  const terminal = [0x41]; host.output = terminal; assert.equal(host.output, terminal);
  for (const name of ['setLatched', 'busReset']) assert.equal(typeof usb[name], 'function', name);
  for (const name of ['send', 'reset']) assert.equal(typeof host[name], 'function', name);
  const dtc = soc.dtc;
  assert.deepEqual([dtc.name, dtc.enabled(), dtc.dtccr, dtc.dtcvbr, dtc.dtcadmod, dtc.dtcst, dtc.transfers, dtc.activations, dtc.activate(0)], ['DTC', false, 0x08, 0, 0, 0, 0, 0, { cpu: true, clearDtce: false }]);
});

// The low power model (1.63.56): the chip, the ports, the system block and the tests read these.
test('the face of the low power model keeps the members other code reads', () => {
  const said = [], m = new Machine({ bus: new RaBus() }), soc = new Ra6e1(m, { lowPower: text => said.push(text) }, { rtcStart: 'SIMULATION' });
  m.reset();
  const lpm = soc.lpm;
  assert.deepEqual([lpm.name, lpm.mode, lpm.since, lpm.dpsbycr, lpm.dpsier, lpm.dpsifr, lpm.dpsiegr, lpm.hold, lpm.frozen, lpm.deferred, lpm.deferredNmi, lpm.viaLpm, lpm.quiet, lpm.deepcut, lpm.iokeep, lpm.wupen(), lpm.listens(0x54), lpm.event(0x54), lpm.nmi(0), lpm.read(0x400, 1), lpm.read(0x20, 4)],
    ['LPM', null, 0, 1, 0, 0, 0, false, [], [], [], false, false, 1, 0, [0, 0], false, true, true, 1, undefined]);
  // A register set as it is (a test or a debugger), and read through the system block.
  lpm.dpsifr = 0x80000; assert.deepEqual([lpm.dpsifr, m.bus.read8(0x4001e408)], [0x80000, 0x08]); lpm.dpsifr = 0;
  // Software Standby by the registers: the running GPT is stopped for it and named with how; the entry is in the log.
  const gpt = Object.values(soc.gpts)[0];
  gpt.start(); m.bus.write16(0x4001e00c, 0x8000); lpm.enter();
  assert.deepEqual([lpm.mode, lpm.viaLpm, lpm.frozen.map(([dev, how]) => [dev === gpt, how]), lpm.has(gpt), gpt.running, lpm.event(0x180), lpm.deferred], ['STANDBY', true, [[true, 'timer']], true, false, false, [0x180]]);
  assert.match(said[0], /^Software Standby 진입 · 클록 정지 — 깨우는 소스: 없음$/); assert.match(said[1], /깨울 수 있는 소스가 없습니다 — 설정된 소스가 없습니다/);
  lpm.wake(15);
  assert.deepEqual([lpm.mode, lpm.frozen, gpt.running, lpm.deferred], [null, [], true, []]); assert.match(said[2], /^Software Standby에서 깨어남 · SysTick \(/);
  for (const name of ['powerOn', 'clear', 'reset', 'pinEdge', 'write']) assert.equal(typeof lpm[name], 'function', name);
  assert.equal(typeof lpm.log.enter, 'function');
});

// The chip's own blocks (1.63.55): the low power model, the DMAC, the chip and the tests read these.
test('the faces of the chip\'s own blocks keep the members other code reads', () => {
  const m = new Machine({ bus: new RaBus() }), soc = new Ra6e1(m, {}, { irqPins: { P105: 0 } });
  m.reset();
  const sys = soc.system;
  assert.deepEqual([sys.name, sys.size, sys.get(0x20, 4), sys.get(0x26, 1), sys.peek(0x1c, 4), sys.oscsf(), sys.hocoHz(), sys.sourceHz(1), sys.clocks()],
    ['SYSTEM', 0x700, 0x44044444, 1, 0xffbfffff, 0x01, 20e6, 8e6, { iclk: 5e5, pclka: 5e5, pclkb: 5e5, pclkc: 5e5, pclkd: 5e5, fclk: 5e5, bclk: 5e5 }]);
  sys.put(0x0c, 0x8000, 2); assert.equal(sys.get(0x0c, 2), 0x8000);
  // The reset status is the chip's: read and changed as an object, kept across a reset of the block.
  assert.equal(soc.resetStatus, sys.resetStatus); assert.deepEqual({ ...soc.resetStatus }, { rstsr0: 1, rstsr1: 0, rstsr2: 0 });
  soc.resetStatus.rstsr1 |= 4; sys.reset(); assert.deepEqual([soc.resetStatus.rstsr1, m.bus.read8(0x4001e0c0), sys.get(0x0c, 2)], [4, 4, 0]);
  const icu = soc.icu;
  assert.deepEqual([icu.name, icu.size, icu.ielsr(0), icu.linked(0x40), icu.nmisr, icu.get(0x1a0, 4), icu.peek(0x300, 4)], ['ICU', 0x500, 0, false, 0, 0, 0]);
  icu.put(0x300 + 4 * 5, 0x40, 4); assert.deepEqual([icu.linked(0x40), icu.ielsr(5)], [true, 0x40]);
  icu.raise(0x40); assert.equal(icu.ielsr(5), 0x10040); assert.deepEqual([...soc.irqSources.get(5)], ['ICU']);
  icu.nmi(1); assert.equal(icu.nmisr, 2); icu.nmisr = 0; assert.equal(icu.nmisr, 0);
  for (const name of ['updateLine', 'pinEdge']) assert.equal(typeof icu[name], 'function', name);
  const ports = soc.ports;
  assert.deepEqual([ports.name, ports.size, ports.pin(1, 5), ports.pwpr, ports.pfs.length, ports.pfs[1 * 16 + 8], ports.inputs.length, ports.bits(1, 16), ports.cfg(1, 8), ports.state(1, 8), ports.inputBit(1, 8), ports.pidr(3) & 1, ports.peek(0x800 + (16 + 8) * 4, 4)],
    ['PORT', 0x1000, 'P105', 0x80, 240, 0x10010, 15, 0x100, { podr: 0, pdr: 0, pcr: 1, ncodr: 0, isel: 0, asel: 0, pmr: 1, psel: 0 }, { mode: 'INPUT_PULLUP', value: 0 }, 1, 1, 0x10010]);
  for (const name of ['publish', 'publishAll', 'refreshInputs', 'setBits']) assert.equal(typeof ports[name], 'function', name);
  // An output pin is published with the object the circuit reads.
  m.bus.write8(0x40080d03, 0); m.bus.write8(0x40080d03, 0x40); m.bus.write32(0x40080800 + (4 * 16 + 0) * 4, 0x45);
  assert.deepEqual(soc.pins.get('P400'), { mode: 'OUTPUT', value: 3.3, openDrain: true, pull: 0 });
  const mstp = soc.mstp;
  assert.deepEqual([mstp.name, mstp.size, mstp.peek(0x4, 4), mstp.get(0, 4), soc.iicStopped(0), soc.peripheral('FCACHE').name], ['MSTP', 0x100, 0xffffffff, 0, true, 'FCACHE']);
  // FCACHEIV reads back 0 (done at once) while the block keeps the write.
  m.bus.write16(0x4001c104, 1); assert.deepEqual([m.bus.read16(0x4001c104), soc.peripheral('FCACHE').peek(0x104, 2)], [0, 1]);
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
