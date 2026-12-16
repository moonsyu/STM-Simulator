// The peripheral models that moved to Rust (feature 62 stage 5 ③; the system blocks, the timers, the ADC / DAC / DMA, the RTC and the F103 system blocks, the USART, the SPI, the I2C, the CAN, the SDIO and the SD card, the DCMI, the GPIO ports) give what the JavaScript models gave: the traces
// were recorded with the models of the version in the fixture's name, before the move.
// (The CAN traces are of the Rust model: its transmit mailboxes and its sleep mode were corrected in 1.63.71.)
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { replay } from './periph-replay.mjs';
import { Stm32f446 } from '../../src/emu/stm32f446/soc.js';
import { Stm32f103 } from '../../src/emu/stm32f103/soc.js';
import { SdCard } from '../../src/emu/stm32f446/sdcard.js';
import { Camera } from '../../src/emu/stm32f446/dcmi.js';

// The faces keep what the tests of built firmware (tests/toolchain, run by the CI only) and the app read from a model.
test('the faces of the moved models keep the members other code reads', async () => {
  const { Machine } = await import('../../src/emu/machine.js');
  for (const Soc of [Stm32f446, Stm32f103]) {
    const m = new Machine(), soc = new Soc(m, {}, {});
    m.reset();
    const adc = soc.adcs[0];
    assert.equal(adc.sampleCycles(1), Soc === Stm32f103 ? 1.5 : 3, 'the reset sample time');
    assert.ok(adc.conversionUs(1) > 0 && adc.resolution() === 12 && adc.on() === false);
    assert.equal(typeof adc.stats.conversions, 'number');
    assert.equal(soc.timers.TIM1.get(0x2c), 0xffff);
    assert.equal(soc.timers.TIM1.counter(), 0);
    assert.equal(typeof soc.rcc.mcoHz, 'number');
    assert.equal(soc.rcc.clockEnabled('GPIOA'), false);
    assert.equal(typeof soc.rtc.running === 'function' || typeof soc.rtc.count === 'function', true);
    // The session and the links between boards read a USART's format and pins.
    const usart = soc.usarts.USART2;
    assert.deepEqual([usart.baud(), usart.txEnabled(), usart.rxEnabled(), usart.frameBits(), usart.parity(), usart.stopBits(), usart.syncMode()], [0, false, false, 8, 'none', 1, false]);
    assert.deepEqual([usart.rxPins().length >= 0, usart.txPins().length >= 0, usart.stats, usart.rxConfig()], [true, true, { tx: 0, rx: 0, errors: 0 }, null]);
    // A test of built firmware reads an SPI's configuration; the link between boards asks whether it is a selected slave.
    const spi = soc.spis.SPI1, cfg = spi.config();
    assert.deepEqual([cfg.cpol, cfg.cpha, cfg.lsbFirst, spi.bits(), spi.master(), spi.slaveSelected(), spi.stats], [0, 0, false, 8, false, false, { frames: 0 }]);
    assert.deepEqual(Object.keys(spi.pins()), ['sck', 'mosi', 'miso', 'nss']);
    // The link between boards asks an I2C whether it listens to an address and where its pins are.
    const i2c = soc.i2cs.I2C1;
    assert.deepEqual([i2c.slaveListens(0x50), Object.keys(i2c.pins()), i2c.state, i2c.slaveState, i2c.log, i2c.enabled()], [false, ['scl', 'sda'], 'idle', null, [], false]);
    // The chip hands a frame from one CAN controller to the other.
    const can = soc.can1;
    assert.deepEqual([can.initMode(), can.stats, can.fifos, can.sent, can.receive({ tir: 0, ide: 0, rtr: 0, stid: 0, exid: 0, dlc: 0, tdlr: 0, tdhr: 0 })], [false, { tx: 0, rx: 0, ackErrors: 0 }, [[], []], [], false]);
    // The chip, the EXTI model and the session read a port's pins.
    const port = soc.gpio.C;
    assert.deepEqual([port.pin(13), port.moder(13) === (Soc === Stm32f103 ? 0 : 0), port.af(13), port.outputBit(13), port.signal(13), port.state(13), port.inputBit(13), port.inputs, port.lock, port.idr()], ['PC13', true, 0, 0, null, { mode: 'INPUT', value: 0 }, 0, 0, { state: 0, value: 0 }, 0]);
    assert.equal(typeof port.publish, 'function'); assert.equal(typeof port.refreshInputs, 'function');
    // The session makes a card over an image or the project's block device, reads whether it was written and talks to
    // it in SPI mode; the tests give it commands directly.
    if (soc.sdio) {
      const disk = { sectors: 64, read: () => new Uint8Array(512), write() {} }, card = new SdCard(disk), raw = new SdCard(new Uint8Array(64 * 512));
      assert.deepEqual([card.dirty, card.blocks, card.device === disk, raw.image.length, card.state, card.rca, card.stats], [undefined, 64, true, 64 * 512, 'idle', 0, { reads: 0, writes: 0, commands: 0 }]);
      assert.deepEqual([card.command(8, 0x1aa).type, card.command(8, 0x1aa).resp, typeof card.spiByte(0xff), card.deselect()], ['r7', [0x1aa], 'number', undefined]);
      // The session shows the frame the DCMI kept.
      assert.deepEqual([soc.dcmi.lastFrame, soc.dcmi.captured, soc.dcmi.capturing, soc.dcmi.frameIndex, soc.dcmi.fifo.length, soc.dcmi.stats], [null, null, false, 0, 0, { frames: 0, lines: 0, overruns: 0 }]);
      assert.deepEqual([soc.sdio.card(), soc.sdio.log, soc.sdio.xfer, soc.sdio.fifo.length, soc.sdio.width()], [null, [], null, 0, 1]);
    }
  }
});

const dir = new URL('../fixtures/moved-emu/', import.meta.url);
for (const file of readdirSync(dir).filter(f => /^(periph|timer|analog|clock|usart|spi|i2c|can|sd|dcmi|gpio)-.*\.json$/.test(f))) {
  const { traces } = JSON.parse(readFileSync(new URL(file, dir), 'utf8'));
  for (const [i, trace] of traces.entries()) {
    test(`${file} trace ${i + 1}: ${trace.ops.length} steps on the ${trace.family} give what was recorded`, () => {
      const got = replay(trace.family === 'f103' ? Stm32f103 : Stm32f446, trace, SdCard, Camera);
      for (const [n, step] of got.entries()) assert.deepEqual(JSON.parse(JSON.stringify(step)), trace.expected[n], `step ${n}: ${JSON.stringify(trace.ops[n])}`);
    });
  }
}
