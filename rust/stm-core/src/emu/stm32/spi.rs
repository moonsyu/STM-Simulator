//! SPI1..4 (RM0390 section 26): `src/emu/stm32f446/spi.js` before the move. Master full duplex / receive-only,
//! 8/16-bit frames at PCLK/2^(BR+1), CPOL/CPHA, LSB first, hardware NSS output, TXE/RXNE/BSY/OVR/MODF flags,
//! interrupts and DMA. Slave mode (software NSS) for another emulated board's master: each byte it clocks lands in
//! DR (OVR when the program has not read the last one) and takes the byte the program wrote. I2S master transmit
//! (SPI2/SPI3 I2SMOD) produces audio samples for a connected I2S amplifier.
//!
//! The registers, the flags, the frame timing and the CRC are here. The pins, the exchange with the device on the
//! bus, the waveform on the signal lines and the audio samples are the JavaScript class's.

use crate::emu::periph::{bit, field, soc, Model, Regs};
use std::cell::Cell;

const CR1: u32 = 0x00;
const CR2: u32 = 0x04;
const SR: u32 = 0x08;
const DR: u32 = 0x0c;
const CRCPR: u32 = 0x10;
const RXCRCR: u32 = 0x14;
const TXCRCR: u32 = 0x18;
const I2SCFGR: u32 = 0x1c;
const I2SPR: u32 = 0x20;

/// What the JavaScript class does for the model (`_face`).
const FACE_PUBLISH_NSS: u32 = 0;
const FACE_PUBLISH: u32 = 1;
/// A frame goes out: the word sent and when; the answer is the word that came back.
const FACE_FRAME: u32 = 2;
const FACE_I2S_CLOCK: u32 = 3;
const FACE_I2S_SAMPLE: u32 = 4;
const FACE_I2S_BLOCK: u32 = 5;
const FACE_I2S_CLEAR: u32 = 6;
/// The end of a frame: the low 16 bits are the word that came back.
const EV_FRAME: u32 = 0x1_0000;
const EV_I2S: u32 = 2;

fn crc_step(crc: u32, data: u32, poly: u32, bits: u32) -> u32 {
    let (top, mask) = (1u32 << (bits - 1), (1u32 << bits) - 1);
    let mut crc = crc;
    for i in (0..bits).rev() {
        let b = ((data >> i) & 1) ^ u32::from(crc & top != 0);
        crc = ((crc << 1) & mask) ^ if b != 0 { poly } else { 0 };
    }
    crc & mask
}

