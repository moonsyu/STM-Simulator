// Methods of FirmwareSession: what the emulated chip asks of the world around it (pins, CAN, camera, sound, SWV).
import { rustExports as wasm } from '../rust-core.js';
import { input, output } from '../rust-lists.js';

const reverse8 = b => { let r = 0; for (let i = 0; i < 8; i++) r |= ((b >> i) & 1) << (7 - i); return r; };
export const environment={
  // ------------------------------------------------------------ environment for the SoC
  env() {
    return {
      pinState: (pin, state) => this.pinChanged(pin, state),
      digitalIn: pin => this.digitalIn(pin),
      analogIn: pin => { this.solveIfDirty(); const v = this.result?.voltage('signal:' + pin); return v == null ? null : v; },
      beforeInputRead: () => this.solveIfDirty(),
      lineSources: pin => this.lineSources(pin),
      uartEvent: e => { this.uartCb(e); if (e.direction === 'TX' && e.instance === 'USART2') this.buses.uart.baud = Math.round(this.soc?.usarts.USART2.baud() || 115200); },
      i2cBus: (name, pins) => this.i2cBus(name, pins),
      spiTransfer: (name, pins, byte, cfg) => this.spiTransfer(name, pins, byte, cfg),
      usartSync: (name, pins, byte) => reverse8(this.spiTransfer(name, { sck: pins.ck, mosi: pins.tx, miso: pins.rx }, reverse8(byte), { cpol: pins.cpol, cpha: pins.cpha })),
      camera: () => this.camera(),
      sdCard: () => this.sdcard,
      // The CAN bus of the circuit (feature 65): two controllers hear each other through their transceivers, and the
      // virtual node of a bus a transceiver makes acknowledges. Not for the RA6E1 (its node is part of its CAN model).
      ...(this.ra ? {} : { canLink: (a, b) => this.canWires.linked(a, b), canNode: (can, frame) => this.canNode(can, frame) }),
      i2sSamples: (name, samples, rate) => this.i2sSamples(name, samples, rate),
      chipSelect: () => null,
      onReset: reason => { this.resets.push({ reason, us: this.soc?.nowUs() ?? 0 }); this.traceCb({ micros: this.soc?.nowUs() ?? 0, protocol: 'RESET', message: `MCU 리셋 · ${reason}` }); },
      // Low power modes (RA6E1 lpm.js): each entry and wake-up is a run log entry, like a reset.
      lowPower: message => this.traceCb({ micros: this.soc?.nowUs() ?? 0, protocol: 'LPM', message }),
      warn: message => { if (this.warnings.includes(message)) return; this.warnings.push(message); this.warnOut(message); },
      clockChanged: () => this.updateMco(),
      routingChanged: () => this.updateMco(),
    };
  },
  // ------------------------------------------------------------ circuit
  pinChanged(pin, state) {
    const old = this.gpio[pin];
    this.gpio[pin] = state;
    // Feature 57: plain writes of output pins are measured; a timer's averaged output is not.
    if (state.mode === 'OUTPUT' && !state.pwm) this.duty.level(pin, this.now, state.value ?? 0); else this.duty.clear(pin, this.now);
    if (state.pwm) { this.pwmMap.set(pin, state.pwm); this.pwmFrequency.set(pin, state.pwm.frequency); } else { this.pwmMap.delete(pin); this.pwmFrequency.delete(pin); }
    if (!this.soc || !this.pins.includes(pin)) return;
    if (old && old.mode === state.mode && old.value === state.value && old.openDrain === state.openDrain && old.pull === state.pull) return;
    if (pin === 'PA8') this.updateMco();
    if (!this.connected || this.connected.has(pin) || this.wave.channels.includes(pin)) {
      this.dirty = true;
      if (this.solves < this.solveBudget) this.changed(this.now);
    }
  },
  updateMco() {
    if (!this.soc?.rcc) return;
    const routed = this.soc.routedPins('MCO1').includes('PA8') && this.soc.rcc.mcoHz;
    if (routed) this.buses.clocks.set('PA8', this.soc.rcc.mcoHz); else this.buses.clocks.delete('PA8');
  },
  digitalIn(pin) {
    const g = this.gpio[pin];
    if (this.connected && !this.connected.has(pin) && g?.mode === 'OUTPUT' && !(g.openDrain && g.value > 0)) return g.value > 1.65 ? 1 : 0;
    this.solveIfDirty();
    const v = this.result?.voltage('signal:' + pin);
    return v == null ? null : v >= 1.65 ? 1 : 0;
  },
  /** The controllers that hear the bus now (running, not in a test mode), for the other boards and the node. */
  canControllers() {
    if (this.ra) return [];
    return [this.soc.can1, this.soc.can2].filter(can => can && can.clocked() && !can.initMode() && !(can.get(0) & 2) && !(can.get(0x1c) & (1 << 30))).map(can => ({ id: can.name, receive: frame => can.receive(frame) }));
  },
  canNode(can, frame) {
    const heard = this.canWires.hear(can.name, frame);
    // The controllers of the other STM32 boards on this bus (feature 66).
    if (heard) this.canWires.deliver(can.name, frame);
    this.traceCb({ micros: this.soc.nowUs(), protocol: 'CAN', message: `${can.name} TX ${this.canWires.text(frame)}${heard ? '' : ' · 트랜시버 없음 (ACK 없음)'}` });
    return heard;
  },
  // Latest camera frame for UI previews.
  cameraFrame() { const f = this.lastFrame; if (!f) return null; const rgba = this.frameRgba(); return rgba ? { width: f.width, height: f.height, format: f.format, rgba } : null; },
  i2sSamples(name, raw, rate) {
    const p = this.project.components.find(p => p.type === 'catalog_i2s' && this.buses.powered(p)); if (!p) return;
    input(raw); wasm.stm_i2s_heard(rate); const [frequency, rms, ...samples] = output();
    Object.assign(p.catalogState, { samples, rate, frames: (p.catalogState.frames || 0) + samples.length, at: this.now, until: this.now + samples.length / rate * 1e6, frequency, rms });
  },
  // ------------------------------------------------------------ SWV ITM printf
  itm(port, byte) {
    if (port !== 0) return;
    if (byte === 10) { this.print(this.itmLine.replace(/\r$/, '')); this.itmLine = ''; return; }
    this.itmLine += String.fromCharCode(byte);
    if (this.itmLine.length >= 512) { this.print(this.itmLine); this.itmLine = ''; }
  },
};
