import { WirelessHub } from './wireless.js';
import { PinDuty, shownResult } from './pin-duty.js';
import { ButtonBounce } from './button-bounce.js';
import { CatalogSingleWire } from './catalog-singlewire.js';
import { CatalogMotion } from './catalog-motion.js';
import { physicalToModel, physicalResult } from './catalog-model.js';
import { MotionDevices } from './device-motion.js';
import { PassiveBuzzers } from './passive-buzzer.js';
import { CircuitSimulation } from './engine.js';
import { UltrasonicSignals } from './sensors.js';
import { BusDevices } from './buses.js';
import { CanBus } from './can-bus.js';
import { WaveRecorder } from './trace.js';
import { VariableRecorder } from './variable-graph.js';
import { familyProfile } from './mcu-family.js';
import { Machine } from './emu/machine.js';
import { BusF103 } from './emu/bus.js';
import { Stm32f446 } from './emu/stm32f446/soc.js';
import { Stm32f103 } from './emu/stm32f103/soc.js';
import { Ra6e1, RaBus } from './emu/ra6e1/soc.js';
import { isRaFamily, RA6E1_PORTS, RA_IRQ_PINS, FPB_RA6E1 } from './ra-config.js';
import { raVectors } from './ra-generator.js';
import { Line } from './emu/stm32f446/signals.js';
import { Camera } from './emu/stm32f446/dcmi.js';
import { SdCard } from './emu/stm32f446/sdcard.js';
import { openImage, listFiles, readFile as readCardFile, SD_DEFAULT_MB } from './sdcard.js';
import { STATIC_TYPES, circuitSide } from './firmware/circuit-side.js';
import { environment } from './firmware/environment.js';
import { serialLines } from './firmware/serial-lines.js';
import { busAdapters } from './firmware/bus-adapters.js';
import { debugging } from './firmware/debugging.js';

// The interrupt of each NVIC slot of an FSP project by its vector_data.h name (SCI9_TXI, ICU_IRQ1 …): the low power
// log names what woke the core as the built-in interpreter does. (An ELF built from other settings: no names.)
const raVectorNames = mcu => { try { return raVectors(mcu).map(v => v.vector); } catch { return undefined; } };
const WALL_BUDGET_MS = 28;
const VECTOR_TABLE_BYTES = { STM32F446RE: 452, STM32F103RB: 268 }, BOARD_OF = { STM32F446RE: 'NUCLEO-F446RE', STM32F103RB: 'NUCLEO-F103RB' };


