//! USART1/2/3/6 and UART4/5 (RM0390 section 25): `src/emu/stm32f446/usart.js` before the move. Asynchronous frames
//! with baud from BRR and the APB clock, status flags, interrupts, DMA requests and synchronous master mode (CLKEN)
//! clocking a CK pin.
//!
//! The registers, the flags and the transmit / receive state are here. The pins, the waveforms on the signal lines
//! and the outside (the terminal, a device on the synchronous bus) are the JavaScript class's: the lines are objects
//! the session holds by name, so the model asks its face to put a frame on them and is told what came in.

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::Cell;

const SR: u32 = 0x00;
const DR: u32 = 0x04;
const BRR: u32 = 0x08;
const CR1: u32 = 0x0c;
const CR2: u32 = 0x10;
const CR3: u32 = 0x14;

/// What the JavaScript class does for the model (`_face`).
const FACE_PUBLISH: u32 = 0;
const FACE_TRANSFER: u32 = 1;
const FACE_BREAK: u32 = 2;
const FACE_EVENT: u32 = 3;
const FACE_RX_START: u32 = 4;
/// The timed events of the model.
const EV_PREAMBLE: u32 = 1;
const EV_BREAK_END: u32 = 2;
const EV_TX_DONE: u32 = 3;

const PARITY_NONE: u32 = 0;
const PARITY_EVEN: u32 = 1;
const PARITY_ODD: u32 = 2;

