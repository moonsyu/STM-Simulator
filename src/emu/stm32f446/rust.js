// The JavaScript face of a peripheral model that is on the Rust side (rust/stm-core/src/emu/periph.rs and
// emu/stm32, feature 62 stage 5 ③). `RustPeripheral` is a `Peripheral` whose registers (`r`) are a view of the
// model's, and whose `readReg`, `writeReg` and `reset` call it; a model's own methods are numbered calls. What the
// model asks of its chip (the time, a timed event, an interrupt line, another peripheral) comes back through the
// import `emu.soc` and is answered here from the `soc` of the model whose call is under way.
import { Peripheral } from './core.js';
import { wasm, owns, viewOf, faulted } from '../core.js';
import { rustTable, emuHost } from '../../rust-core.js';

// The names the two sides tell each other by number.
export const NAMES = rustTable('emu_periph_names');
const NAME_INDEX = new Map(NAMES.map((name, i) => [name, i]));
/** The number of a name, -1 when the Rust side does not know it. */
export const nameIndex = name => NAME_INDEX.get(name) ?? -1;
// What holds an interrupt line active is named by a key (soc.irqNumber(irq, key, active)); the chip's lines are kept on
// the Rust side by the number of the key. The names of NAMES have their own numbers; any other key gets the next.
const KEY_IDS = new Map(NAMES.map((name, i) => [name, i])), KEY_NAMES = [...NAMES];
export function keyId(key) {
  const name = String(key); let id = KEY_IDS.get(name);
  if (id === undefined) { id = KEY_NAMES.length; KEY_NAMES.push(name); KEY_IDS.set(name, id); }
  return id;
}
export const keyName = id => KEY_NAMES[id];

// The kinds of model (`KIND_*` of periph.rs).
export const KIND = { RCC: 0, RCC_F1: 1, FLASH: 2, PWR: 3, SYSCFG: 4, EXTI: 5, DBGMCU: 6, CRC: 7, IWDG: 8, WWDG: 9, TIMER: 10, DAC: 11, DMA: 12, DMA_F1: 13, ADC: 14, ADC_F1: 15, RTC: 16, RTC_F1: 17, BKP_F1: 18, AFIO: 19, FLASH_F1: 20, DBGMCU_F1: 21, PWR_F1: 22, USART: 23, SPI: 24, I2C: 25, CAN: 26, SDIO: 27, DCMI: 28, GPIO: 29, GPIO_F1: 30, ADC_COMMON: 31, RA_ELC: 32, RA_AGT: 33, RA_WDT: 34, RA_GPT: 35, RA_ADC: 36, RA_DTC: 37, RA_DMAC: 38, RA_RTC: 39, RA_SCI: 40, RA_SPI: 41, RA_IIC: 42, RA_FACI: 43, RA_CAN: 44, RA_USBFS: 45, RA_FILE: 46, RA_SYSTEM: 47, RA_ICU: 48, RA_PORTS: 49, RA_LPM: 50 };

// The class of each model on the Rust side, by the model's pointer: what a model asks of its chip is answered from its
// class and that class's `soc`. The Rust side says whose call is under way (calls nest: a clock change inside RCC makes
// a timer ask RCC again; the core reads a register by itself). A class is held weakly: it owns the model, not this table.
const FACES = new Map();
const gone = typeof FinalizationRegistry === 'function' ? new FinalizationRegistry(ptr => { if (FACES.get(ptr)?.deref() === undefined) FACES.delete(ptr); }) : null;
/** Makes the model of `kind` for `face` and answers its pointer. */
export function model(face, kind) {
  const ptr = owns(face, 'stm_periph_free', wasm.stm_periph_new(kind));
  FACES.set(ptr, new WeakRef(face)); gone?.register(face, ptr);
  return ptr;
}
let handles = 0;

export class RustPeripheral extends Peripheral {
  constructor(soc, name, kind, size = 0x400) {
    super(soc, name, size);
    this._ptr = model(this, kind);
    this._events = new Map();
  }
  // The registers: the model's words (the base class's own array is not kept).
  get r() { return viewOf(this, 'r', Uint32Array, wasm.stm_periph_regs(this._ptr), this.size >> 2); }
  set r(_) { /* the base constructor's array */ }
  _in(call) { return call(); }
  reset() { if (this._ptr !== undefined) this._in(() => wasm.stm_periph_reset(this._ptr)); }
  readReg(off, size, shift) { return this._in(() => wasm.stm_periph_read_reg(this._ptr, off, size, shift)) >>> 0; }
  writeReg(off, value, mask, size) { this._in(() => wasm.stm_periph_write_reg(this._ptr, off, value, mask, size)); }
  /** A method of the model by its number. */
  call(method, a = 0, b = 0, c = 0) { return this._in(() => wasm.stm_periph_call(this._ptr, method, a, b, c)); }
  _event(n) { this._in(() => wasm.stm_periph_event(this._ptr, n)); }
}

