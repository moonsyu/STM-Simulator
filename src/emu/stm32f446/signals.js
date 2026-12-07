import { wasm, owns } from '../core.js';

// Bit-level logic timelines for protocol pins (UART TX/RX, I²C SDA/SCL,
// SPI SCK/MOSI/MISO/NSS, USART CK) plus optional GPIO recording.
//
//   session.signals.channels()                     -> [{name, protocol, pins}]
//   session.signals.samples(channel, fromUs, toUs) -> [[us, level], ...]
//   session.signals.decode(channel, protocol, opts)-> decoded frames
//   project.simulation.noise = {enabled, bitErrorRate, glitchRate, jitterNs, seed}
//
// Noise is applied to the produced waveforms, and receivers decode those
// waveforms, so corrupted bits really reach the firmware (framing / parity
// errors, wrong I²C addresses → NACK, flipped SPI data).
//
// The edges of a line, the noise source, the waveforms and the decoders are on the Rust side
// (rust/stm-core/src/emu/stm32/signals.rs, feature 62 stage 5 ③). The classes here keep what the other code holds:
// a line's name, identity and the fields hung on it, the lines by name, the logic-analyzer channels, the receivers.

// Numbers in the WebAssembly memory: what a call answers in more than one number, and what it takes as a list.
const numbers = (address, count) => new Float64Array(wasm.memory.buffer, address, count);
const output = count => numbers(wasm.stm_sig_output(), count);
function input(values) { numbers(wasm.stm_sig_input(values.length), values.length).set(values); }
const PARITY = parity => parity === 'none' ? 0 : parity === 'even' ? 1 : 2;

export class Line {
  constructor(name, idle = 1, limit = 50000) {
    this.name = name;
    this._ptr = owns(this, 'stm_line_free', wasm.stm_line_new(idle, limit));
    this.protocol = null;
  }
  get idle() { return wasm.stm_line_get(this._ptr, 0); }
  set idle(v) { wasm.stm_line_set(this._ptr, 0, v); }
  get limit() { return wasm.stm_line_get(this._ptr, 1); }
  set limit(v) { wasm.stm_line_set(this._ptr, 1, v); }
  // Where the last driven cell ends (µs).
  get end() { return wasm.stm_line_get(this._ptr, 2); }
  set end(v) { wasm.stm_line_set(this._ptr, 2, v); }
  get dropped() { return wasm.stm_line_get(this._ptr, 3); }
  set dropped(v) { wasm.stm_line_set(this._ptr, 3, v); }
  // The edges as [[us, level], …]: a copy; assigning a list replaces them.
  get edges() {
    const n = wasm.stm_line_len(this._ptr), v = numbers(wasm.stm_line_edges(this._ptr), n * 2), out = new Array(n);
    for (let i = 0; i < n; i++) out[i] = [v[2 * i], v[2 * i + 1]];
    return out;
  }
  set edges(list) {
    const v = numbers(wasm.stm_line_resize(this._ptr, list.length), list.length * 2);
    for (let i = 0; i < list.length; i++) { v[2 * i] = list[i][0]; v[2 * i + 1] = list[i][1]; }
  }
  // Append a level from time t (µs). Edges must be appended in time order;
  // an edge earlier than the last one truncates the future (re-drive).
  push(t, level) { wasm.stm_line_push(this._ptr, t, level); }
  levelAt(t) { return wasm.stm_line_level_at(this._ptr, t); }
  // First edge with time > t.
  nextEdgeAfter(t) {
    const i = wasm.stm_line_next_edge(this._ptr, t);
    if (i < 0) return null;
    const v = numbers(wasm.stm_line_edges(this._ptr) + i * 16, 2);
    return [v[0], v[1]];
  }
  samples(from = -Infinity, to = Infinity) {
    const n = wasm.stm_line_samples(this._ptr, from, to), v = output(n), out = [];
    for (let i = 0; i < n; i += 2) out.push([v[i], v[i + 1]]);
    return out;
  }
}

const DEFAULT_NOISE = { enabled: false, bitErrorRate: 0, glitchRate: 0, jitterNs: 0, seed: 1 };
const clamp01 = v => Math.max(0, Math.min(1, Number(v) || 0));
export function normalizeNoise(cfg = {}) {
  const c = { ...DEFAULT_NOISE, ...(cfg || {}) };
  return { enabled: !!c.enabled, bitErrorRate: clamp01(c.bitErrorRate), glitchRate: clamp01(c.glitchRate), jitterNs: Math.max(0, Number(c.jitterNs) || 0), seed: (Number(c.seed) >>> 0) || 1 };
}

