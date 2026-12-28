// The debugger of a running ELF: the call stack, variables and registers as text, a line of source at a time and what a
// fault was. All of it is worked out in Rust (rust/stm-core/src/emu/debugger.rs, feature 62 stage 7); this class keeps
// the ELF's debugger there and calls it with the core it is about.
import { wasm, owns, hosted } from './core.js';

const encoder = new TextEncoder(), decoder = new TextDecoder();
function sent(bytes, call) {
  const at = wasm.stm_alloc(bytes.length);
  new Uint8Array(wasm.memory.buffer, at, bytes.length).set(bytes);
  try { return call(at, bytes.length); } finally { wasm.stm_free(at, bytes.length); }
}
const answer = () => decoder.decode(new Uint8Array(wasm.memory.buffer, wasm.stm_dbg_text(), wasm.stm_dbg_text_len()));

/** What stopped the program of `cpu` ('' when nothing did); `hint` names the address of a bus error. */
export function faultText(cpu, elf, hint = '') {
  sent(encoder.encode(hint ?? ''), (at, length) => wasm.stm_dbg_fault(elf?._ptr ?? 0, cpu._ptr, at, length));
  return answer();
}

export class ElfDebugger {
  constructor(bytes) { this._ptr = owns(this, 'stm_dbg_free', sent(bytes, wasm.stm_dbg_new)); }
  /** The sources the ELF was built from (the types of its globals are read there). */
  sources(texts, fsp) { sent(encoder.encode(texts.join('\n')), (at, length) => wasm.stm_dbg_sources(this._ptr, at, length, fsp ? 1 : 0)); }
  _list(cpu, what) { hosted(cpu._host, () => wasm.stm_dbg_list(this._ptr, cpu._ptr, what)); return JSON.parse(answer()); }
  /** The frames, innermost first: [{name, loc: {file, line} | null}]. */
  callStack(cpu) { return this._list(cpu, 0); }
  globals(cpu) { return this._list(cpu, 1); }
  registers(cpu) { return this._list(cpu, 2); }
  /** Where the program counter is in the sources: {file, line} or null. */
  location(cpu) { return this._list(cpu, 3); }
  /** An expression of the watch list as text. */
  evaluate(cpu, expression) {
    const good = sent(encoder.encode(String(expression)), (at, length) => hosted(cpu._host, () => wasm.stm_dbg_evaluate(this._ptr, cpu._ptr, at, length)));
    const text = answer(); if (!good) throw new Error(text); return text;
  }
  /** … and as one number, for the variable graph. */
  number(cpu, expression) {
    const value = sent(encoder.encode(String(expression)), (at, length) => hosted(cpu._host, () => wasm.stm_dbg_number(this._ptr, cpu._ptr, at, length)));
    if (Number.isNaN(value) && wasm.stm_dbg_text_len()) throw new Error(answer());
    return value;
  }
  /** A step of source begins (0 into, 1 over, 2 out); false when the ELF has no lines to step by. */
  stepBegin(cpu, kind) { return wasm.stm_dbg_step_begin(this._ptr, cpu._ptr, kind) !== 0; }
  /** Whether the step is over where the core is now. */
  stepDone(cpu) { return wasm.stm_dbg_step_done(this._ptr, cpu._ptr) !== 0; }
}
/** The address after the call instruction at the program counter, 0 when it is not one. */
export const callReturn = cpu => wasm.stm_dbg_call_at(cpu._ptr) >>> 0;
