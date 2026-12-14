// ARM Cortex-M4 (ARMv7E-M) core: Thumb / Thumb-2, the DSP extension, FPv4-SP and the exception model. The core runs
// on the Rust side (rust/stm-core/src/emu/cpu.rs, exec.rs, fp.rs; feature 62 stage 5); this class is its JavaScript
// face: the registers and flags are fields that read and write the Rust state, the methods call it.

import { BusFaultSignal } from './bus.js';
import { wasm, LAYOUT, defineFields, owns, hosted, faultClasses } from './core.js';

export class FaultSignal {
  constructor(exc, bits, addr) {
    this.exc = exc;
    this.bits = bits >>> 0;
    this.addr = addr;
  }
}
faultClasses(BusFaultSignal, FaultSignal);

export const STOP = { CYCLES: 0, SLEEP: 1, BREAK: 2, BKPT: 3, LOCKUP: 4, EXIT: 5, RESET: 6, HALT: 7 };

const LOCKUP_MESSAGES = [null, '리셋 벡터를 읽을 수 없습니다', '벡터 테이블을 읽을 수 없습니다'];
// The fault an instruction of `step()` ended in: the Rust side keeps it until `handleSignal` takes it.
const STEP_FAULT = Symbol('fault of a step');

export class Cpu {
  constructor(bus, scs, machine) {
    this.bus = bus;
    this.scs = scs;
    this.nvic = scs.nvic;
    this.machine = machine;
    this._ptr = owns(this, 'stm_emu_cpu_free', wasm.stm_emu_cpu_new(bus._ptr, scs._ptr));
    scs.cpu = this;
    this.nvic.cpu = this;
    // What the Rust side asks back during a call: memory outside its own, BKPT, waking, and the machine's callbacks.
    this._host = scs._host;
    this._host.bus = bus;
    this._host.cpu = this;
    this._host.machine = machine ?? this._host.machine;
    this.breakpoints = new Set();
    this.onBkpt = null; // (imm) => true (go on) | false (stop)
  }

  _clearState() { wasm.stm_emu_cpu_clear(this._ptr); }

  scsChanged() {}

  reset() { hosted(this._host, () => wasm.stm_emu_cpu_reset(this._ptr)); }

  // ---- state ----
  get privileged() { return this.ipsr !== 0 || (this.control & 1) === 0; }
  getAPSR() { return wasm.stm_emu_cpu_apsr(this._ptr) >>> 0; }
  getXPSR() { return wasm.stm_emu_cpu_xpsr(this._ptr) >>> 0; }
  setAPSRnzcvq(v) { wasm.stm_emu_cpu_set_apsr(this._ptr, v); }
  getMSP() { return wasm.stm_emu_cpu_sp(this._ptr, 0) >>> 0; }
  getPSP() { return wasm.stm_emu_cpu_sp(this._ptr, 1) >>> 0; }
  setMSP(v) { wasm.stm_emu_cpu_set_sp(this._ptr, 0, v); }
  setPSP(v) { wasm.stm_emu_cpu_set_sp(this._ptr, 1, v); }
  execPriority() { return wasm.stm_emu_cpu_exec_priority(this._ptr); }

  /** The last fault as {exc, target, bits, addr, pc}, or null. */
  get lastFault() {
    const f = this._lastFault;
    return f[0] ? { exc: f[1], target: f[2], bits: f[3], addr: f[4] ? f[5] : null, pc: f[6] } : null;
  }
  set lastFault(v) { if (v === null) this._lastFault[0] = 0; }
  /** The lockup as {message, exc, pc, ipsr}, or null. */
  get lockup() {
    const l = this._lockup;
    return l[0] ? { message: LOCKUP_MESSAGES[l[1]], exc: l[2], pc: l[3], ipsr: l[4] } : null;
  }
  set lockup(v) { if (v === null) this._lockup[0] = 0; }

  // ---- running ----
  // The breakpoints are read when a run starts.
  _breakpoints() {
    const p = this._ptr;
    wasm.stm_emu_cpu_breakpoint(p, 0, 0);
    for (const address of this.breakpoints) wasm.stm_emu_cpu_breakpoint(p, 1, address);
  }

  /** Runs until `endCycles`. Answers a STOP code. */
  run(endCycles, ignoreBpOnce = false) {
    this._breakpoints();
    return hosted(this._host, () => wasm.stm_emu_cpu_run(this._ptr, endCycles, ignoreBpOnce ? 1 : 0));
  }

  /** The slices of `machine.run` on the Rust side: slices of `slice` cycles, each followed by the devices' ticks (the
   *  core's own timers, the chip's due events), until `target`, until `limit` (the machine's next own event), or
   *  until a slice ends otherwise. Answers the STOP code of the last slice. */
  runSlices(target, slice, limit, ignoreBpOnce = false) {
    this._breakpoints();
    return hosted(this._host, () => wasm.stm_emu_cpu_run_slices(this._ptr, target, slice, limit, ignoreBpOnce ? 1 : 0));
  }

  /** One instruction (or one pending exception entry). Answers a STOP code, or -1 when all went on. */
  stepOne() { return hosted(this._host, () => wasm.stm_emu_cpu_step_one(this._ptr)); }

  /** One instruction; a fault it ends in is thrown (and taken by `handleSignal`). */
  step() {
    if (hosted(this._host, () => wasm.stm_emu_cpu_step(this._ptr))) throw STEP_FAULT;
  }

  handleSignal(e) {
    if (e === STEP_FAULT) { wasm.stm_emu_cpu_handle(this._ptr); return; }
    if (e instanceof FaultSignal) { this.raiseFault(e.exc, e.bits, e.addr); return; }
    if (e instanceof BusFaultSignal) {
      // As the core takes a bus error: a fetch from a no-execute region is a MemManage fault.
      wasm.stm_emu_cpu_handle_bus(this._ptr, e.address, e.ifetch ? 1 : 0);
      return;
    }
    throw e;
  }

  raiseSync(exc, bits) { this.raiseFault(exc, bits, undefined); }
  raiseFault(exc, bits, addr) {
    const has = addr !== undefined && addr !== null;
    wasm.stm_emu_cpu_raise(this._ptr, exc, bits, has ? addr : 0, has ? 1 : 0);
  }

  /** Looks for a pending exception and enters it; whether one was entered. */
  checkExceptions() { return hosted(this._host, () => wasm.stm_emu_cpu_check_exceptions(this._ptr)) !== 0; }
}
defineFields(Cpu.prototype, LAYOUT.cpu);
