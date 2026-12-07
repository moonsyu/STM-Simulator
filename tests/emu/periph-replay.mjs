// Replays a recorded trace of register accesses, time steps and EXTI inputs on a chip model and answers what each
// step gave and a digest of the state after it (a trace with `timers` is of those timers, pin edges included; one with `analog` is of the ADCs, the DAC and the DMA controllers; one with `clock` is of the RTC and the blocks beside it; one with `usart` is of those USARTs, frames from outside included; one with `spi` is of those SPIs; one with `i2c` is of those I2Cs, as master of a device and as slave of another board; one with `can` is of the CAN controllers; one with `sd` is of the SDIO host and SD cards, whose class is the third argument; one with `dcmi` is of the camera interface, the camera's class being the fourth; one with `gpio` is of the GPIO ports). The traces of tests/fixtures/moved-emu/periph-*.json were recorded
// with the JavaScript models as they were before they moved to Rust (feature 62 stage 5 ③); the test
// (stm32-periph-moved.test.js) replays them on the models of today.
import { createHash } from 'node:crypto';
import { Machine } from '../../src/emu/machine.js';
import { BusF103 } from '../../src/emu/bus.js';

/** What a trace compares after every step: the registers of the moved blocks and what the chip shows of them. */
export function stateOf(m, soc, blocks) {
  const out = { clock: { ...soc.clock }, mclock: { ...m.clock }, reset: m._resetPending, cycles: m.cpu.cycles, us: soc.nowUs(), next: soc.scheduler.next(), size: soc.scheduler.size,
    pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), log: soc.exti.log.length, lastLog: soc.exti.log.at(-1), mco: soc.rcc.mcoHz, event: m.cpu.eventReg, pcsr: soc.pendingCsr };
  for (const n of blocks) { const d = soc.peripherals.get(n); if (d) out[n] = Array.from(d.r); }
  out.levels = Array.from(soc.exti.levels); out.latency = soc.flash.latency; out.backup = soc.pwr.backupAccess;
  out.iw = [soc.iwdg.unlocked, soc.iwdg.running, soc.iwdg.periodUs()]; out.ww = [soc.wwdg.counter(), soc.wwdg.tickUs(), soc.wwdg.anchor.value, soc.wwdg.anchor.us];
  out.en = ['GPIOA', 'TIM2', 'ADC', 'ADC_COMMON', 'RCC', 'USART1', 'AFIO', 'NOPE', 'SPI4'].map(n => soc.rcc.clockEnabled(n));
  out.fr = ['TIM2', 'IWDG', 'WWDG', 'TIM1', 'X'].map(n => soc.dbg.frozen(n) ? 1 : 0);
  if (soc.syscfg.extiPort) out.ep = Array.from({ length: 16 }, (_, n) => soc.syscfg.extiPort(n));
  return out;
}
/** The same for a trace of timers (`trace.timers`): their registers and state, their pins, and what they asked of the chip. */
export function timerStateOf(m, soc, names, asked) {
  const out = { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), asked: asked.splice(0), clock: soc.clock.hclk };
  for (const n of names) { const t = soc.timers[n]; out[n] = [Array.from(t.r.subarray(0, 20)), t.c0, t.u0, t.arr, t.psc, t.rcr, t.repetition, !!t.down, t.burst, [...t.ccr], [...t.ocref], [...t.icCount], { ...t.stats }, ['CH1', 'CH2', 'CH3', 'CH4', 'CH1N', 'CH2N', 'CH3N', 'CH4N', 'X'].map(r => t.afOutput(r)), t.scheduled ?? !!t.event, t.encoderCount]; }
  out.pins = [...soc.pins].filter(([, s]) => s.mode === 'OUTPUT' || s.pwm).map(([p, s]) => [p, s]);
  return out;
}
/** The same for a trace of the analog blocks and DMA (`trace.analog`): the ADCs, the DMA controllers, the DAC, the request lines and the memory the transfers write. */
export function analogStateOf(m, soc, warns, { adcs, dmas, triggers, requests }) {
  const out = { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), lines: [...soc.dmaLines], warns: warns.splice(0) };
  for (const a of adcs) { const d = soc.peripherals.get(a); out[a] = [Array.from(d.r.subarray(0, 20)), d.stats.conversions, triggers.map(t => d.wants(t) ? 1 : 0).join('')]; }
  for (const d of dmas) { const dev = soc.peripherals.get(d), regs = []; for (let off = 0; off < 0xd0; off += 4) regs.push(dev.readReg(off) >>> 0); out[d] = [regs, dev.stats.transfers, requests.map(r => dev.remaining(r))]; }
  if (soc.dac) { const dac = soc.dac; out.DAC = [Array.from(dac.r.subarray(0, 14)), dac.readReg(0x2c), dac.readReg(0x30), dac.output('PA4'), dac.output('PA5'), dac.output('PA6'), triggers.map(t => dac.wants(t) ? 1 : 0).join(''), soc.pins.get('PA4'), soc.pins.get('PA5')]; }
  let sum = 0; const ram = m.bus.sram; for (let i = 0x400; i < 0xa00; i++) sum = (Math.imul(sum, 31) + ram[i]) >>> 0; out.ram = sum;
  return out;
}
/** The same for a trace of the real-time clock and the blocks beside it (`trace.clock`: the names of the blocks). */
export function clockStateOf(m, soc, blocks) {
  const out = { cycles: m.cpu.cycles, us: soc.nowUs(), next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), log: soc.exti.log.length, lastLog: soc.exti.log.at(-1), levels: Array.from(soc.exti.levels) };
  for (const n of blocks) { const d = soc.peripherals.get(n) ?? (n === 'DBGMCU' ? soc.dbg : null); if (d) out[n] = Array.from(d.r.subarray(0, n === 'DBGMCU' ? 4 : 48)); }
  const rtc = soc.rtc, reads = []; for (let off = 0; off < 0x2c; off += 4) reads.push(rtc.readReg(off) >>> 0); out.rtcReads = reads;
  if (soc.afio) { out.rtc = [rtc.count(), rtc.tickUs(), rtc.prl, rtc.alr]; out.misc = [soc.afio.mapr, soc.afio.extiPort(3), soc.flash.latency, soc.pwr.backupAccess, ['IWDG', 'WWDG', 'TIM1', 'TIM4', 'X'].map(n => soc.dbg.frozen(n) ? 1 : 0)]; }
  else out.rtc = [rtc.seconds(), !!rtc.running()];
  return out;
}
/** The same for a trace of USARTs (`trace.usart`: their names): the registers and state, the lines they drive and what they told the outside. */
export function usartStateOf(m, soc, names, told) {
  const out = { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), lines: [...soc.dmaLines], told: told.splice(0), channels: soc.signals.channels(), noise: { ...soc.signals.stats } };
  for (const n of names) { const u = soc.usarts[n]; out[n] = [Array.from(u.r.subarray(0, 8)), { ...u.stats }, u.rdr, !!u.txBusy, u.baud(), u.frameBits(), u.stopBits(), u.parity(), u.enabled(), u.txEnabled(), u.rxEnabled(), u.syncMode(), u.frameUs(), ['TX', 'CK', 'RTS', 'X'].map(r => u.afOutput(r)), u.txPins(), u.rxPins(), u.rxConfig(), u.receiver.scanFrom, !!u.receiver.pending, !!u.receiver.idleEvent]; }
  out.sig = [...soc.signals.lines].map(([name, l]) => [name, l.edges.length, l.edges.slice(-6), l.end, l.protocol, l.uart ?? null]);
  return out;
}
/** The same for a trace of SPIs (`trace.spi`: their names): the registers and state, the lines they drive and what they exchanged with the outside. */
export function spiStateOf(m, soc, names, told) {
  const out = { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), lines: [...soc.dmaLines], told: told.splice(0), channels: soc.signals.channels(), noise: { ...soc.signals.stats }, frames: [...soc.signals.frames].map(([k, v]) => [k, v.length, v.at(-1)]) };
  for (const n of names) { const s = soc.spis[n]; out[n] = [Array.from(s.r.subarray(0, 9)), { ...s.stats }, !!s.busy, s.rxBuf, s.txBuf ?? null, s.i2s(), !!s.master(), s.enabled(), s.bits(), s.sckHz(), !!s.receiveOnly(), ['SCK', 'MOSI', 'NSS', 'MISO', 'X'].map(r => s.afOutput(r)), s.pins(), s.config(), s.slaveSelected(), s.i2sBlock.length, s.i2sRate()]; }
  out.sig = [...soc.signals.lines].map(([name, l]) => [name, l.edges.length, l.edges.slice(-6), l.end, l.protocol]);
  return out;
}
/** The same for a trace of I2Cs (`trace.i2c`: their names and the device on the bus): the registers and state, the lines and what the device was asked. */
export function i2cStateOf(m, soc, { names, address }, told) {
  const out = { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), lines: [...soc.dmaLines], told: told.splice(0), channels: soc.signals.channels(), noise: { ...soc.signals.stats }, frames: [...soc.signals.frames].map(([k, v]) => [k, v.length, v.at(-1)]) };
  for (const n of names) { const i = soc.i2cs[n]; out[n] = [Array.from(i.r.subarray(0, 9)), i.state, i.slaveState ?? null, !!i.busy(), i.enabled(), i.sclHz(), i.bitUs(), i.pins(), i.afOutput('SCL'), i.afOutput('X'), !!i.device, i.log.length, i.log.at(-1), i.slaveListens(0x30), i.slaveListens(address)]; }
  out.sig = [...soc.signals.lines].map(([name, l]) => [name, l.edges.length, l.edges.slice(-6), l.end, l.protocol]);
  return out;
}
/** The same for a trace of the CAN controllers (`trace.can`): their registers (the FIFO and mailbox views included), their frames and what went on the bus. */
export function canStateOf(m, soc, told) {
  const out = { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), told: told.splice(0) };
  for (const n of ['can1', 'can2']) { const c = soc[n]; if (!c) continue; const regs = []; for (let off = 0; off < 0x320; off += 4) regs.push(c.readReg(off) >>> 0); out[n] = [regs, { ...c.stats }, c.fifos.map(f => f.map(x => ({ ...x }))), c.sent.length, c.sent.at(-1) ?? null, c.initMode(), c.bitrate()]; }
  return out;
}
/** The same for a trace of the SD card and the SDIO host (`trace.sd`): the host's registers and transfer, the card in the slot, a second card in SPI mode and the blocks of both. */
const sumOf = bytes => { let s = 0; for (let i = 0; i < bytes.length; i++) s = (Math.imul(s, 31) + bytes[i]) >>> 0; return s; };
const cardStateOf = c => c ? [c.state, c.app, c.rca, c.width, c.blockLen, { ...c.stats }, c.status(), !!c.dirty, !!c.spi.mode, !!c.spi.ready, c.busyPolls] : null;
export function sdStateOf(m, soc, w) {
  const s = soc.sdio, regs = [];
  for (const off of [0, 4, 8, 0xc, 0x10, 0x14, 0x18, 0x1c, 0x20, 0x24, 0x28, 0x2c, 0x30, 0x34, 0x3c, 0x48]) regs.push(s.readReg(off) >>> 0);
  return { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), lines: [...soc.dmaLines], regs, xfer: s.xfer ? [s.xfer.dir, s.xfer.remaining] : null, fifo: s.fifo.length, log: [s.log.length, s.log.at(-1) ?? null], clock: s.clockHz(), width: s.width(), af: ['CK', 'CMD', 'D0', 'X'].map(r => s.afOutput(r)),
    card: cardStateOf(w.card), spiCard: cardStateOf(w.spiCard), image: w.image ? sumOf(w.image) : 0, spiImage: w.spiCard ? sumOf(w.spiCard.image) : 0, dev: w.told.splice(0) };
}
/** The same for a trace of the DCMI (`trace.dcmi`: the camera): its registers and capture, the frame it kept, the camera's count, the DMA controller that takes the words and the memory they go to. */
export function dcmiStateOf(m, soc, w) {
  const d = soc.dcmi, regs = [], dma = [];
  for (let off = 0; off < 0x28; off += 4) regs.push(d.get(off) >>> 0);
  const dev = soc.peripherals.get('DMA2'); for (let off = 0; off < 0xd0; off += 4) dma.push(dev.readReg(off) >>> 0);
  const f = d.lastFrame, c = d.captured;
  return { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), lines: [...soc.dmaLines], regs, mis: d.readReg(0x10) >>> 0, fifo: d.fifo.length, capturing: !!d.capturing, frameIndex: d.frameIndex, stats: { ...d.stats },
    last: f ? [f.width, f.height, f.format, f.frame, f.us, f.data.length, sumOf(f.data)] : null, captured: c ? [c.width, c.height, c.frame, c.bytes.length, c.bytes.reduce((n, b) => n + b.length, 0)] : null, camera: w.camera.frame, dma, ram: sumOf(m.bus.sram.subarray(0x400, 0x2400)) };
}
/** The same for a trace of the GPIO ports (`trace.gpio`: the letters of the ports): their registers, lock and inputs, every pin as the circuit is told it, and the EXTI lines the inputs raise. */
export function gpioStateOf(m, soc, letters) {
  const ports = {};
  for (const p of letters) { const g = soc.gpio[p], pins = []; for (let n = 0; n < 16; n++) pins.push([g.moder(n), g.pupd(n), g.af(n), g.outputBit(n), g.signal(n), g.state(n), g.inputBit(n), g.cfg ? g.cfg(n) : !!g.locked(n)]); ports[p] = [Array.from(g.r.subarray(0, 12)), g.inputs, { state: g.lock.state, value: g.lock.value }, g.idr(), pins]; }
  return { cycles: m.cpu.cycles, next: soc.scheduler.next(), size: soc.scheduler.size, pending: Array.from(m.nvic.pending), irq: [...soc.irqSources].map(([k, v]) => [k, [...v]]), ports, pins: [...soc.pins], levels: Array.from(soc.exti.levels), log: [soc.exti.log.length, soc.exti.log.at(-1) ?? null], extiPending: soc.exti.get(0x14) >>> 0 };
}
const digest = value => createHash('sha1').update(JSON.stringify(value)).digest('hex').slice(0, 16);