// UI contract (logic analyzer):
//   channels() -> [{id,label,protocol,lines:[{id,label}]}]
//   samples(lineId, fromUs, toUs) -> [[fromUs, level], ...edges] (≤ 20000 points)
//   decode(channelId) -> [{startUs, endUs, label, error?}]
//   noise() / setNoise(cfg) / now() / record(pins)
export class Signals {
  constructor(noise = {}, now = () => 0) {
    this._ptr = owns(this, 'stm_signals_free', wasm.stm_signals_new());
    this.lines = new Map(); this.receivers = new Set(); this.channelMap = new Map(); this.frames = new Map();
    this.nowFn = now; this.recording = new Set();
    this.setNoise(noise);
  }
  get stats() { return { corruptedBits: wasm.stm_signals_stat(this._ptr, 0), glitches: wasm.stm_signals_stat(this._ptr, 1) }; }
  // The random source starts again from the seed.
  setNoise(cfg = {}) {
    const c = this.noiseCfg = normalizeNoise(cfg);
    wasm.stm_signals_noise(this._ptr, c.enabled ? 1 : 0, c.bitErrorRate, c.glitchRate, c.jitterNs, c.seed);
    const { seed, ...rest } = c; return { ...rest };
  }
  configure(cfg) { return this.setNoise(cfg); }
  noise() { const { seed, ...rest } = this.noiseCfg; return { ...rest }; }
  now() { return this.nowFn(); }
  line(name, idle = 1) { let l = this.lines.get(name); if (!l) { l = new Line(name, idle); this.lines.set(name, l); } return l; }
  get active() { return this.noiseCfg.enabled; }
  random() { return wasm.stm_signals_random(this._ptr); }
  flip() { return wasm.stm_signals_hit(this._ptr, 0) !== 0; }
  glitch() { return wasm.stm_signals_hit(this._ptr, 1) !== 0; }
  jitter() { return wasm.stm_signals_jitter(this._ptr); }
  // Drive a sequence of [durationUs, level] bit cells from t0, with noise.
  drive(line, t0, cells, { noisy = true } = {}) {
    const flat = new Array(cells.length * 2);
    for (let i = 0; i < cells.length; i++) { flat[2 * i] = cells[i][0]; flat[2 * i + 1] = cells[i][1]; }
    input(flat);
    const t = wasm.stm_signals_drive(this._ptr, line._ptr, t0, cells.length, noisy ? 1 : 0);
    for (const r of this.receivers) r.poke(line);
    return t;
  }
  // UART frame: start, data LSB first (parity already inside `value`), stop.
  uartFrame(line, t0, value, { baud, dataBits = 8, stopBits = 1, parity = 'none' }) {
    line.protocol ??= 'uart';
    line.uart = { baud, dataBits: parity !== 'none' ? dataBits - 1 : dataBits, parity, stopBits };
    const t = wasm.stm_signals_uart_frame(this._ptr, line._ptr, t0, value, baud, dataBits, stopBits);
    for (const r of this.receivers) r.poke(line);
    return t;
  }
  annotate(name, frame) { let list = this.frames.get(name); if (!list) { list = []; this.frames.set(name, list); } list.push(frame); if (list.length > 4000) list.splice(0, 1000); }
  // Register / refresh a logic-analyzer channel.
  channel(id, label, protocol, lines, opts = {}) {
    const old = this.channelMap.get(id);
    if (old && old.lines.length === lines.length && old.lines.every((l, i) => l.id === lines[i].id)) { Object.assign(old.opts, opts); return old; }
    const ch = { id, label, protocol, lines: lines.filter(l => l.id), opts: { ...opts } };
    this.channelMap.set(id, ch); return ch;
  }
  // GPIO-level recording for arbitrary pins (logic analyzer 'gpio' channels).
  record(pins = []) {
    this.recording = new Set(pins);
    for (const pin of pins) this.channel('gpio:' + pin, pin, 'gpio', [{ id: 'gpio:' + pin, label: pin }]);
    return [...this.recording];
  }
  gpio(pin, us, level) { if (this.recording.has(pin)) { const l = this.line('gpio:' + pin, level); l.protocol ??= 'gpio'; l.push(us, level); } }
  channels() { return [...this.channelMap.values()].map(c => ({ id: c.id, label: c.label, protocol: c.protocol, lines: c.lines.map(l => ({ id: l.id, label: l.label })) })); }
  samples(lineId, fromUs = 0, toUs = Infinity, cap = 20000) {
    const out = this.line(lineId).samples(fromUs, toUs);
    return out.length > cap ? out.slice(0, cap) : out;
  }
  // What the decoders found, as the logic analyzer shows it.
  decode(channelId, opts = {}) {
    const ch = this.channelMap.get(channelId);
    if (!ch) return [];
    const o = { ...ch.opts, ...opts }, L = role => { const l = ch.lines.find(x => x.role === role) ?? null; return l ? this.line(l.id) : null; };
    if (ch.protocol === 'uart') {
      const line = this.line(ch.lines[0].id), cfg = { ...(line.uart || {}), ...o };
      const bitUs = 1e6 / (cfg.baud || 115200), n = (cfg.dataBits ?? 8) + (cfg.parity && cfg.parity !== 'none' ? 1 : 0);
      return decodeUart(line, cfg).map(f => ({ startUs: f.t, endUs: f.t + (n + 2) * bitUs, label: (f.char ? `${f.char} ` : '') + `(0x${f.value.toString(16).padStart(2, '0').toUpperCase()})`, value: f.value, ...(f.framingError ? { error: '프레이밍 오류' } : f.parityError ? { error: '패리티 오류' } : f.noise ? { error: '잡음 감지' } : {}) }));
    }
    if (ch.protocol === 'i2c') {
      const out = [];
      for (const f of decodeI2c(L('sda'), L('scl'))) {
        if (f.type === 'stop') { out.push({ startUs: f.t, endUs: f.t, label: 'STOP' }); continue; }
        out.push({ startUs: f.t, endUs: f.t, label: 'START' });
        f.bytes.forEach((b, i) => {
          const label = i === 0 ? `0x${(b.value >> 1).toString(16).padStart(2, '0')} ${b.value & 1 ? 'R' : 'W'} ${b.ack ? 'ACK' : 'NACK'}` : `0x${b.value.toString(16).padStart(2, '0')} ${b.ack ? 'ACK' : 'NACK'}`;
          out.push({ startUs: b.start, endUs: b.t, label, value: b.value, ...(i === 0 && !b.ack ? { error: '주소 NACK' } : {}) });
        });
      }
      return out;
    }
    if (ch.protocol === 'spi' || ch.protocol === 'usart-sync') {
      const sync = ch.protocol === 'usart-sync';
      return decodeSpi(L(sync ? 'ck' : 'sck'), L(sync ? 'tx' : 'mosi'), L(sync ? 'rx' : 'miso'), L('nss'), { ...o, lsbFirst: sync ? true : o.lsbFirst }).map(f => ({ startUs: f.t, endUs: f.end, label: `MOSI 0x${f.mosi.toString(16).padStart(2, '0').toUpperCase()} / MISO 0x${f.miso.toString(16).padStart(2, '0').toUpperCase()}`, mosi: f.mosi, miso: f.miso }));
    }
    if (ch.protocol === 'gpio') { const e = this.line(ch.lines[0].id).edges; return e.map(([t, l], i) => ({ startUs: t, endUs: e[i + 1]?.[0] ?? t, label: l ? 'HIGH' : 'LOW' })); }
    return [];
  }
}

