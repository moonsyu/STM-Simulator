// The JavaScript face of a peripheral model that is on the Rust side (rust/stm-core/src/emu/periph.rs and
// emu/stm32, feature 62 stage 5 ③). `RustPeripheral` is a `Peripheral` whose registers (`r`) are a view of the
// model's, and whose `readReg`, `writeReg` and `reset` call it; a model's own methods are numbered calls. What the
// model asks of its chip (the time, a timed event, an interrupt line, another peripheral) comes back through the
// import `emu.soc` and is answered here from the `soc` of the model whose call is under way.
import { Peripheral } from './core.js';
import { wasm, owns, viewOf } from '../core.js';
import { rustTable, emuHost } from '../../rust-core.js';

// The names the two sides tell each other by number.
export const NAMES = rustTable('emu_periph_names');
const NAME_INDEX = new Map(NAMES.map((name, i) => [name, i]));
/** The number of a name, -1 when the Rust side does not know it. */
export const nameIndex = name => NAME_INDEX.get(name) ?? -1;

// The kinds of model (`KIND_*` of periph.rs).
export const KIND = { RCC: 0, RCC_F1: 1, FLASH: 2, PWR: 3, SYSCFG: 4, EXTI: 5, DBGMCU: 6, CRC: 7, IWDG: 8, WWDG: 9, TIMER: 10 };

// Whose call is under way (calls nest: a clock change inside RCC makes a timer ask RCC again).
let current = null;
let handles = 0;

export class RustPeripheral extends Peripheral {
  constructor(soc, name, kind, size = 0x400) {
    super(soc, name, size);
    this._ptr = owns(this, 'stm_periph_free', wasm.stm_periph_new(kind));
    this._events = new Map();
  }
  // The registers: the model's words (the base class's own array is not kept).
  get r() { return viewOf(this, 'r', Uint32Array, wasm.stm_periph_regs(this._ptr), this.size >> 2); }
  set r(_) { /* the base constructor's array */ }
  _in(call) { const before = current; current = this; try { return call(); } finally { current = before; } }
  reset() { if (this._ptr !== undefined) this._in(() => wasm.stm_periph_reset(this._ptr)); }
  readReg(off, size, shift) { return this._in(() => wasm.stm_periph_read_reg(this._ptr, off, size, shift)) >>> 0; }
  writeReg(off, value, mask, size) { this._in(() => wasm.stm_periph_write_reg(this._ptr, off, value, mask, size)); }
  /** A method of the model by its number. */
  call(method, a = 0, b = 0, c = 0) { return this._in(() => wasm.stm_periph_call(this._ptr, method, a, b, c)); }
  _event(n) { this._in(() => wasm.stm_periph_event(this._ptr, n)); }
}

