// Methods of FirmwareSession: the I²C, SPI and camera traffic of the chip as the bus devices see it.
import { I2C_DEVICES, answersI2c } from '../device-defs.js';
import { Camera, frameToRgba } from '../emu/stm32f446/dcmi.js';

export const busAdapters={
  // ------------------------------------------------------------ I²C / SPI adapters
  i2cBus(name, pins) {
    const session = this, buses = this.buses;
    if (!pins.sda || !pins.scl) return null;
    let part = null, writing = [], reader = null, addr = 0;
    const report = (msg) => this.traceCb({ micros: this.now, protocol: 'I²C', message: `${name} · ${msg}` });
    const commit = () => {
      if (!part || !writing.length) { writing = []; return; }
      const bytes = writing; writing = [];
      let ok = true;
      try {
        if (part.type === 'i2c') buses.memory(part).write(bytes);
        else ok = buses.devices.writeI2c(part, bytes, session.now, session.result, addr) !== false;
      } catch (e) { ok = false; report(e.message); }
      report(`0x${addr.toString(16)} WRITE ${bytes.length} B · ${ok ? 'ACK' : 'NACK'}`);
    };
    return {
      address(a, read) {
        commit(); session.solveIfDirty();
        const r = session.result; addr = a; reader = null;
        const sda = r?.voltage('signal:' + pins.sda), scl = r?.voltage('signal:' + pins.scl);
        const candidates = session.project.components.filter(p => ['i2c', ...I2C_DEVICES].includes(p.type) && answersI2c(p, a) && buses.powered(p) && buses.same(buses.terminal(p, 3), buses.pin(pins.sda)) && buses.same(buses.terminal(p, 4), buses.pin(pins.scl)));
        part = candidates.length === 1 && sda > 2 && scl > 2 ? candidates[0] : null;
        // Another emulated STM32 board listening on its own address on the same SDA/SCL nets.
        const peer = !candidates.length && sda > 2 && scl > 2 && session.peerI2c(name, a, pins);
        if (peer) { part = { type: 'board', slave: peer }; report(`0x${a.toString(16)} ${read ? 'READ' : 'WRITE'} · ACK (다른 보드)`); return peer.slaveAddress(read); }
        if (!part) { report(`0x${a.toString(16)} ${read ? 'READ' : 'WRITE'} · NACK`); return false; }
        if (!read) return true;
        if (part.type === 'i2c') { const m = buses.memory(part); reader = () => m.read(1)[0]; }
        else if (part.type === 'sht31') { const bytes = buses.devices.readI2c(part, 6, session.now); if (!bytes) { report(`0x${a.toString(16)} READ · NACK (측정 중)`); return false; } let i = 0; reader = () => bytes[i++ % 6]; }
        else if (part.catalogVariant === 'ads1115-10') { const bytes = buses.devices.readI2c(part, 2, session.now); if (!bytes) return false; let i = 0; reader = () => bytes[i++ % 2]; }
        else reader = () => (buses.devices.readI2c(part, 1, session.now, a) ?? [0xff])[0];
        report(`0x${a.toString(16)} READ · ACK`);
        return true;
      },
      write(byte) { if (!part) return false; if (part.slave) return part.slave.slaveWrite(byte & 0xff); writing.push(byte & 0xff); return true; },
      read() { if (part?.slave) return part.slave.slaveRead(); return reader ? reader() & 0xff : 0xff; },
      nack() { part?.slave?.slaveNack(); },
      restart() { if (part?.slave) { part.slave.slaveStop(); part = null; return; } commit(); },
      stop() { if (part?.slave) { part.slave.slaveStop(); part = null; return; } commit(); part = null; reader = null; },
    };
  },
  spiTransfer(name, pins, byte, cfg = {}) {
    const buses = this.buses;
    if (!pins.sck || !pins.mosi) return 0xff;
    this.solveIfDirty();
    const r = this.result;
    // SPI SD module backed by the session's card image.
    if (this.sdcard) for (const p of this.project.components.filter(p => p.catalogVariant === 'sd-storage-board')) {
      if (!buses.powered(p) && !buses.same(buses.terminal(p, 1), 'signal:3V3')) continue;
      const cs = r?.voltage(buses.terminal(p, 3));
      if (buses.same(buses.terminal(p, 4), buses.pin(pins.sck)) && buses.same(buses.terminal(p, 5), buses.pin(pins.mosi))) {
        if (cs != null && cs < .8) { this.sdSelected = true; return this.sdcard.spiByte(byte); }
        if (this.sdSelected) { this.sdcard.deselect(); this.sdSelected = false; }
      }
    }
    const slave = this.peerSpi(pins);
    if (slave) return slave.slaveExchange(byte);
    buses.spi = { mosi: pins.mosi, miso: pins.miso || pins.mosi, sck: pins.sck, clock: Math.round(cfg.hz || 1e6), ready: true };
    const fake = { microTime: this.now, pin: p => p, api: {} };
    try { return buses.call('SPI.transfer', [byte], fake) & 0xff; }
    catch (e) { this.traceCb({ micros: this.now, protocol: 'SPI', message: `${name} · ${e.message}` }); return 0xff; }
  },
  camera() {
    const part = this.project.components.find(p => p.catalogVariant === 'ov2640-camera');
    if (part) { if (!this.buses.powered(part)) return null; return this.cameraModel ??= new Camera(); }
    return this.cameraModel;
  },
  frameRgba() { return this.lastFrame ? frameToRgba(this.lastFrame) : null; },
};
