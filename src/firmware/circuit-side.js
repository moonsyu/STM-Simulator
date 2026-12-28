// Methods of FirmwareSession: solving the circuit when a pin or a part changed, and moving the parts with time.
import { rustFn } from '../rust-core.js';
import { LCDController } from '../lcd.js';

// Runs a compiled ARM ELF on the emulated NUCLEO-F446RE / NUCLEO-F103RB (by the project's MCU family) and connects its pins
// to the same circuit engine and device models used by SimulationSession.
// Drop-in for SimulationSession from app.js's point of view.
export const STATIC_TYPES = new Set(['resistor', 'led', 'button', 'potentiometer', 'rgb', 'sevenseg', 'diode', 'ldr', 'ntc', 'slide', 'i2c', 'spi', 'uart', 'lcd', 'sht31', 'mpu6050', 'oled', 'tft', 'matrix', 'joystick', 'relay', 'temperature', 'buzzer', 'pir', 'catalog_i2c', 'catalog_spi', 'catalog_analog', 'catalog_switch', 'breadboard', 'catalog_can', 'catalog_i2s']);

export const circuitSide={
  solveIfDirty() { if (this.dirty && this.soc && !this.solving) this.changed(this.now); },
  computeConnected() {
    const r = this.result; if (!r?.uf?.parent) { this.connected = null; return; }
    const root = id => r.uf.find(id), parts = new Set();
    for (const key of r.uf.parent.keys()) if (key.startsWith('part:')) parts.add(root(key));
    this.connected = new Set(rustFn('connected_pins', { roots: [...parts, ...['3V3', '5V', 'GND'].map(s => root('signal:' + s))], pins: this.pins.map(p => [p, root('signal:' + p)]), board: [...this.boardPins] }));
  },
  enrich(micros) {
    this.singleWire.update(this.project, this.result, micros, this.runtime);
    this.passiveBuzzers.update(this.project, this.result, micros);
    if (!this.result || this.result.fault) return;
    this.sensors.update(this.project, this.result, micros);
    for (const p of this.project.components.filter(p => p.type === 'lcd')) { if (!this.lcds.has(p.id)) this.lcds.set(p.id, new LCDController()); const lcd = this.lcds.get(p.id).update(p, this.result, micros); this.result.parts[p.id] = { ...this.result.parts[p.id], lcd }; }
    this.motion.update(this.project, this.result, micros, this.runtime, us => this.changed(us));
    this.buses.update(this.result); this.catalogMotion.update(this.project, this.result, micros, this.runtime); this.wave.record(micros, this.result); this.vars.record(micros, name => this.readVariable(name)); this.wireless.advance(micros, this.result, this);
    for (const p of this.project.components) if (p.type === 'catalog_singlewire' && p.catalogState) this.singleWireDrive(p);
    for (const d of this.circuit.drivers) d.decorate?.(this.result);
  },
  singleWireDrive() { /* catalog single-wire devices pull the line through catalogState; the engine reads it */ },
  solve(next) {
    this.solves++;
    return this.circuit.solve(this.project, this.gpio, this.pressed, next, this.sensors.echoHigh(next * 1000), this.motion.signals);
  },
  advance(micros) {
    const target = micros / 1000; if (target < this.integrated) return;
    if (this.integrated < 0) { this.result = this.solve(0); this.integrated = 0; this.computeConnected(); this.enrich(0); }
    let count = 0;
    while (target - this.integrated > 1e-8) {
      if (++count > 20000) throw new Error('회로 시간 간격이 너무 큽니다.');
      const next = Math.min(target, this.integrated + this.stepMs);
      this.result = this.solve(next); this.integrated = next; this.enrich(next * 1000);
      if (this.result.fault) throw new Error(this.result.warnings[0] || '회로 해석 오류');
    }
    this.time = Math.max(this.time, target);
  },
  changed(micros = this.now) {
    if (this.solving) { this.dirty = true; return this.result; }
    this.solving = true;
    try {
      this.advance(micros);
      this.solves++;
      this.result = this.circuit.hold(this.project, this.gpio, this.pressed, this.sensors.echoHigh(micros), this.motion.signals);
      this.dirty = false;
      this.enrich(micros);
      if (this.result.fault) throw new Error(this.result.warnings[0] || '회로 해석 오류');
    } finally { this.solving = false; }
    this.soc?.inputsUpdated();
    return this.result;
  },
};