pub struct Spi {
    regs: Regs,
    apb2: Cell<bool>,
    irq: Cell<u32>,
    tx_buf: Cell<Option<u32>>,
    rx_buf: Cell<u32>,
    busy: Cell<bool>,
    event: Cell<f64>,
    /// The last byte a slave sent (sent again while the program writes none).
    last_tx: Cell<Option<u32>>,
    frames: Cell<f64>,
    /// The audio samples the JavaScript side holds for the amplifier.
    i2s_samples: Cell<u32>,
    toggle_channel: Cell<bool>,
}
impl Default for Spi {
    fn default() -> Self {
        Self::new()
    }
}
impl Spi {
    pub fn new() -> Spi {
        Spi {
            regs: Regs::new(0x400),
            apb2: Cell::new(false),
            irq: Cell::new(0),
            tx_buf: Cell::new(None),
            rx_buf: Cell::new(0),
            busy: Cell::new(false),
            event: Cell::new(0.0),
            last_tx: Cell::new(None),
            frames: Cell::new(0.0),
            i2s_samples: Cell::new(0),
            toggle_channel: Cell::new(false),
        }
    }
    fn get(&self, off: u32) -> u32 {
        self.regs.get(off)
    }
    fn pclk(&self) -> f64 {
        soc::clock(if self.apb2.get() { 3 } else { 2 })
    }
    fn i2s(&self) -> bool {
        bit(self.get(I2SCFGR), 11) != 0
    }
    fn master(&self) -> bool {
        bit(self.get(CR1), 2) != 0
    }
    fn enabled(&self) -> bool {
        if self.i2s() {
            bit(self.get(I2SCFGR), 10) != 0
        } else {
            bit(self.get(CR1), 6) != 0
        }
    }
    fn bits(&self) -> u32 {
        if bit(self.get(CR1), 11) != 0 {
            16
        } else {
            8
        }
    }
    fn sck_hz(&self) -> f64 {
        self.pclk() / f64::from(2u32 << field(self.get(CR1), 3, 3))
    }
    fn receive_only(&self) -> bool {
        let c = self.get(CR1);
        bit(c, 10) != 0 || (bit(c, 15) != 0 && bit(c, 14) == 0)
    }
    fn publish(&self) {
        soc::face(FACE_PUBLISH, 0.0, 0.0);
    }
    fn count_frame(&self) {
        self.frames.set(self.frames.get() + 1.0);
    }
    /// `startFrame(dummy)`: the word in the buffer goes out, or `dummy` when there is none.
    fn start_frame(&self, dummy: Option<u32>) {
        if !self.master() || !self.enabled() {
            return;
        }
        let Some(tx) = self.tx_buf.get().or(dummy) else {
            return;
        };
        self.tx_buf.set(None);
        self.regs.set_bits(SR, 0x82); // TXE (buffer moved to shift register) + BSY
        self.busy.set(true);
        let bits = self.bits();
        let us = f64::from(bits) * 1e6 / self.sck_hz();
        let t0 = soc::now_us();
        let send = if self.receive_only() { 0xffff } else { tx };
        // The face exchanges the bytes with the device on the bus and draws the frame; it answers what came back.
        let rx = soc::face(FACE_FRAME, f64::from(send), t0) as u32;
        if bit(self.get(CR1), 13) != 0 {
            let poly = self.get(CRCPR) & 0xffff;
            self.regs
                .set(TXCRCR, crc_step(self.get(TXCRCR), send, poly, bits));
            self.regs
                .set(RXCRCR, crc_step(self.get(RXCRCR), rx, poly, bits));
        }
        self.update_irq();
        self.dma_lines();
        // The event carries what its frame brings back: a frame started over another (receive-only, re-enabled
        // while busy) has its own end, as it had.
        self.event
            .set(soc::after(us, EV_FRAME | (rx & 0xffff), true));
    }
    fn slave_selected(&self) -> bool {
        let c = self.get(CR1);
        !self.i2s() && !self.master() && self.enabled() && bit(c, 9) != 0 && bit(c, 8) == 0
    }
    fn slave_exchange(&self, byte: u32) -> u32 {
        let out = self.tx_buf.get().or(self.last_tx.get()).unwrap_or(0);
        if let Some(tx) = self.tx_buf.take() {
            self.last_tx.set(Some(tx));
            self.regs.set_bits(SR, 2);
        }
        if bit(self.get(SR), 0) != 0 {
            self.regs.set_bits(SR, 1 << 6);
        } else {
            self.rx_buf.set(byte & 0xff);
            self.regs.set_bits(SR, 1);
        }
        self.count_frame();
        self.update_irq();
        self.dma_lines();
        out & 0xff
    }
    // ------------------------------------------------------------ I2S master TX
    fn i2s_rate(&self) -> f64 {
        let pr = self.get(I2SPR);
        let (div, odd) = (f64::from(pr & 0xff), f64::from(bit(pr, 8)));
        let chlen = if bit(self.get(I2SCFGR), 0) != 0 {
            32.0
        } else {
            16.0
        };
        let clk = soc::face(FACE_I2S_CLOCK, 0.0, 0.0);
        let mck = if bit(pr, 9) != 0 {
            8.0 / (chlen / 16.0)
        } else {
            1.0
        };
        clk / ((chlen * 2.0) * ((2.0 * div) + odd) * mck)
    }
    fn i2s_write(&self, sample: u32) {
        self.regs.clear_bits(SR, 2);
        soc::face(FACE_I2S_SAMPLE, f64::from(sample), 0.0);
        self.i2s_samples.set(self.i2s_samples.get() + 1);
        let half_us = 1e6 / self.i2s_rate() / 2.0;
        self.busy.set(true);
        soc::cancel(self.event.take());
        self.event.set(soc::after(half_us, EV_I2S, true));
    }
    // ------------------------------------------------------------ irq / dma
    fn update_irq(&self) {
        let (sr, cr2) = (self.get(SR), self.get(CR2));
        let on = (bit(cr2, 7) != 0 && bit(sr, 1) != 0)
            || (bit(cr2, 6) != 0 && bit(sr, 0) != 0)
            || (bit(cr2, 5) != 0 && sr & 0x160 != 0);
        soc::irq_number_own(self.irq.get(), on);
    }
    fn dma_lines(&self) {
        let (sr, cr2) = (self.get(SR), self.get(CR2));
        soc::dma_line_of(
            soc::SUFFIX_TX,
            bit(cr2, 1) != 0
                && bit(sr, 1) != 0
                && self.enabled()
                && (self.i2s() || !self.receive_only()),
        );
        soc::dma_line_of(soc::SUFFIX_RX, bit(cr2, 0) != 0 && bit(sr, 0) != 0);
    }
}

