// RA6E1 flash sequencer (FACI, "flash HP") as FSP r_flash_hp drives it for the data flash (feature 39).
// Registers (R7FA6E10F.h R_FACI_HP_Type at 0x407F_E000; the command-issuing area R_FACI_HP_CMD at 0x407E_0000):
//   0x10 FASTAT  CFAE b7, CMDLK b4 (read-only: the command-locked state), DFAE b3 (cleared by writing 0)
//   0x14 FAEINT  CFAEIE b7, CMDLKIE b4, DFAEIE b3      0x18 FRDYIE  FRDYIE b0
//   0x30 FSADDR  0x34 FEADDR   start / end address of a command
//   0x80 FSTATR  FRDY b15, ILGLERR b14, ERSERR b13, PRGERR b12, DBFULL b10 (never set here), FLWEERR b6
//   0x84 FENTRYR key 0xAA in b15:8; FENTRYD b7 (data flash P/E mode), FENTRYC b0 (code flash P/E mode)
//   0xD0 FBCCNT  0xD4 FBCSTAT (BCST b0: 1 = not blank)  0xD8 FBCADDR/FPSADDR  0xE0 FCPSR  0xE4 FPCKAR (key 0x1E)
// Commands, as bytes written to the command area in data flash P/E mode (r_flash_hp.c FLASH_HP_FACI_CMD_*):
//   0xE8, N (= 2 words), N data words (16-bit writes), 0xD0   program 4 bytes at FSADDR
//   0x20, 0xD0                                                erase the 64-byte block at FSADDR
//   0x71, 0xD0                                                blank check FSADDR … FEADDR
//   0xB3  forced stop      0x50  status clear
// A command runs for its time (ra-data-flash.js RA_DF_TIME_US) with FRDY 0; when FRDY returns to 1 the flash-ready
// event FCU_FRDYI (0x31) is raised if FRDYIE is set. An error sets its FSTATR flag and the command-locked state
// (FASTAT.CMDLK), in which only status clear and forced stop are accepted; FASTAT ANDed with FAEINT raises the flash
// access error event FCU_FIFERR (0x30). Programming a unit that is not blank ends with PRGERR, as FSP documents for
// R_FLASH_HP_Write ("FSP_ERR_WRITE_FAILED … may be returned if the requested Flash area is not blank").
// Not checked against the hardware manual (it was not at hand), chosen as the simplest reading that makes FSP's own
// sequences work, and listed in the feature's report: forced stop also clears the FSTATR error flags (FSP issues only
// that after a failed command and then expects the next one to work); the data of a command takes effect when the
// command starts (a reset during it does not leave it half-done); commands written in read mode, or while FRDY is 0,
// are ignored with a note; the reset values of FAEINT (0x98) and FMEPROT (0x0001).
// Not modelled: code flash programming (commands in code flash P/E mode end in the command-locked state with a note —
// the ELF's code flash never changes), P/E suspend and resume, the configuration-set and lock-bit commands, ECC errors.
import { RA_DF_BASE, RA_DF_SIZE, RA_DF_BLOCK, RA_DF_UNIT, RA_DF_TIME_US, dataFlashOutside } from '../../ra-data-flash.js';
import { RaModel, KIND } from './rust.js';

export const FCU_EVENT = Object.freeze({ FIFERR: 0x30, FRDYI: 0x31 });
export const FACI = Object.freeze({ FASTAT: 0x10, FAEINT: 0x14, FRDYIE: 0x18, FSADDR: 0x30, FEADDR: 0x34, FMEPROT: 0x44, FSTATR: 0x80, FENTRYR: 0x84, FSUINITR: 0x8c, FCMDR: 0xa0, FBCCNT: 0xd0, FBCSTAT: 0xd4, FBCADDR: 0xd8, FCPSR: 0xe0, FPCKAR: 0xe4 });
export const FSTATR = Object.freeze({ FRDY: 0x8000, ILGLERR: 0x4000, ERSERR: 0x2000, PRGERR: 0x1000, FLWEERR: 0x40 });
export const FASTAT_CMDLK = 0x10;
const hex = v => '0x' + (v >>> 0).toString(16).toUpperCase().padStart(8, '0');
const LOCKS = ' — 명령 잠금 상태(FASTAT.CMDLK, FSTATR.ILGLERR)가 됩니다.';