// ----------------------------------------------------------------- decoders
// The frames of a line read as UART: [{t, value, char, framingError, parityError, noise}].
export function decodeUart(line, { baud = 115200, dataBits = 8, parity = 'none', stopBits = 1, from = -Infinity, to = Infinity } = {}) {
  const n = wasm.stm_sig_decode_uart(line._ptr, baud, dataBits, PARITY(parity), stopBits, from, to), v = output(n), out = [];
  for (let i = 0; i < n; i += 3) {
    const value = v[i + 1], flags = v[i + 2];
    out.push({ t: v[i], value, char: value >= 32 && value < 127 ? String.fromCharCode(value) : null, framingError: !!(flags & 1), parityError: !!(flags & 2), noise: !!(flags & 4) });
  }
  return out;
}
// Starts (with their bytes) and stops: [{t, type: 'start', bytes: [{start, t, value, ack}]}, {t, type: 'stop'}].
export function decodeI2c(sda, scl) {
  const n = wasm.stm_sig_decode_i2c(sda._ptr, scl._ptr), v = output(n), out = [];
  for (let i = 0; i < n;) {
    if (v[i] === 1) { out.push({ t: v[i + 1], type: 'stop' }); i += 2; continue; }
    const frame = { t: v[i + 1], type: 'start', bytes: [] }, count = v[i + 2]; i += 3;
    for (let b = 0; b < count; b++, i += 4) frame.bytes.push({ start: v[i], t: v[i + 1], value: v[i + 2], ack: v[i + 3] !== 0 });
    out.push(frame);
  }
  return out;
}
// The words clocked on a bus: [{t, end, mosi, miso}].
export function decodeSpi(sck, mosi, miso, nss, { cpol = 0, cpha = 0, bits = 8, lsbFirst = false } = {}) {
  if (!sck || !mosi) return [];
  const n = wasm.stm_sig_decode_spi(sck._ptr, mosi._ptr, miso ? miso._ptr : 0, nss ? nss._ptr : 0, cpol, cpha, bits, lsbFirst ? 1 : 0), v = output(n), out = [];
  for (let i = 0; i < n; i += 4) out.push({ t: v[i], end: v[i + 1], mosi: v[i + 2], miso: v[i + 3] });
  return out;
}