/** Runs `call`, a call of `dev`'s model (the Rust side keeps whose call is under way). */
export function within(dev, call) { return call(); }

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
  /* the model's own face */ (dev, soc, what, a, b) => dev._face(what, a, b),
  /* bus read */ (dev, soc, addr, size, guarded) => {
    const bus = soc.bus;
    try { return size === 4 ? bus.read32(addr) >>> 0 : size === 2 ? bus.read16(addr) : bus.read8(addr); }
    catch (e) { if (!guarded || e?.constructor?.name !== 'BusFaultSignal') throw e; return -1; }
  },
  /* bus write */ (dev, soc, addr, value, sizeAndGuard) => {
    const bus = soc.bus, size = sizeAndGuard & 0xff;
    try { if (size === 4) bus.write32(addr, value | 0); else if (size === 2) bus.write16(addr, value & 0xffff); else bus.write8(addr, value & 0xff); return 0; }
    catch (e) { if (!(sizeAndGuard & 0x100) || e?.constructor?.name !== 'BusFaultSignal') throw e; return 1; }
  },
  /* dmaKick */ (dev, soc) => { soc.dmaKick(); return 0; },
  /* gpio[port].publish */ (dev, soc, port, mask) => { soc.gpio?.['ABCDEFGH'[port]]?.publish(mask); return 0; },
  /* triggersChanged */ (dev, soc) => { soc.triggersChanged?.(); return 0; },
  /* dmaPulse by name number */ (dev, soc, name) => { soc.dmaPulse(NAMES[name]); return 0; },
  /* options */ (dev, soc, which) => which === 0 ? soc.options.temperature ?? 25 : which === 1 ? soc.options.vbat ?? 3.3 : soc.options.adcNoise ?? 0,
  /* analogIn of an ADC channel */ (dev, soc, channel) => soc.analogIn(ADC_PINS[channel]) ?? 0,
  /* signals.random */ (dev, soc) => soc.signals.random(),
  /* dmaLine */ (dev, soc, active) => { soc.dmaLine(dev.name, !!active); return 0; },
  /* dmaLineActive */ (dev, soc) => soc.dmaLineActive(dev.name) ? 1 : 0,
  /* dmaRemaining */ (dev, soc) => soc.dmaRemaining(dev.name),
  /* irqNumber keyed by the model's name */ (dev, soc, irq, active) => { soc.irqNumber(irq, dev.name, !!active); return 0; },
  /* rcc.get */ (dev, soc, off) => soc.rcc.get(off) >>> 0,
  /* exti.input */ (dev, soc, line, level, source) => { soc.exti?.input(line, level, EXTI_SOURCES[source]); return 0; },
  /* pwr.backupAccess */ (dev, soc) => soc.pwr?.backupAccess ? 1 : 0,
  /* the pin remaps changed */ (dev, soc) => { soc.routingChanged(); soc.republishAll(); return 0; },
  /* dmaLine of the model's TX / RX request */ (dev, soc, suffix, active) => { soc.dmaLine(dev.name + (suffix ? '_RX' : '_TX'), !!active); return 0; },
  /* dmaRemaining of the model's TX / RX request */ (dev, soc, suffix) => soc.dmaRemaining(dev.name + (suffix ? '_RX' : '_TX')),
  /* serviceDma */ (dev, soc) => { soc.serviceDma(); return 0; },
];
// What the EXTI log calls an input the RTC models raise.
const EXTI_SOURCES = [undefined, 'RTC alarm A', 'RTC alarm B', 'RTC alarm'];
// The pins of the ADC channels 0..15.
export const ADC_PINS = ['PA0', 'PA1', 'PA2', 'PA3', 'PA4', 'PA5', 'PA6', 'PA7', 'PB0', 'PB1', 'PC0', 'PC1', 'PC2', 'PC3', 'PC4', 'PC5'];
// The triggers the DAC and ADC models select by number, as the names the chip calls them.
export const TABLES = rustTable('emu_stm32_tables');
const CLOCK_FIELDS = ['sysclk', 'hclk', 'pclk1', 'pclk2', 'tim1', 'tim2', 'pll48', 'adc'];
// A question asked while the core reads or writes a register by itself carries NATIVE_CALL: no JavaScript frame is
// between the core and the model then, so a bus or core fault the answer ends in is left for the core (as the bus
// leaves the fault of an access) and the model is told the access failed.
const NATIVE_CALL = 0x100, BUS_READ = 34, BUS_WRITE = 35;
emuHost.soc = (ptr, op, a, b, c) => {
  const dev = FACES.get(ptr)?.deref();
  if (!(op & NATIVE_CALL)) return OPS[op](dev, dev.soc, a, b, c);
  op &= ~NATIVE_CALL;
  try { return OPS[op](dev, dev.soc, a, b, c); }
  catch (e) { faulted(e); return op === BUS_READ ? -1 : op === BUS_WRITE ? 1 : 0; }
};
