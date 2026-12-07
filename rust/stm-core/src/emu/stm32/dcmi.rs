//! DCMI (RM0390 section 15): `src/emu/stm32f446/dcmi.js` before the move. 8-bit capture with hardware sync, snapshot
//! or continuous, crop window, frame rate control, FIFO → DMA (DMA2 stream 1/7 channel 1).
//!
//! The camera is an object of the session (its picture comes from the screen): the JavaScript class of this model
//! answers its frame rate and size, hands over a line of pixels, and keeps the frame that was captured.

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;

const CR: u32 = 0x00;
const SR: u32 = 0x04;
const RIS: u32 = 0x08;
const IER: u32 = 0x0c;
const MIS: u32 = 0x10;
const ICR: u32 = 0x14;
const CWSTRT: u32 = 0x20;
const CWSIZE: u32 = 0x24;
const DR: u32 = 0x28;

/// What the JavaScript class does for the model (`_face`).
/// The camera of this capture: its frames per second, below 0 when no sensor is powered.
const FACE_CAMERA: u32 = 0;
/// A frame starts (a: whether it is captured): the camera counts it; the answer is its height.
const FACE_FRAME: u32 = 1;
/// The line `a` of the camera is made ready: the answer is its length in bytes.
const FACE_LINE: u32 = 2;
/// The line that was made ready is copied to `a` (`b` bytes).
const FACE_LINE_BYTES: u32 = 3;
/// The `b` bytes at `a` are a line of the frame being captured.
const FACE_CAPTURED: u32 = 4;
/// The frame being captured is complete.
const FACE_FRAME_END: u32 = 5;
const FACE_RESET: u32 = 6;

/// A frame starts; the events above it are the lines of the frame by their order.
const EV_FRAME: u32 = 0;

/// The frame whose lines are on their way.
#[derive(Default)]
struct Frame {
    used: bool,
    crop: bool,
    hoff: usize,
    cap: usize,
    /// The camera's line of each event.
    lines: Vec<f64>,
}