const M_CONFIGURE: u32 = 0;
const M_I2S: u32 = 1;
const M_MASTER: u32 = 2;
const M_ENABLED: u32 = 3;
const M_BITS: u32 = 4;
const M_SCK_HZ: u32 = 5;
const M_RECEIVE_ONLY: u32 = 6;
const M_AF_OUTPUT: u32 = 7;
const M_SLAVE_SELECTED: u32 = 8;
const M_SLAVE_EXCHANGE: u32 = 9;
const M_FRAMES: u32 = 10;
const M_I2S_RATE: u32 = 11;
const M_UPDATE_IRQ: u32 = 12;
const M_DMA_LINES: u32 = 13;
const M_BUSY: u32 = 14;
const M_RX_BUF: u32 = 15;
const M_TX_BUF: u32 = 16;

impl Model for Spi {
    fn regs(&self) -> &Regs {
        &self.regs
    }
    fn reset(&self) {
        let r = &self.regs;
        r.clear();
        r.set(SR, 0x0002);
        r.set(CRCPR, 7);
        r.set(I2SPR, 2);
        self.tx_buf.set(None);
        self.rx_buf.set(0);
        self.busy.set(false);
        soc::cancel(self.event.take());
        self.i2s_samples.set(0);
        soc::face(FACE_I2S_CLEAR, 0.0, 0.0);
        self.frames.set(0.0);
        soc::face(FACE_PUBLISH_NSS, 0.0, 0.0);
    }
    fn read_reg(&self, off: u32, _size: u32, _shift: u32) -> u32 {
        if off == DR {
            let v = self.rx_buf.get();
            self.regs.clear_bits(SR, 1);
            self.update_irq();
            self.dma_lines();
            if self.receive_only() && self.master() && self.enabled() && !self.busy.get() {
                self.start_frame(Some(0xffff));
            }
            return v;
        }
        self.get(off)
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.regs;
        let old = r.get(off);
        let v = r.merge(off, value, mask);
        match off {
            DR => {
                if self.i2s() {
                    self.i2s_write(v & 0xffff);
                    return;
                }
                if !self.enabled() {
                    self.tx_buf.set(Some(v & 0xffff));
                    r.clear_bits(SR, 2);
                    return;
                }
                self.tx_buf
                    .set(Some(if mask == 0xff { v & 0xff } else { v & 0xffff }));
                r.clear_bits(SR, 2);
                if !self.busy.get() {
                    self.start_frame(None);
                }
            }
            // CRCERR rc_w0
            SR => r.set(SR, (old & !0x10) | (old & v & 0x10)),
            CR1 => {
                r.set(CR1, v);
                // MODF: master with software NSS and SSI = 0.
                if bit(v, 2) != 0 && bit(v, 9) != 0 && bit(v, 8) == 0 && bit(v, 6) != 0 {
                    r.set_bits(SR, 1 << 5);
                    r.clear_bits(CR1, 0x44);
                }
                if bit(v, 13) != 0 && bit(old, 13) == 0 {
                    r.set(TXCRCR, 0);
                    r.set(RXCRCR, 0);
                }
                if bit(v, 6) != 0 && bit(old, 6) == 0 {
                    if self.tx_buf.get().is_some() && !self.busy.get() {
                        self.start_frame(None);
                    } else if self.receive_only() && self.master() {
                        self.start_frame(Some(0xffff));
                    }
                }
                if bit(v, 6) == 0 {
                    soc::cancel(self.event.take());
                    self.busy.set(false);
                    r.clear_bits(SR, 0x80);
                    r.set_bits(SR, 2);
                    self.tx_buf.set(None);
                }
                self.publish();
            }
            CR2 => {
                r.set(CR2, v);
                self.publish();
            }
            I2SCFGR => {
                r.set(I2SCFGR, v);
                if bit(v, 11) != 0 && bit(v, 10) != 0 && bit(old, 10) == 0 {
                    r.set_bits(SR, 2);
                }
                self.publish();
            }
            _ => r.set(off, v),
        }
        self.update_irq();
        self.dma_lines();
    }
    fn event(&self, n: u32) {
        let r = &self.regs;
        if n & EV_FRAME != 0 {
            let rx = n & 0xffff;
            self.event.set(0.0);
            self.busy.set(false);
            self.count_frame();
            if bit(r.get(SR), 0) != 0 {
                r.set_bits(SR, 1 << 6); // OVR: data lost
            } else {
                self.rx_buf.set(rx);
                r.set_bits(SR, 1);
            }
            if self.tx_buf.get().is_some() {
                self.start_frame(None);
            } else if self.receive_only() && self.enabled() && bit(r.get(SR), 0) == 0 {
                self.start_frame(Some(0xffff));
            } else {
                r.clear_bits(SR, 0x80);
            }
        } else {
            self.event.set(0.0);
            self.busy.set(false);
            r.set_bits(SR, 2);
            let toggled = !self.toggle_channel.get();
            self.toggle_channel.set(toggled);
            if toggled {
                r.set_bits(SR, 4);
            } else {
                r.clear_bits(SR, 4);
            }
            if self.i2s_samples.get() >= 128 {
                soc::face(FACE_I2S_BLOCK, self.i2s_rate(), 0.0);
                self.i2s_samples.set(0);
            }
        }
        self.update_irq();
        self.dma_lines();
    }
    fn call(&self, method: u32, a: f64, b: f64, _c: f64) -> f64 {
        let flag = |on: bool| f64::from(u8::from(on));
        match method {
            // Whether it is on APB2, and its interrupt.
            M_CONFIGURE => {
                self.apb2.set(a != 0.0);
                self.irq.set(b as u32);
                0.0
            }
            M_I2S => flag(self.i2s()),
            M_MASTER => flag(self.master()),
            M_ENABLED => flag(self.enabled()),
            M_BITS => f64::from(self.bits()),
            M_SCK_HZ => self.sck_hz(),
            M_RECEIVE_ONLY => flag(self.receive_only()),
            // `afOutput(role)`: SCK (0), MOSI (1), NSS (2); -1 for null, else the level.
            M_AF_OUTPUT => {
                let c = self.get(CR1);
                match a as u32 {
                    0 if self.master() && (self.enabled() || self.i2s()) => {
                        f64::from(if self.i2s() {
                            bit(self.get(I2SCFGR), 3)
                        } else {
                            bit(c, 1)
                        })
                    }
                    1 if self.master() && self.enabled() && !self.receive_only() => 1.0,
                    2 if self.master() && bit(self.get(CR2), 2) != 0 && self.enabled() => 0.0,
                    _ => -1.0,
                }
            }
            M_SLAVE_SELECTED => flag(self.slave_selected()),
            M_SLAVE_EXCHANGE => f64::from(self.slave_exchange(a as i64 as u32)),
            M_FRAMES => self.frames.get(),
            M_I2S_RATE => self.i2s_rate(),
            M_UPDATE_IRQ => {
                self.update_irq();
                0.0
            }
            M_DMA_LINES => {
                self.dma_lines();
                0.0
            }
            M_BUSY => flag(self.busy.get()),
            M_RX_BUF => f64::from(self.rx_buf.get()),
            M_TX_BUF => self.tx_buf.get().map_or(-1.0, f64::from),
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crc_follows_the_polynomial() {
        // CRC-8 with polynomial 7 of 0x31, from 0: the bytewise table value.
        assert_eq!(crc_step(0, 0x31, 7, 8), 0x97);
        assert_eq!(crc_step(0, 0, 0x1021, 16), 0);
        assert_eq!(crc_step(0, 0x0001, 0x1021, 16), 0x1021);
    }
    #[test]
    fn a_slave_takes_the_byte_clocked_in_and_gives_the_one_written() {
        let s = Spi::new();
        s.reset();
        s.write_reg(CR1, (1 << 6) | (1 << 9), u32::MAX, 4); // SPE, SSM, SSI = 0: a selected slave
        assert!(s.slave_selected());
        s.write_reg(DR, 0x5a, 0xff, 1);
        assert_eq!(s.slave_exchange(0xa5), 0x5a);
        assert_eq!(s.read_reg(DR, 4, 0), 0xa5);
        assert_eq!(s.slave_exchange(1), 0x5a, "the last byte again");
        assert_eq!(s.slave_exchange(2), 0x5a);
        assert_eq!(s.get(SR) & 0x40, 0x40, "OVR: the byte before was not read");
    }
}
