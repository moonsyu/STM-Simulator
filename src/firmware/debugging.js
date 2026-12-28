// Methods of FirmwareSession: stepping, breakpoints and the view of the program that the debug panel shows.
// An FSP project's main source is the editor's main.c, built as src/hal_entry.c (ra_gen/main.c is FSP's own).
const RA_MAIN = 'hal_entry.c';

export const debugging={
  pause() { const rt = this.runtime; rt.debug.paused = true; rt.debug.enabled = true; this.updateLocation(); },
  debugStep(mode) {
    const m = this.machine;
    let res;
    if (mode === 'entry') {
      const main = this.elf.findSymbol('main');
      this.started = true;
      // Run to main through the normal tick loop (chunked) so start-up code never blocks the UI.
      if (main) {
        const addr = (main.value & ~1) >>> 0; if (!m.breakpoints.has(addr)) { m.breakpoints.add(addr); this.entryBreak = addr; }
        // An FSP project starts as in e² studio: the session first stops at the reset handler, Resume goes on to main(),
        // and a second Resume runs the program (the course: "resume 2번 눌러서 LED를 깜빡이자"). STM32 projects stop at
        // main() only, as CubeIDE does.
        if (this.ra) { this.pause(); return; }
        const rt = this.runtime; rt.debug.paused = false; rt.debug.mode = 'continue'; return;
      }
    } else if (mode === 'over') res = m.stepOver({ maxCycles: 40e6 });
    else if (mode === 'out') res = m.stepOut({ maxCycles: 40e6 });
    else res = m.stepLine({ maxCycles: 40e6 });
    // A step that doesn't finish quickly (e.g. over a busy-wait) keeps running instead of freezing the UI.
    if (res?.reason === 'cycles') { this.print('\n[디버그] 한 줄 실행이 길어져 계속 실행합니다. 일시정지(F6)로 멈출 수 있습니다.\n'); const rt = this.runtime; rt.debug.paused = false; rt.debug.mode = 'continue'; return; }
    if (res && !['step', 'breakpoint', 'bkpt', 'cycles'].includes(res.reason)) this.afterRun(res);
    this.runtime.debug.mode = 'continue';
    this.pause();
  },
  syncBreakpoints() {
    const set = this.runtime.debug.breakpoints, keys = [...(set || [])].map(b => typeof b === 'string' ? b : `${b.file}:${b.line}`), sig = keys.join('|');
    if (sig === this.bpSignature) return;
    this.bpSignature = sig;
    for (const a of this.bpAddrs || []) this.machine.breakpoints.delete(a);
    this.bpAddrs = [];
    const lt = this.elf.lineTable;
    for (const key of keys) {
      const i = key.lastIndexOf(':'), file = key.slice(0, i), line = Number(key.slice(i + 1));
      const hit = lt.resolveBreakpoint(this.ra && file === 'main.c' ? 'src/' + RA_MAIN : file, line, 20);
      if (hit) for (const a of hit.addrs.slice(0, 1)) { this.machine.breakpoints.add(a); this.bpAddrs.push(a); }
    }
  },
  updateLocation() {
    const rt = this.runtime;
    rt.location = this.machine.debugger.location(this.machine.cpu);
    rt.frames = this.callStack();
    rt.depth = rt.frames.length;
  },
  // The call stack, the globals, the registers and the watch list: the ELF's debugger (emu/debugger.js).
  callStack() { return this.machine.debugger.callStack(this.machine.cpu); },
  globalsList() { return this.machine.debugger.globals(this.machine.cpu).sort((a, b) => a.name.localeCompare(b.name)); },
  registersList() { return this.machine.debugger.registers(this.machine.cpu); },
  evaluate(expression) { return this.machine.debugger.evaluate(this.machine.cpu, expression); },
  // A global as one number for the variable graph (hex text such as &x or a register is read as hex).
  readVariable(name) { return this.machine.debugger.number(this.machine.cpu, name); },
  createRuntime(debug) {
    const session = this;
    const bp = new Set((debug?.breakpoints || []).map(b => typeof b === 'string' ? b : `${b.file}:${b.line}`));
    const globals = { cells: Object.create(null), alive: true };
    const rt = {
      program: { globals: [], functions: {} }, scopes: [globals], globals,
      get gpio() { return session.gpio; },
      get microTime() { return session.now; },
      get time() { return session.now / 1000; },
      debug: { enabled: !!debug, paused: false, mode: debug?.entry ? 'into' : 'continue', depth: 0, breakpoints: bp },
      location: null, finished: false, frames: [], depth: 0,
      pwm: session.pwmMap, pwmFrequency: session.pwmFrequency,
      get events() { return { length: session.eventCount }; },
      event(atMs, fn) { session.eventCount++; session.soc.atUs(atMs * 1000, () => { session.eventCount--; fn?.(); }); },
      pollInterrupts() { session.soc.inputsUpdated(); },
      resume(mode = 'continue') {
        if (!['continue', 'into', 'over', 'out', undefined].includes(mode)) throw new Error('디버그 명령이 올바르지 않습니다.');
        this.debug.mode = mode ?? 'continue'; this.debug.paused = false;
        session.pendingStep = mode && mode !== 'continue' ? mode : null;
      },
      inspect() {
        session.updateLocation();
        return { location: rt.location, locals: [], globals: session.globalsList(), frames: rt.frames, registers: session.registersList() };
      },
      evaluate: expression => session.evaluate(expression),
      memory: (address, count) => session.machine.readMemory(address >>> 0, Math.max(0, Math.min(65536, count | 0))),
      registers: () => session.machine.registers(),
    };
    return rt;
  },
};
