import { wasm, owns } from '../core.js';
import { emuHost } from '../../rust-core.js';

// SDHC card model backed by a disk image (Uint8Array, 512-byte blocks).
// Used by the SDIO host (SD bus mode) and by SPI SD modules (SPI mode).
// The command sets of the two modes are on the Rust side (rust/stm-core/src/emu/stm32/sdcard.rs, feature 62
// stage 5 ③). This class is the card's face and keeps its blocks: a disk image or the project's block device. The
// model asks for a block, hands one over or has a range erased through the import `emu.card`, by the card's number.
const STATES = ['idle', 'ready', 'ident', 'stby', 'tran', 'data', 'rcv', 'prg'];
const KINDS = ['none', 'r1', 'r1b', 'r2', 'r3', 'r6', 'r7'];
const output = count => Array.from(new Float64Array(wasm.memory.buffer, wasm.stm_sdcard_output(), count));

// The living cards by their numbers (a card that is collected is forgotten).
const cards = new Map();
const forget = typeof FinalizationRegistry === 'function' ? new FinalizationRegistry(id => cards.delete(id)) : null;
let ids = 0;
emuHost.card = (op, id, a, b) => {
  const card = cards.get(id)?.deref();
  if (!card) return 0;
  if (op === 0) {
    const data = card.readBlock(a);
    if (!data) return 0;
    const block = new Uint8Array(wasm.memory.buffer, b, 512);
    block.fill(0); block.set(data.length > 512 ? data.subarray(0, 512) : data);
    return 1;
  }
  if (op === 1) return card.writeBlock(a, new Uint8Array(wasm.memory.buffer, b, 512).slice()) ? 1 : 0;
  card.erase(a, b);
  return 0;
};

export class SdCard {
  constructor(image, { rca = 0x1234 } = {}) {
    // A block device ({sectors, read(n), write(n,data)}, e.g. the project's sparse FAT image) or a raw Uint8Array.
    if (image && typeof image.read === 'function' && typeof image.write === 'function') { this.device = image; this.image = null; this.blocks = image.sectors; }
    else { this.image = image instanceof Uint8Array ? image : new Uint8Array(image || 8 * 1024 * 1024); this.blocks = Math.floor(this.image.length / 512); }
    this.rcaValue = rca; this._reads = 0; this._writes = 0;
    this.id = ++ids; cards.set(this.id, new WeakRef(this)); forget?.register(this, this.id);
    this._ptr = owns(this, 'stm_sdcard_free', wasm.stm_sdcard_new(this.id, this.blocks, rca));
  }
  reset() { wasm.stm_sdcard_reset(this._ptr); }
  get stats() { return { reads: this._reads, writes: this._writes, commands: wasm.stm_sdcard_get(this._ptr, 6) }; }
  get state() { return STATES[wasm.stm_sdcard_get(this._ptr, 1)]; }
  set state(name) { wasm.stm_sdcard_set_state(this._ptr, STATES.indexOf(name)); }
  get app() { return wasm.stm_sdcard_get(this._ptr, 2) !== 0; }
  get rca() { return wasm.stm_sdcard_get(this._ptr, 3); }
  get width() { return wasm.stm_sdcard_get(this._ptr, 4); }
  get blockLen() { return wasm.stm_sdcard_get(this._ptr, 5); }
  get busyPolls() { return wasm.stm_sdcard_get(this._ptr, 9); }
  // What the SPI mode shows of itself.
  get spi() { return { mode: wasm.stm_sdcard_get(this._ptr, 8) !== 0, ready: wasm.stm_sdcard_get(this._ptr, 7) !== 0 }; }
  status() { return wasm.stm_sdcard_get(this._ptr, 0); }
  cid() { return output(wasm.stm_sdcard_words(this._ptr, 0)); }
  csd() { return output(wasm.stm_sdcard_words(this._ptr, 1)); }
  csdBytes() { const w = this.csd(), b = []; for (const v of w) b.push(v >>> 24, (v >> 16) & 255, (v >> 8) & 255, v & 255); return b; }
  cidBytes() { const w = this.cid(), b = []; for (const v of w) b.push(v >>> 24, (v >> 16) & 255, (v >> 8) & 255, v & 255); return b; }
  scr() { return Uint8Array.from(output(wasm.stm_sdcard_words(this._ptr, 2))); } // SD 3.0, 1+4 bit bus
  // ------------------------------------------------------------ the blocks
  readBlock(n) { this._reads++; if (n >= this.blocks) return null; return this.device ? this.device.read(n) : this.image.slice(n * 512, n * 512 + 512); }
  writeBlock(n, data) { this._writes++; if (n >= this.blocks) return false; if (this.device) { this.device.write(n, data.subarray(0, 512)); this.dirty = true; } else this.image.set(data.subarray(0, 512), n * 512); return true; }
  // The blocks from `first` to `last` become zeros (CMD38).
  erase(first, last) { for (let b = first; b <= last && b < this.blocks; b++) { if (this.device) { this.device.write(b, new Uint8Array(512)); this.dirty = true; } else this.image.fill(0, b * 512, b * 512 + 512); } }
  // SD bus command. Returns {type:'none'|'r1'|'r1b'|'r2'|'r3'|'r6'|'r7', resp:[...], data?:{dir:'read'|'write', start, count}|{dir:'read', bytes}},
  // or null when the card does not answer.
  command(index, arg) {
    const n = wasm.stm_sdcard_command(this._ptr, index, arg);
    if (!n) return null;
    const v = output(n), words = v[1], out = { type: KINDS[v[0]], resp: v.slice(2, 2 + words) }, at = 2 + words;
    if (v[at] === 1) out.data = { dir: 'read', bytes: Uint8Array.from(v.slice(at + 2, at + 2 + v[at + 1])) };
    else if (v[at] === 2) out.data = { dir: v[at + 2] ? 'write' : 'read', start: v[at + 1], count: v[at + 3] ? 1 : Infinity };
    return out;
  }
  // ------------------------------------------------------------ SPI mode
  // One full-duplex byte exchange while CS is low.
  spiByte(value) { return wasm.stm_sdcard_spi_byte(this._ptr, value); }
  deselect() { wasm.stm_sdcard_deselect(this._ptr); }
}
