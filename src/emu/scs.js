// System Control Space and Private Peripheral Bus (0xE000_0000..0xE00F_FFFF): the NVIC (exception state), SCB,
// SysTick, DWT, ITM, CoreDebug and the FPU control registers. They are on the Rust side
// (rust/stm-core/src/emu/scs.rs; feature 62 stage 5); these classes are their JavaScript faces: the registers are
// fields that read and write the Rust state, the methods call it.
import { wasm, LAYOUT, defineFields, owns, hosted } from './core.js';

export const EXC_RESET = 1;
export const EXC_NMI = 2;
export const EXC_HARDFAULT = 3;
export const EXC_MEMMANAGE = 4;
export const EXC_BUSFAULT = 5;
export const EXC_USAGEFAULT = 6;
export const EXC_SVCALL = 11;
export const EXC_DEBUGMON = 12;
export const EXC_PENDSV = 14;
export const EXC_SYSTICK = 15;
export const NUM_IRQ = 96;
export const NUM_EXC = 16 + NUM_IRQ;
export const PRIO_BITS = 4;

// CFSR bits
export const CFSR = {
  IACCVIOL: 1 << 0, DACCVIOL: 1 << 1, MUNSTKERR: 1 << 3, MSTKERR: 1 << 4, MLSPERR: 1 << 5, MMARVALID: 1 << 7,
  IBUSERR: 1 << 8, PRECISERR: 1 << 9, IMPRECISERR: 1 << 10, UNSTKERR: 1 << 11, STKERR: 1 << 12, LSPERR: 1 << 13, BFARVALID: 1 << 15,
  UNDEFINSTR: 1 << 16, INVSTATE: 1 << 17, INVPC: 1 << 18, NOCP: 1 << 19, UNALIGNED: 1 << 24, DIVBYZERO: 1 << 25,
};

// Which exceptions are active and pending and their priorities, by exception number (IRQn + 16). An Nvic is part of a
// Scs; one made alone has a Scs of its own on the Rust side.
export class Nvic {
  constructor(scsPtr) {
    this._ptr = scsPtr ?? owns(this, 'stm_emu_scs_free', wasm.stm_emu_scs_new());
    this.cpu = null;
  }

  reset() { wasm.stm_emu_nvic_reset(this._ptr); }
  setPriGroup(g) { wasm.stm_emu_nvic_set_pri_group(this._ptr, g); }
  groupPri(p) { return wasm.stm_emu_nvic_group_pri(this._ptr, p); }

  // ---- for the peripheral models ----
  setPending(irq) { wasm.stm_emu_nvic_set_pending(this._ptr, irq); }
  clearPending(irq) { wasm.stm_emu_nvic_clear_pending(this._ptr, irq); }
  setLine(irq, active) { wasm.stm_emu_nvic_set_line(this._ptr, irq, active ? 1 : 0); }
  isPending(irq) { return !!this.pending[irq + 16]; }
  isActive(irq) { return !!this.active[irq + 16]; }
  isEnabled(irq) { return !!this.enabled[irq + 16]; }
  setPendingExc(n) { wasm.stm_emu_nvic_set_pending_exc(this._ptr, n); }
  clearPendingExc(n) { wasm.stm_emu_nvic_clear_pending_exc(this._ptr, n); }
  setEnabled(n, on) { wasm.stm_emu_nvic_set_enabled(this._ptr, n, on ? 1 : 0); }
  setPriority(n, p) { wasm.stm_emu_nvic_set_priority(this._ptr, n, p); }
  activate(n) { wasm.stm_emu_nvic_activate(this._ptr, n); }
  deactivate(n) { wasm.stm_emu_nvic_deactivate(this._ptr, n); }
  activeGroupPri() { return this._activeGroup; }
  /** The pending exception of the highest priority (enabled ones only, unless told); 0 when there is none. */
  bestPending(includeDisabled = false) { return wasm.stm_emu_nvic_best_pending(this._ptr, includeDisabled ? 1 : 0); }
  anyExternalPending() { return wasm.stm_emu_nvic_any_external_pending(this._ptr) !== 0; }
}
defineFields(Nvic.prototype, LAYOUT.nvic);

// The registers this model only keeps (`dwtRegs`, `misc`): read from the Rust side.
const kept = (scs, dwt) => ({ get: (offset) => wasm.stm_emu_scs_misc(scs._ptr, dwt, offset) >>> 0 || undefined });

// The PPB device: bus.map(0xE0000000, 0x100000, scs, 'PPB')
export class Scs {
  constructor(machine) {
    this.machine = machine;
    this._ptr = owns(this, 'stm_emu_scs_free', wasm.stm_emu_scs_new());
    // What the Rust side asks back during a call (ITM bytes, a reset request, the clock); a Cpu made with this Scs
    // adds itself and its bus.
    this._host = { bus: null, cpu: null, machine };
    this.nvic = new Nvic(this._ptr);
    this.cpu = null;
    this.dwtRegs = kept(this, 1);
    this.misc = kept(this, 0);
  }

  reset() {
    wasm.stm_emu_scs_reset(this._ptr);
    if (this.cpu) this.cpu.scsChanged();
  }

  get sleepOnExit() { return (this.scr & 2) !== 0; }
  get sevOnPend() { return (this.scr & 0x10) !== 0; }

  // ---- SysTick ----
  // As a device of a machine the timers are brought to the machine's cycle count: the Rust side keeps where they were
  // (`cpu.runSlices` brings them on too, so the cycles the machine counted since its own last tick are not the measure).
  tick(cycles, machine) { if (machine) wasm.stm_emu_scs_sync(this._ptr, machine.cycles); else wasm.stm_emu_scs_tick(this._ptr, cycles); }
  /** Core cycles (absolute) until the next SysTick interrupt. */
  nextEvent(machine) { return wasm.stm_emu_scs_next_event(this._ptr, machine.cycles); }

  // ---- the bus interface ----
  read(offset, size) { return hosted(this._host, () => wasm.stm_emu_scs_read(this._ptr, offset, size)) >>> 0; }
  peek(offset, size) { return hosted(this._host, () => wasm.stm_emu_scs_peek(this._ptr, offset, size)) >>> 0; }
  write(offset, value, size) { hosted(this._host, () => wasm.stm_emu_scs_write(this._ptr, offset, value, size)); }
  read32(off) { return hosted(this._host, () => wasm.stm_emu_scs_read32(this._ptr, off)) >>> 0; }
  write32(off, v, mask, size) { hosted(this._host, () => wasm.stm_emu_scs_write32(this._ptr, off, v, mask, size)); }

  /** ITM switched on as a SWV debugger would (a debugger being connected). */
  enableSwv() { wasm.stm_emu_scs_enable_swv(this._ptr); }
}
defineFields(Scs.prototype, LAYOUT.scs);