export class FirmwareSession {
  constructor(project, { elf, print = () => {}, trace = () => {}, uart = () => {}, warn, channels, debug, sdImage, camera, noise, clock, hostTime } = {}) {
    if (!elf) throw new Error('펌웨어 ELF가 필요합니다. ARM GCC로 먼저 빌드하세요.');
    project = physicalToModel(project);
    this.project = project; this.print = print; this.traceCb = trace; this.uartCb = uart; this.warnings = [];
    // Hints about the program (as the built-in interpreter gives them), each said once.
    this.warnOut = warn ?? (message => trace({ micros: this.now, protocol: '경고', message }));
    this.bounce = new ButtonBounce(project.simulation?.bounceMs ?? 0);
    this.pressed = {}; this.result = null; this.time = 0; this.integrated = -1; this.stepMs = project.simulation?.stepMs ?? 1;
    this.circuit = new CircuitSimulation(); this.motion = new MotionDevices(); this.catalogMotion = new CatalogMotion(); this.singleWire = new CatalogSingleWire();
    this.sensors = new UltrasonicSignals(); this.lcds = new Map(); this.passiveBuzzers = new PassiveBuzzers(); this.wave = new WaveRecorder(channels);
    this.vars = new VariableRecorder(project.ide?.plots || []);
    this.duty = new PinDuty();
    this.serial = []; this.gpio = {}; this.dirty = true; this.solves = 0; this.solveBudget = 4000; this.realtimeRatio = 1; this.resets = [];
    this.buses = new BusDevices(project, () => this.result, trace);
    this.buses.uart.baud = 115200; this.buses.clocks = new Map(); new WirelessHub(this);
    this.dynamic = project.components.some(p => !STATIC_TYPES.has(p.type)) || project.components.some(p => p.type === 'catalog_singlewire');
    // The SD module's card is the same FAT image the interpreter uses (part.cardImage), so files persist in the project.
    const sdPart = project.components.find(p => p.catalogVariant === 'sd-storage-board');
    this.sdPart = sdPart; this.sdDisk = !sdImage && sdPart ? openImage(sdPart.cardImage || '', sdPart.sizeMB || SD_DEFAULT_MB) : null;
    this.sdcard = sdImage ? new SdCard(sdImage) : this.sdDisk ? new SdCard(this.sdDisk) : null;
    this.cameraModel = camera ? (camera instanceof Camera ? camera : new Camera(camera === true ? {} : camera)) : null;
    this.itmLine = '';
    this.pwmMap = new Map(); this.pwmFrequency = new Map(); this.eventCount = 0;
    // A Renesas RA project runs on the RA6E1 model (its own memory map, FSP-compiled ELF); the STM32 boards on theirs.
    this.ra = isRaFamily(project.mcu?.family);
    // The F103RB runs on a bus with its real memory size (128 KB flash, 20 KB RAM): past it is a bus fault, as on the chip.
    this.machine = new Machine({ swv: true, ...(this.ra ? { bus: new RaBus() } : project.mcu?.family === 'STM32F103RB' ? { bus: new BusF103() } : {}) });
    this.pins = this.ra ? [...RA6E1_PORTS] : familyProfile(project.mcu?.family).gpioPins;
    // Pins wired to parts on the board itself (switch, LEDs, I2C pull-ups) are always solved with the circuit.
    this.boardPins = new Set(this.ra ? [FPB_RA6E1.userSwitch, ...Object.values(FPB_RA6E1.leds), ...Object.keys(FPB_RA6E1.pullups)] : ['PC13']);
    const Soc = this.ra ? Ra6e1 : project.mcu?.family === 'STM32F103RB' ? Stm32f103 : Stm32f446;
    this.soc = new Soc(this.machine, this.env(), { pwmWaveform: project.simulation?.pwmWaveform ?? false, noise: noise ?? project.simulation?.noise, irqPins: RA_IRQ_PINS, vectorNames: this.ra ? raVectorNames(project.mcu) : undefined, rtcStart: project.mcu?.peripherals?.RTC?.start, hostTime: hostTime ?? Date.now(), ...(clock || {}) });
    this.signals = this.signalsApi();
    this.machine.onItm = (port, byte) => this.itm(port, byte);
    this.elf = this.machine.loadElf(elf instanceof Uint8Array ? elf : new Uint8Array(elf));
    // The ELF has no type info: a global's C type comes from its declaration in the sources.
    this.machine.debugger.sources([project.code || '', ...(project.firmware?.files || []).map(f => f.text || '')], this.ra);
    // The RA data flash as earlier runs left it (project.dataFlash); what the ELF itself places there (.data_flash) stays.
    if (this.ra) this.soc.dataFlash.apply(project.dataFlash, { keep: true });
    // The vector table size tells the STM32 startup file the ELF was linked with; an ELF for the other board would
    // fault at the first peripheral access with no hint, so say which board it is for.
    // An FSP ELF (RA) has __flash_vectors$$ and no .isr_vector; an STM32 ELF the other way round.
    const fspElf = !!this.elf.sectionByName?.('__flash_vectors$$') || !!this.elf.findSymbol?.('g_bsp_pin_cfg');
    if (this.ra && !fspElf) throw new Error('이 ELF는 FPB-RA6E1(Renesas FSP)용이 아닙니다. 이 보드의 프로젝트를 ARM GCC로 빌드한 ELF를 여세요.');
    if (!this.ra && fspElf) throw new Error('이 ELF는 FPB-RA6E1(Renesas FSP)용입니다. 프로젝트 보드를 FPB-RA6E1로 바꾸거나 STM32 보드용으로 빌드한 ELF를 여세요.');
    const vectors = this.elf.sectionByName?.('.isr_vector')?.size, family = project.mcu?.family ?? 'STM32F446RE';
    const owner = Object.entries(VECTOR_TABLE_BYTES).find(([, size]) => size === vectors)?.[0];
    if (owner && owner !== family) throw new Error(`이 ELF는 ${BOARD_OF[owner]}(${owner})용입니다. 프로젝트 보드를 ${BOARD_OF[owner]}로 바꾸거나 ${BOARD_OF[family] ?? family}용으로 빌드한 ELF를 여세요.`);
    this.receivers = this.listeners();
    this.runtime = this.createRuntime(debug);
  }
  get now() { return this.soc ? this.soc.nowUs() : 0; }
  get viewResult() { return physicalResult(this.result, this.project); }
  // UI helpers for the SD card (same shape as the interpreter's session.storage).
  get storage() {
    if (!this.sdDisk) return null;
    const self = this, image = () => self.sdDisk.encode();
    return {
      cards: () => [{ partId: self.sdPart.id, name: self.sdPart.name, sizeMB: self.sdDisk.sizeMB, dirty: !!self.sdcard.dirty }],
      image: () => image(), files: () => listFiles(image()), readFile: (_id, path) => readCardFile(image(), path),
      applyTo: project => { const target = project.components.find(q => q.id === self.sdPart.id); if (target && self.sdcard.dirty) target.cardImage = image(); return project; }
    };
  }
  // An RA project's data flash after this run (RaDataFlash; the app saves it into the project when the run ends).
  get dataFlash() { return this.ra ? this.soc.dataFlash : null; }
  /** What the device sent the PC over the USB virtual COM port (byte codes, the serial monitor's output; feature 41). */
  get usbOutput() { return this.ra ? this.soc.usbfs.host.output : []; }
  /** The frames the board sent the virtual CAN node, one line each (the serial monitor's output; feature 40). */
  get canOutput() { return this.ra ? this.soc.can.node.output : this.canWires.output; }
  // The CAN bus of an STM32 circuit (can-bus.js): the pins are the Pinout's, or what the firmware routed.
  get canWires() {
    if (this.ra) return null;
    return this._canWires ??= new CanBus(this.buses, (id, role) => { const fn = `${id}_${role}`, pins = this.project.mcu?.pins ?? {}; return Object.keys(pins).find(p => pins[p].function === fn) ?? this.soc.routedPins(fn)[0]; });
  }
  get lastFrame() { return this.soc.dcmi.lastFrame; }
  // ------------------------------------------------------------ execution
  tick(timeMs) {
    const rt = this.runtime, targetUs = timeMs * 1000, wallStart = performanceNow();
    this.syncBreakpoints();
    if (rt.debug.paused) return this.viewResult ?? physicalResult(this.changed(this.now), this.project);
    if (this.integrated < 0) this.changed(0);
    this.solves = 0;
    if (this.pendingStep) { this.debugStep(this.pendingStep); this.pendingStep = null; return this.finishTick(); }
    if (rt.debug.enabled && rt.debug.mode === 'into' && !this.started) { this.debugStep('entry'); return this.finishTick(); }
    this.started = true;
    if (rt.debug.enabled && rt.debug.mode === 'into') { this.debugStep('into'); return this.finishTick(); }
    const startUs = this.now;
    while (this.now < targetUs - 1e-6 && !rt.debug.paused && !rt.finished) {
      // Contact bounce: a chunk ends at the next queued flip, where the input changes.
      const hz = this.soc.clock.hclk, chunkUs = Math.min(targetUs - this.now, this.dynamic ? this.stepMs * 1000 : 5000, Math.max(1, this.bounce.nextAt() * 1000 - this.now));
      const cycles = Math.max(1, Math.ceil(chunkUs * hz / 1e6));
      const res = this.machine.run(cycles);
      this.afterRun(res);
      { const flipped = this.bounce.apply(this.pressed, this.now / 1000); if (flipped) { this.pressed = flipped; this.changed(this.now); this.computeConnected(); this.soc.inputsUpdated(); } }
      if (this.dynamic) this.advance(this.now);
      if (this.dirty) this.changed(this.now);
      if (performanceNow() - wallStart > WALL_BUDGET_MS) break;
    }
    const wall = performanceNow() - wallStart;
    if (wall > 0) this.realtimeRatio = Math.min(1e3, (this.now - startUs) / 1000 / Math.max(wall, 20));
    return this.finishTick();
  }
  finishTick() { const result = this.shown(this.changed(this.now)); this.checkNrst(); return physicalResult(result, this.project); }
  // Feature 57: what this frame shows — a pin the firmware switched fast since the last frame counts with its duty.
  shown(result) {
    const view = this.duty.frame(this.gpio, this.now); if (!view || !this.circuit.withBoards) return result;
    return shownResult(result, this.circuit.hold(this.project, view, this.pressed, this.sensors.echoHigh(this.now), this.motion.signals));
  }
  // The NRST header pin pulled LOW (below VIL(NRST) 0.8 V) resets the MCU, again at every tick while it stays LOW.
  checkNrst() {
    if (this.ra) return;
    const v = this.result?.fault ? null : this.result?.voltage?.('signal:NRST'), low = typeof v === 'number' && v < 0.8;
    if (low) { if (!this.nrstLow) this.runtime.api?.warn?.('[NRST] 리셋 핀이 LOW입니다 — MCU를 리셋합니다.'); this.soc.systemReset('PIN'); }
    this.nrstLow = low;
  }
  afterRun(res) {
    const rt = this.runtime, cpu = this.machine.cpu;
    if (res.reason === 'breakpoint' || res.reason === 'bkpt') { if (this.entryBreak !== undefined && ((res.pc ?? this.machine.cpu.pc) & ~1) === this.entryBreak) { this.machine.breakpoints.delete(this.entryBreak); this.entryBreak = undefined; } this.pause(); return; }
    if (res.reason === 'exit') { rt.finished = true; return; }
    if (res.reason === 'lockup') throw new Error('펌웨어가 멈췄습니다: ' + (this.machine.describeFault() || '코어 lockup'));
    if (cpu.lastFault && cpu.lastFault !== this.reportedFault && cpu.ipsr === 3) {
      this.reportedFault = cpu.lastFault;
      const message = this.machine.describeFault() || 'HardFault';
      this.fault = message;
      throw new Error('HardFault 발생: ' + message);
    }
  }
  setPressed(pressed) { this.pressed = this.bounce.press(this.pressed, pressed, this.now / 1000); this.changed(this.now); this.computeConnected(); this.soc.inputsUpdated(); }
  // ------------------------------------------------------------ logic analyzer API (UI contract)
  signalsApi() {
    const sig = this.soc.signals;
    return {
      channels: () => sig.channels(),
      samples: (lineId, fromUs = 0, toUs = this.now, cap = 20000) => sig.samples(lineId, fromUs, toUs, cap),
      decode: (channelId, opts) => sig.decode(channelId, opts),
      noise: () => sig.noise(),
      setNoise: cfg => sig.setNoise(cfg),
      now: () => this.now,
      record: pins => sig.record(pins),
      lines: sig.lines, raw: sig,
    };
  }
}
Object.assign(FirmwareSession.prototype,environment,circuitSide,serialLines,busAdapters,debugging);

function performanceNow() { return typeof performance !== 'undefined' ? performance.now() : Date.now(); }
export { Line };