pub struct Usart {
    regs: Regs,
    /// A USART (not a UART): it has the synchronous mode.
    synchronous: Cell<bool>,
    apb2: Cell<bool>,
    irq: Cell<u32>,
    tx_busy: Cell<bool>,
    tx_pending: Cell<Option<u32>>,
    tx_event: Cell<f64>,
    /// The frame on the line and its length in bits, for when it is done.
    tx_frame: Cell<(u32, u32)>,
    rdr: Cell<u32>,
    sr_read: Cell<bool>,
    /// A byte came in that the terminal has not been told of yet.
    last_rx: Cell<bool>,
    stats: [Cell<f64>; 3],
}
impl Default for Usart {
    fn default() -> Self {
        Self::new()
    }
}
impl Usart {
    pub fn new() -> Usart {
        Usart {
            regs: Regs::new(0x400),
            synchronous: Cell::new(false),
            apb2: Cell::new(false),
            irq: Cell::new(0),
            tx_busy: Cell::new(false),
            tx_pending: Cell::new(None),
            tx_event: Cell::new(0.0),
            tx_frame: Cell::new((0, 8)),
            rdr: Cell::new(0),
            sr_read: Cell::new(false),
            last_rx: Cell::new(false),
            stats: [Cell::new(0.0), Cell::new(0.0), Cell::new(0.0)],
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn count(&self, which: usize) {
        self.stats[which].set(self.stats[which].get() + 1.0);
    }
    fn pclk(&self) -> f64 {
        soc::clock(if self.apb2.get() { 3 } else { 2 })
    }
    fn baud(&self) -> f64 {
        let brr = self.get(BRR) & 0xffff;
        if brr == 0 {
            return 0.0;
        }
        if bit(self.get(CR1), 15) != 0 {
            let div = f64::from(brr >> 4) + f64::from(brr & 7) / 8.0;
            return self.pclk() / (8.0 * div);
        }
        self.pclk() / f64::from(brr)
    }
    fn frame_bits(&self) -> u32 {
        if bit(self.get(CR1), 12) != 0 {
            9
        } else {
            8
        }
    }
    fn stop_bits(&self) -> f64 {
        [1.0, 0.5, 2.0, 1.5][field(self.get(CR2), 12, 2) as usize]
    }
    fn parity(&self) -> u32 {
        let cr1 = self.get(CR1);
        if bit(cr1, 10) == 0 {
            PARITY_NONE
        } else if bit(cr1, 9) != 0 {
            PARITY_ODD
        } else {
            PARITY_EVEN
        }
    }
    fn enabled(&self) -> bool {
        bit(self.get(CR1), 13) != 0
    }
    fn tx_enabled(&self) -> bool {
        self.enabled() && bit(self.get(CR1), 3) != 0
    }
    fn rx_enabled(&self) -> bool {
        self.enabled() && bit(self.get(CR1), 2) != 0
    }
    fn sync_mode(&self) -> bool {
        self.synchronous.get() && bit(self.get(CR2), 11) != 0
    }
    fn frame_us(&self) -> f64 {
        let b = self.baud();
        if b != 0.0 && !b.is_nan() {
            (1.0 + f64::from(self.frame_bits()) + self.stop_bits()) * 1e6 / b
        } else {
            0.0
        }
    }
    /// `baud() || 9600`.
    fn baud_or_default(&self) -> f64 {
        let b = self.baud();
        if b != 0.0 && !b.is_nan() {
            b
        } else {
            9600.0
        }
    }
    fn publish_tx(&self) {
        soc::face(FACE_PUBLISH, 0.0, 0.0);
    }

    // ------------------------------------------------------------- transmit
    fn idle_preamble(&self) {
        self.tx_busy.set(true);
        let us = match self.frame_us() {
            us if us != 0.0 && !us.is_nan() => us,
            _ => 1.0,
        };
        self.tx_event.set(soc::after(us, EV_PREAMBLE, true));
    }
    fn send_break(&self) {
        if !self.tx_enabled() {
            return;
        }
        let bit_us = 1e6 / self.baud_or_default();
        soc::face(FACE_BREAK, bit_us, f64::from(self.frame_bits()));
        soc::after(
            bit_us * f64::from(self.frame_bits() + 2),
            EV_BREAK_END,
            false,
        );
    }
    fn start_tx(&self) {
        if self.tx_busy.get() {
            return;
        }
        let Some(data) = self.tx_pending.take() else {
            return;
        };
        self.regs.set_bits(SR, 0x80); // DR -> shift register: TXE
        self.tx_busy.set(true);
        let t0 = soc::now_us();
        let n = self.frame_bits();
        // Frame bits: with parity enabled the MSB of the frame is the parity bit.
        let mut frame = data & ((1 << n) - 1);
        let parity = self.parity();
        if parity != PARITY_NONE {
            let data_bits = n - 1;
            let payload = data & ((1 << data_bits) - 1);
            let ones = payload.count_ones();
            let p = if parity == PARITY_EVEN {
                ones & 1
            } else {
                (ones & 1) ^ 1
            };
            frame = payload | (p << data_bits);
        }
        self.tx_frame.set((frame, n));
        // The face puts the frame on the lines (asynchronous, or clocked) and answers when it ends.
        let end = soc::face(FACE_TRANSFER, f64::from(frame), t0);
        self.tx_event.set(soc::at_us(end, EV_TX_DONE));
        self.update_irq();
        self.dma_lines();
    }

    // ------------------------------------------------------------- receive
    /// A frame the receiver decoded: its value and its errors (parity 1, framing 2, noise 4).
    fn received(&self, value: f64, flags: u32) {
        if !self.rx_enabled() {
            return;
        }
        let n = self.frame_bits();
        let mut value = (value as i64 as u32) & ((1 << n) - 1);
        if self.parity() != PARITY_NONE {
            value &= (1 << (n - 1)) - 1;
        }
        self.store_rx(value, flags);
    }
    fn store_rx(&self, value: u32, errors: u32) {
        let sr = self.get(SR);
        if bit(sr, 5) != 0 {
            // ORE: data lost
            self.regs.set_bits(SR, 1 << 3);
            self.count(2);
            self.update_irq();
            return;
        }
        self.rdr.set(value);
        self.last_rx.set(true);
        self.count(1);
        let flags = (1 << 5) | (errors & 7);
        if flags & 7 != 0 {
            self.count(2);
        }
        self.regs.set_bits(SR, flags);
        self.update_irq();
        self.dma_lines();
    }

    // ------------------------------------------------------------- irq / dma
    fn update_irq(&self) {
        let (sr, cr1, cr3) = (self.get(SR), self.get(CR1), self.get(CR3));
        let on = (bit(cr1, 7) != 0 && bit(sr, 7) != 0)
            || (bit(cr1, 6) != 0 && bit(sr, 6) != 0)
            || (bit(cr1, 5) != 0 && (bit(sr, 5) != 0 || bit(sr, 3) != 0))
            || (bit(cr1, 4) != 0 && bit(sr, 4) != 0)
            || (bit(cr1, 8) != 0 && bit(sr, 0) != 0)
            || (bit(cr3, 0) != 0 && bit(cr3, 6) != 0 && sr & 0x0e != 0);
        soc::irq_number_own(self.irq.get(), on);
    }
    fn dma_lines(&self) {
        let (sr, cr3) = (self.get(SR), self.get(CR3));
        soc::dma_line_of(
            soc::SUFFIX_TX,
            bit(cr3, 7) != 0 && bit(sr, 7) != 0 && self.tx_enabled(),
        );
        soc::dma_line_of(soc::SUFFIX_RX, bit(cr3, 6) != 0 && bit(sr, 5) != 0);
    }
}

const M_CONFIGURE: u32 = 0;
const M_BAUD: u32 = 1;
const M_FRAME_BITS: u32 = 2;
const M_STOP_BITS: u32 = 3;
const M_PARITY: u32 = 4;
const M_ENABLED: u32 = 5;
const M_TX_ENABLED: u32 = 6;
const M_RX_ENABLED: u32 = 7;
const M_SYNC_MODE: u32 = 8;
const M_FRAME_US: u32 = 9;
const M_AF_OUTPUT: u32 = 10;
const M_RECEIVED: u32 = 11;
const M_STORE_RX: u32 = 12;
const M_IDLE: u32 = 13;
const M_STAT: u32 = 14;
const M_UPDATE_IRQ: u32 = 15;
const M_DMA_LINES: u32 = 16;
const M_RDR: u32 = 17;
const M_TX_BUSY: u32 = 18;

impl Model for Usart {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        self.regs.clear();
        self.regs.set(SR, 0x00c0);
        self.tx_busy.set(false);
        self.tx_pending.set(None);
        soc::cancel(self.tx_event.take());
        self.rdr.set(0);
        self.sr_read.set(false);
        for s in &self.stats {
            s.set(0.0);
        }
        self.publish_tx();
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        if off == SR {
            self.sr_read.set(true);
            return self.get(SR);
        }
        if off == DR {
            let sr = self.get(SR);
            // Reading DR clears RXNE; after an SR read it also clears PE/FE/NF/ORE/IDLE.
            let mut clear = 1 << 5;
            if self.sr_read.get() {
                clear |= 0x1f;
            }
            self.regs.set(SR, sr & !clear);
            self.sr_read.set(false);
            self.update_irq();
            self.dma_lines();
            if self.last_rx.replace(false) {
                soc::face(FACE_EVENT, 0.0, f64::from(self.rdr.get() & 0xff));
            }
            return self.rdr.get();
        }
        self.get(off)
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let old = r.get(off);
        let v = r.merge(off, value, mask);
        match off {
            SR => {
                // rc_w0 for CTS, LBD, TC, RXNE
                let clearable = 0x0360;
                r.set(SR, (old & !clearable) | (old & v & clearable));
                self.update_irq();
                self.dma_lines();
                return;
            }
            DR => {
                self.sr_read.set(false);
                if !self.tx_enabled() {
                    return;
                }
                r.clear_bits(SR, 0xc0);
                self.tx_pending.set(Some(v & 0x1ff));
                self.start_tx();
                self.update_irq();
                self.dma_lines();
                return;
            }
            CR1 => {
                r.set(CR1, v);
                let te_on = bit(v, 3) != 0 && bit(v, 13) != 0;
                let was_on = bit(old, 3) != 0 && bit(old, 13) != 0;
                if te_on && !was_on && !self.tx_busy.get() {
                    self.idle_preamble();
                }
                if bit(v, 0) != 0 && bit(old, 0) == 0 {
                    self.send_break();
                }
                if !self.rx_enabled() {
                    r.clear_bits(SR, 0x3f);
                } else if !(bit(old, 2) != 0 && bit(old, 13) != 0) {
                    soc::face(FACE_RX_START, 0.0, 0.0);
                }
                self.publish_tx();
            }
            CR2 | CR3 => {
                r.set(off, v);
                self.publish_tx();
            }
            _ => r.set(off, v),
        }
        self.update_irq();
        self.dma_lines();
    }
    fn event(&self, n: u32) {
        match n {
            EV_PREAMBLE => {
                self.tx_busy.set(false);
                self.tx_event.set(0.0);
                self.start_tx();
                if self.tx_pending.get().is_none() {
                    self.regs.set_bits(SR, 0x40);
                    self.update_irq();
                }
            }
            EV_BREAK_END => self.regs.clear_bits(CR1, 1),
            EV_TX_DONE => {
                self.tx_event.set(0.0);
                self.tx_busy.set(false);
                self.count(0);
                let (frame, n) = self.tx_frame.get();
                let byte = if self.parity() != PARITY_NONE {
                    frame & ((1 << (n - 1)) - 1)
                } else {
                    frame & 0xff
                };
                soc::face(FACE_EVENT, 1.0, f64::from(byte & 0xff));
                if self.tx_pending.get().is_some() {
                    self.start_tx();
                } else {
                    self.regs.set_bits(SR, 0x40); // TC
                }
                self.update_irq();
                self.dma_lines();
            }
            _ => {}
        }
    }
    fn call(&self, method: u32, a: f64, b: f64, c: f64) -> f64 {
        let flag = |on: bool| f64::from(u8::from(on));
        match method {
            // Whether it has the synchronous mode, whether it is on APB2, its interrupt.
            M_CONFIGURE => {
                self.synchronous.set(a != 0.0);
                self.apb2.set(b != 0.0);
                self.irq.set(c as u32);
                0.0
            }
            M_BAUD => self.baud(),
            M_FRAME_BITS => f64::from(self.frame_bits()),
            M_STOP_BITS => self.stop_bits(),
            M_PARITY => f64::from(self.parity()),
            M_ENABLED => flag(self.enabled()),
            M_TX_ENABLED => flag(self.tx_enabled()),
            M_RX_ENABLED => flag(self.rx_enabled()),
            M_SYNC_MODE => flag(self.sync_mode()),
            M_FRAME_US => self.frame_us(),
            // `afOutput(role)`: TX (0), CK (1), RTS (2); -1 for null, else the level.
            M_AF_OUTPUT => match a as u32 {
                0 if self.tx_enabled() => 1.0,
                1 if self.sync_mode() && self.tx_enabled() => f64::from(bit(self.get(CR2), 10)),
                2 if self.enabled() && bit(self.get(CR3), 8) != 0 => 0.0,
                _ => -1.0,
            },
            M_RECEIVED => {
                self.received(a, b as u32);
                0.0
            }
            M_STORE_RX => {
                self.store_rx(a as i64 as u32, b as u32);
                0.0
            }
            // The line was idle for a frame after the last one.
            M_IDLE => {
                if self.rx_enabled() {
                    self.regs.set_bits(SR, 1 << 4);
                    self.update_irq();
                }
                0.0
            }
            M_STAT => self.stats.get(a as usize).map_or(0.0, Cell::get),
            M_UPDATE_IRQ => {
                self.update_irq();
                0.0
            }
            M_DMA_LINES => {
                self.dma_lines();
                0.0
            }
            M_RDR => f64::from(self.rdr.get()),
            M_TX_BUSY => flag(self.tx_busy.get()),
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usart() -> Usart {
        let u = Usart::new();
        u.call(M_CONFIGURE, 1.0, 0.0, 38.0);
        u.reset();
        u
    }
    #[test]
    fn the_baud_rate_follows_brr_and_oversampling() {
        let u = usart();
        assert_eq!(u.baud(), 0.0);
        u.write_reg(BRR, 0x8b, u32::MAX, 4); // 16 MHz / 139
        assert_eq!(u.baud(), 16e6 / 139.0);
        u.write_reg(CR1, 1 << 15, u32::MAX, 4); // OVER8: mantissa 8, fraction 3/8
        assert_eq!(u.baud(), 16e6 / (8.0 * (8.0 + 3.0 / 8.0)));
        assert_eq!(
            (u.frame_bits(), u.stop_bits(), u.parity()),
            (8, 1.0, PARITY_NONE)
        );
    }
    #[test]
    fn a_received_byte_sets_rxne_and_a_second_one_overruns() {
        let u = usart();
        u.write_reg(CR1, (1 << 13) | (1 << 2), u32::MAX, 4);
        u.received(f64::from(0x141u32), 0);
        assert_eq!(u.rdr.get(), 0x41, "eight data bits");
        assert_eq!(u.get(SR) & 0x20, 0x20);
        u.received(66.0, 0);
        assert_eq!(u.get(SR) & 0x08, 0x08, "ORE");
        assert_eq!(u.read_reg(SR, 4, 0) & 0x28, 0x28);
        assert_eq!(u.read_reg(DR, 4, 0), 0x41);
        assert_eq!(u.get(SR) & 0x3f, 0, "DR after SR clears the errors too");
    }
}