pub struct Dcmi {
    regs: Regs,
    fifo: RefCell<VecDeque<u32>>,
    events: RefCell<Vec<f64>>,
    frame: RefCell<Frame>,
    frame_us: Cell<f64>,
    frame_index: Cell<f64>,
    capturing: Cell<bool>,
    stop_after_frame: Cell<bool>,
    /// frames, lines, overruns
    stats: [Cell<f64>; 3],
}
impl Default for Dcmi {
    fn default() -> Self {
        Self::new()
    }
}
impl Dcmi {
    pub fn new() -> Dcmi {
        Dcmi {
            regs: Regs::new(0x400),
            fifo: RefCell::new(VecDeque::new()),
            events: RefCell::new(Vec::new()),
            frame: RefCell::new(Frame::default()),
            frame_us: Cell::new(0.0),
            frame_index: Cell::new(0.0),
            capturing: Cell::new(false),
            stop_after_frame: Cell::new(false),
            stats: Default::default(),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn count(&self, which: usize) {
        self.stats[which].set(self.stats[which].get() + 1.0);
    }
    fn cancel_events(&self) {
        let events = std::mem::take(&mut *self.events.borrow_mut());
        for handle in events {
            soc::cancel(handle);
        }
    }
    fn keep(&self, handle: f64) {
        self.events.borrow_mut().push(handle);
    }
    fn update_irq(&self) {
        soc::irq_number_own(78, self.get(RIS) & self.get(IER) & 0x1f != 0); // IRQ.DCMI
    }
    fn stop(&self) {
        self.cancel_events();
        self.capturing.set(false);
        self.fifo.borrow_mut().clear();
        self.regs.clear_bits(SR, 4);
        soc::dma_line(false);
    }
    fn start_capture(&self) {
        if self.capturing.get() {
            return;
        }
        let fps = soc::face(FACE_CAMERA, 0.0, 0.0);
        if fps < 0.0 {
            return; // no powered sensor: VSYNC never comes
        }
        self.capturing.set(true);
        self.stop_after_frame.set(false);
        let frame_us = 1e6 / fps;
        self.frame_us.set(frame_us);
        // Next frame starts at the next VSYNC.
        let next = (soc::now_us() / frame_us + 1e-9).ceil() * frame_us;
        self.keep(soc::at_us(next, EV_FRAME));
    }
    fn frame_start(&self) {
        if !self.capturing.get() || bit(self.get(CR), 14) == 0 {
            return;
        }
        // The events of the frame before are over (the one that is running was the last of them).
        self.events.borrow_mut().clear();
        let skip = [1.0, 2.0, 4.0, 1.0][field(self.get(CR), 8, 2) as usize];
        let used = self.frame_index.get() % skip == 0.0;
        self.frame_index.set(self.frame_index.get() + 1.0);
        let height = soc::face(FACE_FRAME, f64::from(u8::from(used)), 0.0);
        self.regs.set_bits(RIS, 1 << 3); // VSYNC
        self.update_irq();
        let frame_us = self.frame_us.get();
        let line_us = frame_us * 0.8 / height;
        let crop = bit(self.get(CR), 2) != 0;
        let (cw, cs) = (self.get(CWSTRT), self.get(CWSIZE));
        let (vst, hoff) = (f64::from(field(cw, 16, 13)), field(cw, 0, 14) as usize);
        let (vlines, cap) = (
            f64::from(field(cs, 16, 14) + 1),
            field(cs, 0, 14) as usize + 1,
        );
        let mut lines = Vec::new();
        let mut y = 0.0;
        while y < height {
            if !crop || (y >= vst && y < vst + vlines) {
                lines.push(y);
            }
            y += 1.0;
        }
        let count = lines.len();
        *self.frame.borrow_mut() = Frame {
            used,
            crop,
            hoff,
            cap,
            lines,
        };
        let now = soc::now_us();
        for i in 0..count {
            self.keep(soc::at_us(now + (i + 1) as f64 * line_us, 1 + i as u32));
        }
        if !used {
            self.keep(soc::at_us(now + frame_us, EV_FRAME));
        }
    }
    fn line(&self, i: usize) {
        let (y, crop, hoff, cap, last) = {
            let f = self.frame.borrow();
            if !self.capturing.get() || !f.used {
                return;
            }
            let Some(y) = f.lines.get(i).copied() else {
                return;
            };
            (y, f.crop, f.hoff, f.cap, i + 1 == f.lines.len())
        };
        let len = soc::face(FACE_LINE, y, 0.0) as usize;
        let mut data = vec![0u8; len];
        soc::face(
            FACE_LINE_BYTES,
            data.as_mut_ptr() as usize as f64,
            len as f64,
        );
        let bytes = if crop {
            &data[hoff.min(len)..hoff.saturating_add(cap).min(len)]
        } else {
            &data[..]
        };
        self.push_line(bytes);
        self.regs.set_bits(RIS, 1 << 4);
        self.count(1);
        self.update_irq();
        if last {
            self.frame_end();
        }
    }
    fn push_line(&self, bytes: &[u8]) {
        {
            let mut fifo = self.fifo.borrow_mut();
            if fifo.len() > 4096 {
                self.regs.set_bits(RIS, 2);
                self.count(2);
                fifo.clear();
            }
            // Bytes are packed little-endian into 32-bit words (first byte in bits 7:0).
            for word in bytes.chunks_exact(4) {
                fifo.push_back(u32::from_le_bytes([word[0], word[1], word[2], word[3]]));
            }
        }
        soc::face(
            FACE_CAPTURED,
            bytes.as_ptr() as usize as f64,
            bytes.len() as f64,
        );
        self.regs.set_bits(SR, 4);
        if bit(self.get(CR), 0) != 0 {
            soc::dma_line(true);
        }
    }
    fn frame_end(&self) {
        soc::service_dma(); // the FIFO is drained before the frame-end flag is raised
        self.count(0);
        self.regs.set_bits(RIS, 1);
        soc::face(FACE_FRAME_END, 0.0, 0.0);
        self.update_irq();
        if bit(self.get(CR), 1) != 0 || self.stop_after_frame.get() {
            // snapshot
            self.regs.clear_bits(CR, 1);
            self.capturing.set(false);
            return;
        }
        self.keep(soc::at_us(
            soc::now_us() + self.frame_us.get() * 0.2,
            EV_FRAME,
        ));
    }
}

impl Model for Dcmi {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.cancel_events();
        self.fifo.borrow_mut().clear();
        *self.frame.borrow_mut() = Frame::default();
        self.frame_index.set(0.0);
        self.capturing.set(false);
        for s in &self.stats {
            s.set(0.0);
        }
        soc::face(FACE_RESET, 0.0, 0.0);
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        match off {
            DR => {
                let (v, empty) = {
                    let mut fifo = self.fifo.borrow_mut();
                    (fifo.pop_front().unwrap_or(0), fifo.is_empty())
                };
                if empty {
                    self.regs.clear_bits(SR, 4);
                    soc::dma_line(false);
                }
                v
            }
            MIS => self.get(RIS) & self.get(IER),
            _ => self.get(off),
        }
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let old = r.get(off);
        let v = r.merge(off, value, mask);
        if off == ICR {
            r.set(RIS, r.get(RIS) & !(v & 0x1f));
            self.update_irq();
            return;
        }
        if off == RIS || off == MIS || off == SR {
            return;
        }
        r.set(off, v);
        if off == CR {
            if bit(v, 14) == 0 {
                self.stop();
                return;
            }
            if (bit(v, 0) != 0 && bit(old, 0) == 0) || (bit(old, 14) == 0 && bit(v, 0) != 0) {
                self.start_capture();
            }
            if bit(v, 0) == 0 && bit(old, 0) != 0 && bit(v, 1) == 0 {
                self.stop_after_frame.set(true);
            }
        }
        if off == IER {
            self.update_irq();
        }
    }
    fn event(&self, n: u32) {
        if n == EV_FRAME {
            self.frame_start();
        } else {
            self.line(n as usize - 1);
        }
    }
    /// 0 the FIFO's length; 1 whether a capture is under way; 2 the frames that started; 3 4 5 the frames, lines
    /// and overruns counted; 6 `updateIrq()`.
    fn call(&self, method: u32, _a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            0 => self.fifo.borrow().len() as f64,
            1 => f64::from(u8::from(self.capturing.get())),
            2 => self.frame_index.get(),
            3..=5 => self.stats[method as usize - 3].get(),
            _ => {
                self.update_irq();
                0.0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_packed_into_words_and_a_full_fifo_overruns() {
        let d = Dcmi::new();
        d.reset();
        d.push_line(&[1, 2, 3, 4, 5, 6, 7, 8, 9]);
        assert_eq!(d.read_reg(SR, 4, 0), 4, "the FIFO is not empty");
        assert_eq!(d.read_reg(DR, 4, 0), 0x0403_0201);
        assert_eq!(d.read_reg(DR, 4, 0), 0x0807_0605);
        assert_eq!(d.read_reg(SR, 4, 0), 0, "the ninth byte is not a word");
        for _ in 0..4098 {
            d.push_line(&[0; 4]);
        }
        assert_eq!(d.get(RIS) & 2, 2);
        assert_eq!(d.stats[2].get(), 1.0);
        assert_eq!(d.fifo.borrow().len(), 1);
    }

    #[test]
    fn the_flags_are_cleared_through_icr_and_masked_through_ier() {
        let d = Dcmi::new();
        d.reset();
        d.regs.set(RIS, 0x1b);
        d.write_reg(IER, 0x09, u32::MAX, 4);
        assert_eq!(d.read_reg(MIS, 4, 0), 0x09);
        d.write_reg(RIS, 0, u32::MAX, 4);
        assert_eq!(d.get(RIS), 0x1b, "RIS is read-only");
        d.write_reg(ICR, 0x08, u32::MAX, 4);
        assert_eq!(d.read_reg(MIS, 4, 0), 0x01);
    }
}