// Asynchronous receiver that decodes frames from a set of source lines.
// `sources()` returns the lines electrically connected to its input.
export class UartReceiver {
  constructor(signals, scheduler, { sources, config, onFrame, onIdle }) {
    this.signals = signals; this.scheduler = scheduler; this.sources = sources; this.config = config; this.onFrame = onFrame; this.onIdle = onIdle;
    this.scanFrom = 0; this.pending = null; this.enabled = true; this.idleEvent = null;
    signals.receivers.add(this);
  }
  dispose() { this.signals.receivers.delete(this); this.pending?.cancel(); this.idleEvent?.cancel(); }
  level(lines, t) { for (const l of lines) if (!l.levelAt(t)) return 0; return 1; }
  start(fromUs) { this.scanFrom = Math.max(this.scanFrom, fromUs); this.scan(); }
  poke(line) { if (!this.enabled || this.pending) return; const lines = this.sources(); if (lines.includes(line)) this.scan(lines); }
  scan(lines = this.sources()) {
    if (!this.enabled || this.pending || !lines.length) return;
    const cfg = this.config(); if (!cfg) return;
    // The next falling edge of the lines together, and how far the search went.
    input(lines.map(l => l._ptr));
    wasm.stm_sig_scan(lines.length, this.scanFrom);
    const [edge, t] = output(2);
    if (Number.isNaN(edge)) { this.scanFrom = Math.max(this.scanFrom, t); return; }
    const bit = 1e6 / cfg.baud, n = cfg.dataBits, decodeAt = edge + (n + 1 + 9 / 16) * bit + 1e-3;
    this.pending = this.scheduler.atUs(decodeAt, () => {
      this.pending = null;
      const lines2 = this.sources(), c = this.config();
      if (!c) return;
      const f = sampleFrame(lines2, edge, c);
      this.scanFrom = f.end;
      if (!f.falseStart) {
        this.onFrame(f, edge);
        this.idleEvent?.cancel();
        if (this.onIdle) this.idleEvent = this.scheduler.atUs(f.stopEnd + (n + 2) * bit, () => { this.idleEvent = null; let busy = false; for (const l of this.sources()) { const e = l.nextEdgeAfter(f.end); if (e && e[0] < f.stopEnd + (n + 2) * bit) busy = true; } if (!busy) this.onIdle(); });
      }
      this.scan();
    });
  }
}
// One UART frame from a falling edge on the lines together (low when any of them is).
function sampleFrame(lines, t0, { baud, dataBits = 8, parity = 'none', stopBits = 1 }) {
  input(lines.map(l => l._ptr));
  wasm.stm_sig_sample(lines.length, t0, baud, dataBits, PARITY(parity), stopBits);
  const v = output(7);
  if (v[0]) return { falseStart: true, end: v[5] };
  return { value: v[1], framingError: !!v[2], parityError: !!v[3], noise: !!v[4], end: v[5], stopEnd: v[6] };
}