// A timed event of a model: `kept` ones can be cancelled by their handle.
function timed(dev, make, n, kept) {
  if (!kept) { make(() => dev._event(n)); return 0; }
  const handle = ++handles;
  dev._events.set(handle, make(() => { dev._events.delete(handle); dev._event(n); }));
  return handle;
}
const OPS = [
  /* after */ (dev, soc, us, n, kept) => timed(dev, fn => soc.after(us, fn), n, kept),
  /* atUs */ (dev, soc, us, n, kept) => timed(dev, fn => soc.atUs(us, fn), n, kept),
  /* cancel */ (dev, soc, handle) => { dev._events.get(handle)?.cancel(); dev._events.delete(handle); return 0; },
  /* irq */ (dev, soc, name, key, active) => { soc.irq(NAMES[name], NAMES[key], !!active); return 0; },
  /* irqNumber */ (dev, soc, irq, key, active) => { soc.irqNumber(irq, NAMES[key], !!active); return 0; },
  /* setClock */ (dev, soc, address, count) => {
    const v = new Float64Array(wasm.memory.buffer, address, count);
    const clock = { sysclk: v[0], hclk: v[1], pclk1: v[2], pclk2: v[3], tim1: v[4], tim2: v[5], pll48: v[6] };
    if (count > 7) clock.adc = v[7];
    soc.setClock(clock); return 0;
  },
  /* mcoChanged */ (dev, soc) => { soc.mcoChanged?.(); return 0; },
  /* resetPeripheral */ (dev, soc, name) => { soc.resetPeripheral(NAMES[name]); return 0; },
  /* systemReset */ (dev, soc, reason) => { soc.systemReset(NAMES[reason]); return 0; },
  /* nowUs */ (dev, soc) => soc.nowUs(),
  /* event */ (dev, soc) => { soc.event?.(); return 0; },
  /* options.hse */ (dev, soc) => soc.options.hse !== false ? 1 : 0,
  /* pendingCsr */ (dev, soc) => { const v = soc.pendingCsr; soc.pendingCsr = undefined; return v === undefined || v === null ? NaN : v >>> 0; },
  /* lsiHz */ (dev, soc) => soc.lsiHz ?? NaN,
  /* clock.pclk1 */ (dev, soc) => soc.clock.pclk1,
  /* dbg.frozen */ (dev, soc, name) => soc.dbg?.frozen(NAMES[name]) ? 1 : 0,
  /* exti.routingChanged */ (dev, soc) => { soc.exti?.routingChanged(); return 0; },
  /* gpio[port].inputBit */ (dev, soc, port, n) => { const p = soc.gpio['ABCDEFGH'[port]]; return p ? p.inputBit(n) : -1; },
  /* syscfg.extiPort */ (dev, soc, n) => soc.syscfg.extiPort(n),
  /* exti log */ (dev, soc, line, level, source) => { if (dev.log.length < 200) dev.log.push({ line, level, us: soc.nowUs(), source: source < 0 ? dev._source : `P${'ABCDEFGH'[source >> 4]}${source & 15}` }); return 0; },
  /* now */ (dev, soc) => soc.now(),
  /* defer */ (dev, soc, n) => { soc.defer(() => dev._event(n)); return 0; },
  /* at */ (dev, soc, cycle, n, kept) => timed(dev, fn => soc.at(cycle, fn), n, kept),
  /* clock[field] */ (dev, soc, field) => soc.clock[CLOCK_FIELDS[field]],
  /* dmaPulse */ (dev, soc, which) => { soc.dmaPulse(`${dev.name}_${which ? 'CH' + which : 'UP'}`); return 0; },
  /* trigger */ (dev, soc, which) => { soc.trigger(`${dev.name}_${which ? 'CC' + which : 'TRGO'}`); return 0; },
  /* triggerWanted */ (dev, soc, which) => soc.triggerWanted(`${dev.name}_${which ? 'CC' + which : 'TRGO'}`) ? 1 : 0,
  /* afChanged */ (dev, soc, which) => { soc.afChanged(`${dev.name}_CH${(which & 3) + 1}${which & 4 ? 'N' : ''}`); return 0; },
  /* tiLevel */ (dev, soc, ch) => { const pin = soc.routedPins(`${dev.name}_CH${ch + 1}`)[0] ?? null; return pin ? (soc.digitalIn(pin) ?? 0) : 0; },
  /* options.pwmWaveform */ (dev, soc) => soc.options.pwmWaveform ? 1 : 0,
  /* halted */ (dev, soc) => soc.halted ? 1 : 0,
  /* dbg.frozen by number */ (dev, soc, name) => soc.dbg?.frozen(NAMES[name]) ? 1 : 0,
  /* irqNumber by key number */ (dev, soc, irq, key, active) => { soc.irqNumber(irq, NAMES[key], !!active); return 0; },
];
const CLOCK_FIELDS = ['sysclk', 'hclk', 'pclk1', 'pclk2', 'tim1', 'tim2', 'pll48', 'adc'];
emuHost.soc = (op, a, b, c) => OPS[op](current, current.soc, a, b, c);
