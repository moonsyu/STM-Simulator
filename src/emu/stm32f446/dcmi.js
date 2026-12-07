import { wasm } from '../core.js';
import { RustPeripheral, KIND } from './rust.js';

// OV2640/OV7670-like parallel camera: generates RGB565 frames (moving color
// bars, or an RGBA image supplied by the UI) for the DCMI.
export class Camera {
  constructor({ width = 160, height = 120, fps = 30, pattern = 'bars' } = {}) {
    this.width = width; this.height = height; this.fps = fps; this.pattern = pattern; this.frame = 0; this.image = null;
  }
  setImage(rgba, width, height) { this.image = rgba ? { rgba, width, height } : null; }
  rgb565(r, g, b) { return ((r & 0xf8) << 8) | ((g & 0xfc) << 3) | (b >> 3); }
  pixel(x, y) {
    if (this.image) {
      const { rgba, width, height } = this.image, sx = Math.floor(x * width / this.width), sy = Math.floor(y * height / this.height), i = (sy * width + sx) * 4;
      return this.rgb565(rgba[i], rgba[i + 1], rgba[i + 2]);
    }
    const bars = [[255, 255, 255], [255, 255, 0], [0, 255, 255], [0, 255, 0], [255, 0, 255], [255, 0, 0], [0, 0, 255], [0, 0, 0]];
    const shift = (this.frame * 4) % this.width;
    const [r, g, b] = bars[Math.floor(((x + shift) % this.width) * 8 / this.width)];
    const shade = y * 255 / Math.max(1, this.height - 1);
    return this.rgb565(Math.min(255, r * 0.75 + shade * 0.25), Math.min(255, g * 0.75 + shade * 0.25), Math.min(255, b * 0.75 + shade * 0.25));
  }
  // One line as bytes in sensor output order (RGB565, high byte first).
  line(y) {
    const out = new Uint8Array(this.width * 2);
    for (let x = 0; x < this.width; x++) { const p = this.pixel(x, y); out[x * 2] = p >> 8; out[x * 2 + 1] = p & 0xff; }
    return out;
  }
}

// DCMI (RM0390 section 15): 8-bit embedded / hardware sync capture, snapshot
// or continuous, crop window, frame rate control, FIFO → DMA (DMA2 S1/S7 ch1).
// The model is on the Rust side (rust/stm-core/src/emu/stm32/dcmi.rs, feature 62 stage 5 ③). This class is its face:
// it answers for the camera of the capture (an object of the session), hands its lines over and keeps the frame.
export class Dcmi extends RustPeripheral {
  constructor(soc) { super(soc, 'DCMI', KIND.DCMI); this.lastFrame = null; this.captured = null; this.reset(); }
  get fifo() { return { length: this.call(0) }; }
  get capturing() { return this.call(1) !== 0; }
  get frameIndex() { return this.call(2); }
  get stats() { return { frames: this.call(3), lines: this.call(4), overruns: this.call(5) }; }
  updateIrq() { this.call(6); }
  _face(what, a, b) {
    // A capture starts: its camera (none when no sensor is powered) and how fast it gives frames.
    if (what === 0) { this._camera = this.soc.camera(); return this._camera ? this._camera.fps : -1; }
    const camera = this._camera;
    // A frame starts (a: it is captured).
    if (what === 1) { camera.frame++; if (a) this.captured = { width: camera.width, height: 0, bytes: [], frame: camera.frame }; return camera.height; }
    // A line of the camera, then its bytes into the model's buffer.
    if (what === 2) { this._line = camera.line(a); return this._line.length; }
    if (what === 3) { new Uint8Array(wasm.memory.buffer, a, b).set(this._line); this._line = null; return 0; }
    // A line went into the FIFO: it is a line of the frame being captured.
    if (what === 4) { if (this.captured) { const bytes = new Uint8Array(wasm.memory.buffer, a, b).slice(); this.captured.bytes.push(bytes); this.captured.height++; this.captured.width = bytes.length / 2; } return 0; }
    if (what === 5) {
      if (this.captured) {
        const total = this.captured.bytes.reduce((n, x) => n + x.length, 0), data = new Uint8Array(total);
        let o = 0; for (const x of this.captured.bytes) { data.set(x, o); o += x.length; }
        this.lastFrame = { width: this.captured.width, height: this.captured.height, format: 'rgb565', frame: this.captured.frame, data, us: this.soc.nowUs() };
        this.captured = null;
      }
      return 0;
    }
    this.lastFrame = null; this.captured = null;
    return 0;
  }
}

// RGB565 big-endian frame bytes → RGBA (for UI preview / tests).
export function frameToRgba(frame) {
  const out = new Uint8ClampedArray(frame.width * frame.height * 4);
  for (let i = 0; i < frame.width * frame.height; i++) {
    const p = (frame.data[i * 2] << 8) | frame.data[i * 2 + 1];
    out[i * 4] = (p >> 11) * 255 / 31; out[i * 4 + 1] = ((p >> 5) & 63) * 255 / 63; out[i * 4 + 2] = (p & 31) * 255 / 31; out[i * 4 + 3] = 255;
  }
  return out;
}
