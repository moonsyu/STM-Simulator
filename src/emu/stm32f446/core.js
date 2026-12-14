// Shared building blocks for the STM32F446 peripheral models.
// Register files are word arrays; byte / half-word accesses are merged so that
// HAL's 8-bit DR accesses and bit-band read-modify-writes behave like hardware.

import { wasm, owns } from '../core.js';

export const bit = (value, n) => (value >>> n) & 1;
export const field = (value, shift, width) => (value >>> shift) & ((width >= 32 ? 0xffffffff : (1 << width) - 1) >>> 0);

export class Peripheral {
  constructor(soc, name, size = 0x400) {
    this.soc = soc;
    this.name = name;
    this.size = size;
    this.r = new Uint32Array(size >> 2);
  }
  // Clock gating: an unclocked peripheral reads as 0 and ignores writes (RM0390 6.3).
  clocked() { return this.soc.rcc ? this.soc.rcc.clockEnabled(this.name) : true; }
  read(offset, size = 4) {
    this.soc.sync();
    if (!this.clocked()) return 0;
    const reg = offset & ~3, shift = (offset & 3) * 8;
    const value = this.readReg(reg, size, shift) >>> 0;
    if (size === 4) return value;
    return (value >>> shift) & (size === 1 ? 0xff : 0xffff);
  }
  write(offset, value, size = 4) {
    this.soc.sync();
    if (!this.clocked()) return;
    const reg = offset & ~3, shift = (offset & 3) * 8;
    if (size === 4) { this.writeReg(reg, value >>> 0, 0xffffffff, size); return; }
    const mask = (((size === 1 ? 0xff : 0xffff) << shift) >>> 0);
    this.writeReg(reg, ((value << shift) >>> 0) & mask, mask, size);
  }
  readReg(off) { return this.r[off >> 2]; }
  writeReg(off, value, mask) { this.r[off >> 2] = this.merge(off, value, mask); }
  merge(off, value, mask) { return ((this.r[off >> 2] & ~mask) | (value & mask)) >>> 0; }
  get(off) { return this.r[off >> 2]; }
  set(off, value) { this.r[off >> 2] = value >>> 0; }
  setBits(off, bits) { this.r[off >> 2] = (this.r[off >> 2] | bits) >>> 0; }
  clearBits(off, bits) { this.r[off >> 2] = (this.r[off >> 2] & ~bits) >>> 0; }
  reset() { this.r.fill(0); }
}

// Timed callbacks keyed by absolute core cycle, and the time base of a chip (cycles ↔ µs across clock changes).
// The order of the events and the arithmetic of the time base are on the Rust side (rust/stm-core/src/emu/timecore.rs,
// feature 62 stage 5 ③). This class is their face: it keeps the function of each event under the event's number.
export class Scheduler {
  constructor(hz = 16e6) { this._ptr = owns(this, 'stm_time_free', wasm.stm_time_new(hz)); this.events = new Map(); }
  get size() { return wasm.stm_time_size(this._ptr); }
  at(cycle, fn, label = '') {
    const seq = wasm.stm_time_at(this._ptr, cycle), scheduler = this;
    const event = { at: Math.max(0, cycle), seq, fn, label, cancelled: false, cancel() { this.cancelled = true; if (scheduler.events.delete(seq)) wasm.stm_time_cancel(scheduler._ptr, seq); } };
    this.events.set(seq, event);
    return event;
  }
  next() { return wasm.stm_time_next(this._ptr); }
  // Fire every event due at or before `cycle`, in time order. Callbacks may schedule more.
  run(cycle, limit = 1e6) {
    let count = 0;
    for (;;) {
      const seq = wasm.stm_time_take(this._ptr, cycle);
      // -2: a million events of models on the Rust side were called in a row (they are called there; `seq` is an event
      // of this side).
      if (seq === -2) throw new Error('주변장치 이벤트가 너무 많습니다.');
      if (seq < 0) break;
      const event = this.events.get(seq); this.events.delete(seq);
      if (++count > limit) throw new Error('주변장치 이벤트가 너무 많습니다.');
      event.fn(event.at);
    }
    return count;
  }
  clear() { wasm.stm_time_clear(this._ptr); this.events.clear(); }
  // ---- the time base
  /** The cycles since the last reset, of the machine's count. */
  now(machineCycles) { return wasm.stm_time_now(this._ptr, machineCycles); }
  /** `now` when an event is due at or before it, -1 otherwise. */
  due(machineCycles) { return wasm.stm_time_due(this._ptr, machineCycles); }
  nowUs(cycle) { return wasm.stm_time_now_us(this._ptr, cycle); }
  cycleAtUs(us) { return wasm.stm_time_cycle_at_us(this._ptr, us); }
  /** The cycle an event asked for at `us` is put at. */
  cycleForUs(us) { return wasm.stm_time_cycle_for_us(this._ptr, us); }
  get segment() { const p = this._ptr; return { cycle: wasm.stm_time_get(p, 0), us: wasm.stm_time_get(p, 1), hz: wasm.stm_time_get(p, 2) }; }
  set segment({ cycle, us, hz }) { wasm.stm_time_segment(this._ptr, cycle, us, hz); }
  get offset() { return wasm.stm_time_get(this._ptr, 3); }
  set offset(v) { wasm.stm_time_set_offset(this._ptr, v); }
}

// Deterministic PRNG (mulberry32) for reproducible noise.
export function prng(seed = 1) {
  let a = seed >>> 0 || 1;
  return () => { a = (a + 0x6d2b79f5) >>> 0; let t = a; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
}