/** Runs `ops` on a new chip of `Soc` and answers [[result, state digest], …]. */
export function replay(Soc, { family, options, blocks, timers, analog, clock, usart, spi, i2c, can, sd, dcmi, gpio, ops }, SdCard, Camera) {
  const levels = {}, asked = [], volts = {}, warns = [], told = [];
  // The cards of a trace of the SD models: one in the slot of the SDIO host (over an image, over a block device, or
  // none) and one that is talked to in SPI mode.
  const cards = { told, card: null, spiCard: null, image: null };
  if (sd && sd.kind !== 'none') {
    const image = cards.image = new Uint8Array(sd.blocks * 512); for (let i = 0; i < image.length; i++) image[i] = (i * 7 + sd.fill + (i >> 9)) & 0xff;
    const device = { sectors: sd.blocks, read: n => { told.push(['dr', n]); return image.slice(n * 512, n * 512 + 512); }, write: (n, data) => { told.push(['dw', n, sumOf(data)]); image.set(data, n * 512); } };
    cards.card = new SdCard(sd.kind === 'device' ? device : image, sd.rca ? { rca: sd.rca } : {});
    cards.spiCard = new SdCard(new Uint8Array(32 * 512).map((_, i) => (i * 13 + sd.fill) & 0xff));
  }
  // The camera of a trace of the DCMI: its size and rate, a picture or the moving bars, powered or not.
  const cam = { on: false, camera: null };
  if (dcmi) { cam.on = dcmi.on; cam.camera = new Camera(dcmi.shape); if (dcmi.picture !== undefined) cam.camera.setImage(new Uint8Array(8 * 6 * 4).map((_, i) => (i * 37 + dcmi.picture) & 0xff), 8, 6); }
  const m = new Machine(family === 'f103' ? { bus: new BusF103() } : {});
  const soc = new Soc(m, { sdCard: () => cards.card, camera: () => cam.on ? cam.camera : null, digitalIn: pin => levels[pin] ?? null, analogIn: pin => volts[pin] ?? null, warn: w => warns.push(w),
    // What a USART tells the outside, the line an RX pin listens to (`ext:<pin>`), and the device on a synchronous bus.
    uartEvent: e => told.push(['uart', e.instance, e.direction, e.bytes, e.micros]), lineSources: pin => { const l = soc.signals.lines.get('ext:' + pin); return l ? [l] : []; }, usartSync: (name, pins, byte) => { told.push(['sync', name, pins, byte]); return (byte ^ (usart?.answer ?? 0)) & 0xff; },
    // The device on an SPI bus (it answers the byte XOR a key, or nothing), the chip select of SPI1, an I2S amplifier.
    spiTransfer: (name, pins, byte, cfg) => { told.push(['spi', name, pins, byte, { ...cfg, pins: undefined }]); return spi?.absent ? null : (byte ^ (spi?.key ?? 0)) & 0xff; }, chipSelect: name => name === 'SPI1' ? 'gpio:PA4' : null, i2sSamples: (name, samples, rate) => told.push(['i2s', name, samples.length, samples.slice(0, 4), rate]),
    // The device on an I2C bus: it answers its address, acknowledges a number of writes, gives a counter back and may
    // stretch the clock every few reads; a bare one has no stop / restart / nack.
    // Another controller on the CAN bus: it acknowledges a frame, does not, or says nothing (`can.hook`).
    ...(can && can.hook !== 'none' ? { canBus: (port, frame) => { told.push(['bus', port.name, { ...frame }]); return can.hook === 'ack' ? true : can.hook === 'nack' ? false : undefined; }, canConnected: () => true } : {}),
    i2cBus: (name, pins) => {
      told.push(['bus', name, pins]); if (!i2c || i2c.absent) return null;
      let written = 0, reads = 0;
      const device = { address: (a, read) => { told.push(['addr', a, read]); return a === i2c.address; }, write: b => { told.push(['w', b]); return written++ < (i2c.nackAfter ?? Infinity); },
        read: () => { reads++; if (i2c.stretchEvery && reads % i2c.stretchEvery === 0 && !device.gave) { device.gave = true; told.push(['stretch']); return null; } device.gave = false; const v = (reads * 17 + 3) & 0xff; told.push(['r', v]); return v; } };
      if (!i2c.bare) Object.assign(device, { stop: () => told.push(['stop']), restart: () => told.push(['restart']), nack: () => told.push(['nack']) });
      return device;
    } }, options);
  m.reset();
  if (timers) for (const [mark, method] of [['T', 'trigger'], ['D', 'dmaPulse']]) { const own = soc[method].bind(soc); soc[method] = name => { asked.push(mark + name); return own(name); }; }
  return ops.map(op => {
    let result;
    try {
      if (op[0] === 'w') { m.bus['write' + op[2] * 8](op[1] | 0, op[3]); result = 0; }
      else if (op[0] === 'r') result = m.bus['read' + op[2] * 8](op[1] | 0) >>> 0;
      else if (op[0] === 't') { m.cpu.cycles += op[1]; m.syncAll(); m._fireEvents(); result = m.cpu.cycles; }
      else if (op[0] === 'g') { soc.exti.gpioInput(op[1], op[2], op[3]); result = 0; }
      else if (op[0] === 'x') { soc.exti.input(op[1], op[2], op[3]); result = 0; }
      else if (op[0] === 'm') { m.bus.write32(op[1] | 0, (m.bus.read32(op[1] | 0) & ~op[2]) | op[3]); result = 0; }
      else if (op[0] === 'e') { levels[op[1]] = op[2]; soc.inputsUpdated(); result = 0; }
      else if (op[0] === 'h') { soc.halted = !!op[1]; result = 0; }
      else if (op[0] === 'v') { volts[op[1]] = op[2]; result = 0; }
      // Frames from outside on the line a USART's RX pin listens to: in the port's own format (op[4]) or the given one.
      else if (op[0] === 'u') { const port = soc.usarts[op[1]], pin = port.rxPins()[0]; if (!pin) result = 'nopin'; else { const cfg = op[4] && port.baud() ? { baud: port.baud(), dataBits: port.frameBits(), parity: port.parity(), stopBits: port.stopBits() } : op[5], line = soc.signals.line('ext:' + pin); line.protocol = 'uart'; let at = Math.max(soc.nowUs(), line.end); for (let i = 0; i < op[2]; i++) at = soc.signals.uartFrame(line, at + op[6], (op[3] + 77 * i) & 511, cfg); result = at; } }
      else if (op[0] === 'n') result = soc.signals.setNoise(op[1]);
      // Another board's master clocks a byte through an SPI that is a selected slave.
      // Another board's master on an I2C of this one as a slave: listen and take the address, a byte written, a byte read, a NACK, a stop.
      else if (op[0] === 'i') { const port = soc.i2cs[op[1]]; result = op[2] === 0 ? (port.slaveListens(op[3]) ? port.slaveAddress(!!op[4]) : 'deaf') : op[2] === 1 ? port.slaveWrite(op[3]) : op[2] === 2 ? port.slaveRead() : op[2] === 3 ? (port.slaveNack(), 0) : op[2] === 4 ? (port.slaveStop(), 0) : port.slaveListens(op[3]); }
      // A frame from the bus reaches a CAN controller.
      else if (op[0] === 'c') result = soc[op[1]].receive(op[2]);
      // The SD models: a command given to the card itself, bytes clocked through the card in SPI mode (given, or a
      // run of them), its deselect, and words through the host's FIFO.
      else if (op[0] === 'S') {
        const c = op[1] === 0 ? cards.card : cards.spiCard, out = [];
        if (op[1] === 0) { const r = c?.command(op[2], op[3]); result = r ? { ...r, data: r.data ? { ...r.data, bytes: r.data.bytes ? Array.from(r.data.bytes) : undefined, count: String(r.data.count) } : undefined } : r ?? null; }
        else if (op[1] >= 5) { for (let i = 0; i < op[3]; i++) { if (op[1] === 5) m.bus.write32(op[2] | 0, (op[4] + Math.imul(i, op[5])) >>> 0); else out.push(m.bus.read32(op[2] | 0) >>> 0); } result = [sumOf(out), out.length, out.slice(0, 12)]; }
        else if (!c) result = 'no card';
        else if (op[1] === 4) { c.deselect(); result = 0; }
        else { if (op[1] === 1) for (const b of op[2]) out.push(c.spiByte(b)); else for (let i = 0; i < op[3]; i++) out.push(c.spiByte((op[2] + i * op[4]) & 0xff)); result = [sumOf(out), out.length, out.slice(0, 12)]; }
      }
      // The camera of the DCMI: its power, its rate; and a reset of the DCMI as RCC does one.
      else if (op[0] === 'C') { if (op[1] === 0) { cam.on = !cam.on; result = cam.on; } else if (op[1] === 1) { cam.camera.fps = op[2]; result = 0; } else { soc.resetPeripheral('DCMI'); result = 0; } }
      // A reset of one peripheral as RCC does one; an input that is no longer driven from outside.
      else if (op[0] === 'R') { soc.resetPeripheral(op[1]); result = 0; }
      else if (op[0] === 'f') { delete levels[op[1]]; soc.inputsUpdated(); result = 0; }
      else if (op[0] === 's') { const port = soc.spis[op[1]]; result = port.slaveSelected() ? port.slaveExchange(op[2]) : 'not selected'; }
      // A trigger and a DMA request reach the models from a scheduled event, as the timers send them.
      else if (op[0] === 'T') { soc.defer(() => soc.trigger(op[1])); soc.sync(); result = 0; }
      else if (op[0] === 'q') { if (op[2] === 0) { soc.defer(() => soc.dmaPulse(op[1])); soc.sync(); result = 0; } else if (op[2] === 1) { soc.dmaLine(op[1], !!op[3]); result = 0; } else result = soc.dmaRemaining(op[1]); }
      else { soc.exti.routingChanged(); soc.exti.updateIrq(); result = 0; }
    } catch (e) { result = 'throw:' + (e?.constructor?.name ?? e) + ':' + (e?.address ?? e?.message); }
    // A requested reset is done as the run loop would.
    if (m._resetPending) { m.cpu.stop = 0; m._doReset(); }
    return [result, digest(gpio ? gpioStateOf(m, soc, gpio) : dcmi ? dcmiStateOf(m, soc, cam) : sd ? sdStateOf(m, soc, cards) : can ? canStateOf(m, soc, told) : i2c ? i2cStateOf(m, soc, i2c, told) : spi ? spiStateOf(m, soc, spi.names, told) : usart ? usartStateOf(m, soc, usart.names, told) : clock ? clockStateOf(m, soc, clock) : analog ? analogStateOf(m, soc, warns, analog) : timers ? timerStateOf(m, soc, timers, asked) : stateOf(m, soc, blocks))];
  });
}