// The registers, the command sequences and their timing are on the Rust side (rust/stm-core/src/emu/ra6e1/faci.rs,
// feature 62 stage 5 ③). This class is the model's face: it keeps the data flash store (shared with the session and the
// screen) and words the notes for the user.
export class Faci extends RaModel {
  /** `soc`: nowUs(), after(us, fn), raiseEvent(event), flashWriteEnabled(), dataFlash (RaDataFlash), env.warn, sync(). */
  constructor(soc) {
    super(soc, 'FACI', KIND.RA_FACI, 0x100);
    this.call(0, RA_DF_BASE, RA_DF_SIZE, RA_DF_UNIT); this.call(1, RA_DF_TIME_US.blankCheck, RA_DF_TIME_US.erase, RA_DF_TIME_US.write);
    this.reset();
  }
  get store() { return this.soc.dataFlash; }
  warn(message) { this.soc.env?.warn?.('[FLASH] ' + message); }
  /** µs until FRDY returns to 1 (0 when the sequencer is ready). */
  busyUs() { return this.call(3); }
  settle() { this.call(4); }
  /** The running command ends now: for a call of the interpreter that cannot wait for it. */
  finish() { this.call(7); }
  // ------------------------------------------------------------ the command-issuing area
  command(value, size) { this.soc.sync?.(); this.call(2, value, size); }
  peek(off, size) { return this.call(5, off, size); }
  // ------------------------------------------------------------ what the model keeps
  _field(n) { return this.call(6, n); }
  get fastat() { return this._field(0); }
  get faeint() { return this._field(1); }
  get frdyie() { return this._field(2); }
  get fsaddr() { return this._field(3); }
  get feaddr() { return this._field(4); }
  get errors() { return this._field(5); }
  get fentryr() { return this._field(6); }
  get fbccnt() { return this._field(7); }
  get fbcstat() { return this._field(8); }
  get fbcaddr() { return this._field(9); }
  get fcpsr() { return this._field(10); }
  get fpckar() { return this._field(11); }
  get fmeprot() { return this._field(12); }
  get fsuinitr() { return this._field(13); }
  get fcmdr() { return this._field(14); }
  // The command that runs ({until}) and the one being written (null when none).
  get op() { return this._field(15) ? { until: this._field(18) } : null; }
  get seq() { return this._field(16) ? {} : null; }
  get errLine() { return this._field(17) !== 0; }
  // What the model asks of this side: a note for the user, an event, FWEPROR, and the data flash store.
  _face(what, a, b) {
    if (what === 1) { this.soc.raiseEvent(a); return 0; }
    if (what === 2) return this.soc.flashWriteEnabled() ? 1 : 0;
    if (what === 3) return this.store.firstProgrammed(a, b);
    if (what === 4) { this.store.erase(a); return 0; }
    if (what === 5) return this.store.program(a, [b & 0xff, (b >> 8) & 0xff, (b >> 16) & 0xff, (b >>> 24) & 0xff]) ? 1 : 0;
    const value = '0x' + b.toString(16).toUpperCase();
    switch (a) {
      case 0: this.warn(`P/E 모드가 아닐 때 FACI 명령 영역에 쓴 값(${value})은 받아들이지 않습니다. FENTRYR로 P/E 모드에 먼저 들어가세요.`); break;
      case 1: this.warn('명령이 끝나기 전(FSTATR.FRDY 0)에 쓴 FACI 명령은 받아들이지 않습니다.'); break;
      case 2: this.warn('명령이 끝나기 전(FSTATR.FRDY 0)에는 FENTRYR를 바꿀 수 없습니다.'); break;
      case 3: this.warn('코드 플래시 프로그래밍(코드 플래시 P/E 모드의 FACI 명령)은 시뮬레이터가 지원하지 않습니다' + LOCKS); break;
      case 4: this.warn(`FACI 명령 ${value}는 이 모델에 없습니다(프로그램 0xE8 · 블록 지우기 0x20 · 블랭크 체크 0x71 · 강제 정지 0xB3 · 상태 지우기 0x50만 됩니다)` + LOCKS); break;
      case 5: this.warn(`데이터 플래시 프로그램 명령의 워드 수는 ${RA_DF_UNIT / 2}(4바이트)입니다` + LOCKS); break;
      case 6: this.warn('프로그램 명령의 데이터는 16비트로 씁니다' + LOCKS); break;
      case 7: this.warn('FACI 명령의 마지막 바이트(0xD0)가 아닙니다' + LOCKS); break;
      case 8: this.warn(`블랭크 체크 범위(${hex(this.fsaddr)}~${hex(this.feaddr)})가 데이터 플래시(${hex(RA_DF_BASE)}~${hex(RA_DF_BASE + RA_DF_SIZE - 1)}) 밖입니다` + LOCKS); break;
      case 9: this.warn(`지울 주소 ${hex(this.fsaddr)}가 데이터 플래시 밖입니다` + LOCKS); break;
      case 10: this.warn(`프로그램할 주소 ${hex(this.fsaddr)}가 데이터 플래시의 4바이트 경계가 아닙니다` + LOCKS); break;
      case 11: this.warn('FWEPROR.FLWE가 01이 아니라 프로그램·지우기를 할 수 없습니다(FSTATR.FLWEERR).'); break;
      default: this.warn(`${hex(this.fsaddr)}: 지우지 않은(이미 쓴) 곳에 다시 썼습니다 — 프로그램 오류(FSTATR.PRGERR)이고 이 4바이트의 내용은 보장되지 않습니다. 쓰기 전에 그 블록(${RA_DF_BLOCK}바이트)을 R_FLASH_HP_Erase로 지우세요.`);
    }
    return 0;
  }
  // A read of the data flash area by the program (the bus calls this; a debugger's peek does not).
  dataRead(offset, size) {
    this.settle();
    if (this.fentryr & 0x80) { this.warn('데이터 플래시 P/E 모드(쓰기·지우기·블랭크 체크가 진행 중)에서 데이터 플래시를 읽었습니다 — 실제 칩에서는 읽은 값이 보장되지 않습니다. 동작이 끝난 뒤(BGO면 콜백 뒤)에 읽으세요.'); return; }
    if (this.blankNoted) return; // said once in a run: a copy of a blank block would say it for every unit
    for (let u = offset >> 2, last = (offset + size - 1) >> 2; u <= last; u++) if (this.store.blank[u]) {
      this.blankNoted = true;
      this.warn(`지운(빈) 데이터 플래시 ${hex(RA_DF_BASE + u * RA_DF_UNIT)}를 읽었습니다 — 실제 칩에서는 지운 곳을 읽은 값이 정해지지 않습니다(시뮬레이터는 0xFF). 비었는지는 R_FLASH_HP_BlankCheck로 확인하세요.`);
      return;
    }
  }
  // A store by the program into the data flash area (`*p = v` through a pointer): the flash is not written by a bus
  // write on the chip either, so the value goes nowhere. Said once (both engines: the interpreter calls this too).
  assigned() {
    if (this.assignNoted) return;
    this.assignNoted = true;
    this.warn('데이터 플래시에 대입(버스 쓰기)한 값은 쓰이지 않고 무시됩니다 — 실제 칩도 같습니다. R_FLASH_HP_Erase로 블록을 지운 뒤 R_FLASH_HP_Write로 쓰세요.');
  }
  // An access next to the data flash that is not all inside it (the bus faults after this; the interpreter stops).
  outside(address, size) {
    if (this.outsideNoted) return;
    this.outsideNoted = true;
    this.warn(dataFlashOutside(address, size));
  }
}
