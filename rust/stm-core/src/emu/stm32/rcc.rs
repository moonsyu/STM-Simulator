//! RCC of the STM32F446 (RM0390 section 6) and of the STM32F103 (RM0008 section 7): `src/emu/stm32f446/rcc.js` and
//! `src/emu/stm32f103/rcc.js` before the move. Oscillator ready flags follow the ON bits after short delays, SYSCLK
//! switches only to a ready source, and every change of a bus frequency goes to the chip (`soc.setClock`).

use crate::emu::periph::{bit, field, named, soc, Model, Regs};
use std::cell::{Cell, RefCell};

pub const HSI_HZ: f64 = 16e6;
pub const HSE_HZ: f64 = 8e6;
pub const LSE_HZ: f64 = 32768.0;
pub const F1_HSI_HZ: f64 = 8e6;
pub const F1_HSE_HZ: f64 = 8e6;

type Bits = &'static [(&'static str, u32)];
/// The enable registers and the bit of each peripheral in them, in the order of the tables of rcc.js.
const ENABLE_BITS: &[(u32, Bits)] = &[
    (
        0x30,
        &[
            ("GPIOA", 0),
            ("GPIOB", 1),
            ("GPIOC", 2),
            ("GPIOD", 3),
            ("GPIOE", 4),
            ("GPIOF", 5),
            ("GPIOG", 6),
            ("GPIOH", 7),
            ("CRC", 12),
            ("BKPSRAM", 18),
            ("DMA1", 21),
            ("DMA2", 22),
            ("OTGHS", 29),
        ],
    ),
    (0x34, &[("DCMI", 0), ("OTGFS", 7)]),
    (0x38, &[("FMC", 0), ("QSPI", 1)]),
    (
        0x40,
        &[
            ("TIM2", 0),
            ("TIM3", 1),
            ("TIM4", 2),
            ("TIM5", 3),
            ("TIM6", 4),
            ("TIM7", 5),
            ("TIM12", 6),
            ("TIM13", 7),
            ("TIM14", 8),
            ("WWDG", 11),
            ("SPI2", 14),
            ("SPI3", 15),
            ("SPDIFRX", 16),
            ("USART2", 17),
            ("USART3", 18),
            ("UART4", 19),
            ("UART5", 20),
            ("I2C1", 21),
            ("I2C2", 22),
            ("I2C3", 23),
            ("FMPI2C1", 24),
            ("CAN1", 25),
            ("CAN2", 26),
            ("CEC", 27),
            ("PWR", 28),
            ("DAC", 29),
        ],
    ),
    (
        0x44,
        &[
            ("TIM1", 0),
            ("TIM8", 1),
            ("USART1", 4),
            ("USART6", 5),
            ("ADC1", 8),
            ("ADC2", 9),
            ("ADC3", 10),
            ("SDIO", 11),
            ("SPI1", 12),
            ("SPI4", 13),
            ("SYSCFG", 14),
            ("TIM9", 16),
            ("TIM10", 17),
            ("TIM11", 18),
            ("SAI1", 22),
            ("SAI2", 23),
        ],
    ),
];
const F1_ENABLE_BITS: &[(u32, Bits)] = &[
    (
        0x14,
        &[
            ("DMA1", 0),
            ("DMA2", 1),
            ("SRAM", 2),
            ("FLITF", 4),
            ("CRC", 6),
        ],
    ),
    (
        0x18,
        &[
            ("AFIO", 0),
            ("GPIOA", 2),
            ("GPIOB", 3),
            ("GPIOC", 4),
            ("GPIOD", 5),
            ("GPIOE", 6),
            ("ADC1", 9),
            ("ADC2", 10),
            ("TIM1", 11),
            ("SPI1", 12),
            ("USART1", 14),
        ],
    ),
    (
        0x1c,
        &[
            ("TIM2", 0),
            ("TIM3", 1),
            ("TIM4", 2),
            ("WWDG", 11),
            ("SPI2", 14),
            ("USART2", 17),
            ("USART3", 18),
            ("I2C1", 21),
            ("I2C2", 22),
            ("USB", 23),
            ("CAN1", 25),
            ("BKP", 27),
            ("PWR", 28),
        ],
    ),
];
/// The peripherals whose clock is always on.
const ALWAYS: &[&str] = &[
    "RCC", "FLASH", "EXTI", "DBGMCU", "IWDG", "RTC", "SYSTEM", "SCHED",
];
const AHB_DIV: [f64; 16] = [
    1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 2.0, 4.0, 8.0, 16.0, 64.0, 128.0, 256.0, 512.0,
];
const APB_DIV: [f64; 8] = [1.0, 1.0, 1.0, 1.0, 2.0, 4.0, 8.0, 16.0];

/// `PERIPHERAL_BUS` of rcc.js: the bus each peripheral of the F446 is on, in the order of the enable tables.
pub fn peripheral_bus() -> Vec<(&'static str, &'static str)> {
    ENABLE_BITS
        .iter()
        .flat_map(|(off, bits)| {
            let bus = match off {
                0x30 => "AHB1",
                0x34 => "AHB2",
                0x38 => "AHB3",
                0x40 => "APB1",
                _ => "APB2",
            };
            bits.iter().map(move |(n, _)| (*n, bus))
        })
        .collect()
}
fn located(table: &[(u32, Bits)], who: &str) -> Option<(u32, u32)> {
    table.iter().find_map(|(off, bits)| {
        bits.iter()
            .find(|(n, _)| *n == who)
            .map(|(_, bit)| (*off, *bit))
    })
}

/// A ready flag that follows its ON bit: `timers[`${off}:${readyBit}`]` of rcc.js.
struct Following {
    off: u32,
    ready_bit: u32,
    target: u32,
    handle: f64,
}
/// What the two RCC models share: the registers, the MCO frequency and the ready flags under way.
struct Core {
    regs: Regs,
    mco_hz: Cell<f64>,
    timers: RefCell<Vec<Following>>,
}
impl Core {
    fn new() -> Core {
        Core {
            regs: Regs::new(0x400),
            mco_hz: Cell::new(0.0),
            timers: RefCell::new(Vec::new()),
        }
    }
    fn taken(&self, off: u32, ready_bit: u32) -> Option<Following> {
        let mut list = self.timers.borrow_mut();
        let at = list
            .iter()
            .position(|t| t.off == off && t.ready_bit == ready_bit)?;
        Some(list.remove(at))
    }
    fn cancel_all(&self) {
        let list = std::mem::take(&mut *self.timers.borrow_mut());
        for t in list {
            soc::cancel(t.handle);
        }
    }
    /// `follow(off, onBit, readyBit, us)`: the ready flag follows the ON bit after `us` microseconds.
    fn follow(&self, off: u32, on_bit: u32, ready_bit: u32, us: f64) {
        let on = bit(self.regs.get(off), on_bit);
        let ready = bit(self.regs.get(off), ready_bit);
        if on == ready {
            if let Some(t) = self.taken(off, ready_bit) {
                soc::cancel(t.handle);
            }
            return;
        }
        let same = self
            .timers
            .borrow()
            .iter()
            .any(|t| t.off == off && t.ready_bit == ready_bit && t.target == on);
        if same {
            return;
        }
        if let Some(t) = self.taken(off, ready_bit) {
            soc::cancel(t.handle);
        }
        let handle = soc::after(
            us,
            off | (on_bit << 8) | (ready_bit << 16) | (on << 24),
            true,
        );
        self.timers.borrow_mut().push(Following {
            off,
            ready_bit,
            target: on,
            handle,
        });
    }
    /// The event of `follow`: (off, onBit, readyBit, on) when the flag is to change now.
    fn due(&self, n: u32) -> Option<(u32, u32, u32, u32)> {
        let (off, on_bit, ready_bit, on) = (n & 0xff, (n >> 8) & 0xff, (n >> 16) & 0xff, n >> 24);
        self.taken(off, ready_bit);
        (bit(self.regs.get(off), on_bit) == on).then_some((off, on_bit, ready_bit, on))
    }
    fn settle(&self, off: u32, ready_bit: u32, on: u32) {
        if on != 0 {
            self.regs.set_bits(off, 1 << ready_bit);
        } else {
            self.regs.clear_bits(off, 1 << ready_bit);
        }
    }
    fn mco(&self, hz: f64) {
        if hz != self.mco_hz.get() {
            self.mco_hz.set(hz);
            soc::mco_changed();
        }
    }
}

/// The methods of the two models the JavaScript classes call.
const CLOCK_ENABLED: u32 = 0;
const MCO_HZ: u32 = 1;
const SYSCLK: u32 = 2;

pub struct Rcc {
    core: Core,
}
impl Default for Rcc {
    fn default() -> Self {
        Self::new()
    }
}
impl Rcc {
    pub fn new() -> Rcc {
        Rcc { core: Core::new() }
    }
    fn get(&self, off: u32) -> u32 {
        self.core.regs.get(off)
    }
    pub fn clock_enabled(&self, who: &str) -> bool {
        if ALWAYS.contains(&who) {
            return true;
        }
        // Peripherals that share an enable bit with another register block.
        let who = if who == "ADC" || who == "ADC_COMMON" {
            "ADC1"
        } else {
            who
        };
        match located(ENABLE_BITS, who) {
            Some((off, n)) => bit(self.get(off), n) != 0,
            None => true,
        }
    }
    fn source_available(&self, off: u32, on_bit: u32) -> bool {
        if off == 0 && on_bit == 16 {
            return soc::option_hse(); // HSE present (ST-LINK MCO 8 MHz)
        }
        if off == 0 && (on_bit == 24 || on_bit == 26 || on_bit == 28) {
            // The PLL source must be ready.
            let src = if bit(self.get(0x04), 22) != 0 {
                0x0002_0000
            } else {
                0x0000_0002
            };
            return self.get(0x00) & src != 0;
        }
        true
    }
    fn ready_interrupt(&self, off: u32, ready_bit: u32, on: u32) {
        if on == 0 {
            return;
        }
        let flag = match (off, ready_bit) {
            (0, 1) => 2,
            (0, 17) => 3,
            (0, 25) => 4,
            (0, 27) => 5,
            (0, 29) => 6,
            (0x70, 1) => 1,
            (0x74, 1) => 0,
            _ => return,
        };
        self.core.regs.set_bits(0x0c, 1 << flag);
        if bit(self.get(0x0c), flag + 8) != 0 {
            soc::irq("RCC", "rcc", true);
        }
    }
    fn sysclk_source(&self) -> u32 {
        field(self.get(0x08), 2, 2)
    }
    fn pll_input(&self) -> f64 {
        if bit(self.get(0x04), 22) != 0 {
            HSE_HZ
        } else {
            HSI_HZ
        }
    }
    fn pll_vco(&self, cfg: u32) -> f64 {
        let m = match field(cfg, 0, 6) {
            0 => 1,
            m => m,
        };
        self.pll_input() / f64::from(m) * f64::from(field(cfg, 6, 9))
    }
    fn pll_p(&self) -> f64 {
        let cfg = self.get(0x04);
        self.pll_vco(cfg) / f64::from((field(cfg, 16, 2) + 1) * 2)
    }
    fn pll_q(&self) -> f64 {
        let cfg = self.get(0x04);
        self.pll_vco(cfg)
            / f64::from(match field(cfg, 24, 4) {
                0 => 1,
                q => q,
            })
    }
    fn pll_r(&self) -> f64 {
        let cfg = self.get(0x04);
        self.pll_vco(cfg)
            / f64::from(match field(cfg, 28, 3) {
                0 => 2,
                r => r,
            })
    }
    pub fn sysclk(&self) -> f64 {
        [HSI_HZ, HSE_HZ, self.pll_p(), self.pll_r()][self.sysclk_source() as usize]
    }
    fn update_clocks(&self) {
        let cfgr = self.get(0x08);
        let sysclk = self.sysclk();
        let hclk = sysclk / AHB_DIV[field(cfgr, 4, 4) as usize];
        let apb1 = APB_DIV[field(cfgr, 10, 3) as usize];
        let apb2 = APB_DIV[field(cfgr, 13, 3) as usize];
        let (pclk1, pclk2) = (hclk / apb1, hclk / apb2);
        let timpre = bit(self.get(0x8c), 24) != 0;
        let tim = |div: f64, pclk: f64| {
            if timpre {
                if div <= 4.0 {
                    hclk
                } else {
                    pclk * 4.0
                }
            } else if div == 1.0 {
                pclk
            } else {
                pclk * 2.0
            }
        };
        let clock = [
            sysclk,
            hclk,
            pclk1,
            pclk2,
            tim(apb1, pclk1),
            tim(apb2, pclk2),
            self.pll_q(),
        ];
        // MCO1 (PA8): HSI / LSE / HSE / PLL with prescaler 1..5.
        let (mco_src, pre) = (field(cfgr, 21, 2), field(cfgr, 24, 3));
        let div = if pre < 4 { 1.0 } else { f64::from(pre - 2) };
        let src = [
            if bit(self.get(0), 1) != 0 {
                HSI_HZ
            } else {
                0.0
            },
            if bit(self.get(0x70), 1) != 0 {
                LSE_HZ
            } else {
                0.0
            },
            if bit(self.get(0), 17) != 0 {
                HSE_HZ
            } else {
                0.0
            },
            if bit(self.get(0), 25) != 0 {
                self.pll_p()
            } else {
                0.0
            },
        ][mco_src as usize];
        self.core.mco(src / div);
        soc::set_clock(&clock);
    }
}
impl Model for Rcc {
    fn regs(&self) -> &Regs {
        &self.core.regs
    }
    fn reset(&self) {
        let r = &self.core.regs;
        r.clear();
        r.set(0x00, 0x0000_0083 | (0x10 << 8));
        r.set(0x04, 0x2400_3010);
        r.set(0x30, 0x0010_0000);
        r.set(0x50, 0x7e67_91ff);
        r.set(0x54, 0x0000_00f1);
        r.set(0x58, 0x0000_0003);
        r.set(0x60, 0x3fff_cdff);
        r.set(0x64, 0x00cf_7f33);
        r.set(0x74, soc::pending_csr().unwrap_or(0x0e00_0000));
        r.set(0x84, 0x2400_3010);
        r.set(0x88, 0x0400_3010);
        self.core.mco_hz.set(0.0);
        self.core.cancel_all();
        self.update_clocks();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.core.regs;
        let old = r.get(off);
        let v = r.merge(off, value, mask);
        match off {
            0x00 => {
                let ro = 0x2a02_ff02; // ready flags + HSICAL are read only
                let mut next = (v & !ro) | (old & ro);
                let sw = self.sysclk_source();
                if bit(next, 0) == 0 && sw == 0 {
                    next |= 1; // HSI kept while it clocks the core
                }
                if bit(next, 16) == 0 && sw == 1 {
                    next |= 1 << 16;
                }
                if bit(next, 24) == 0 && (sw == 2 || sw == 3) {
                    next |= 1 << 24;
                }
                r.set(0, next);
                self.core.follow(0, 0, 1, 2.0);
                self.core.follow(0, 16, 17, 100.0);
                self.core.follow(0, 24, 25, 100.0);
                self.core.follow(0, 26, 27, 100.0);
                self.core.follow(0, 28, 29, 100.0);
            }
            // PLLCFGR and the two others are locked while their PLL is on.
            0x04 => {
                if bit(r.get(0), 24) != 0 {
                    return;
                }
                r.set(off, v);
            }
            0x84 => {
                if bit(r.get(0), 26) != 0 {
                    return;
                }
                r.set(off, v);
            }
            0x88 => {
                if bit(r.get(0), 28) != 0 {
                    return;
                }
                r.set(off, v);
            }
            0x08 => {
                let mut next = (v & !0x0c) | (old & 0x0c);
                let sw = next & 3;
                let ready = [
                    bit(r.get(0), 1),
                    bit(r.get(0), 17),
                    bit(r.get(0), 25),
                    bit(r.get(0), 25),
                ][sw as usize];
                if ready != 0 {
                    next = (next & !0x0c) | (sw << 2);
                }
                r.set(off, next);
                self.update_clocks();
            }
            0x0c => {
                let flags = r.get(off) & 0xff;
                let clear = (v >> 16) & 0xbf;
                r.set(off, (flags & !clear) | (v & 0x3f00));
                let pending = (r.get(off) & 0x3f) & ((r.get(off) >> 8) & 0x3f);
                soc::irq("RCC", "rcc", pending != 0 || r.get(off) & 0x80 != 0);
            }
            0x10 | 0x14 | 0x18 | 0x20 | 0x24 => {
                r.set(off, v);
                // The reset register of an enable register is 0x20 below it.
                let bits = ENABLE_BITS
                    .iter()
                    .find(|(en, _)| en - 0x20 == off)
                    .map_or(&[][..], |(_, bits)| *bits);
                for (who, n) in bits {
                    if bit(v, *n) != 0 && bit(old, *n) == 0 {
                        soc::reset_peripheral(who);
                    }
                }
            }
            0x70 => {
                // BDCR: LSE ready follows LSEON, RTC enable/selection.
                let mut next = (v & !0x2) | (old & 0x2);
                if bit(next, 16) != 0 {
                    next = 0x0001_0000;
                    soc::reset_peripheral("RTC");
                }
                r.set(off, next);
                self.core.follow(0x70, 0, 1, 10000.0);
            }
            0x74 => {
                let mut next = (v & !0x2) | (old & 0x2);
                if bit(v, 24) != 0 {
                    next &= 0x00ff_ffff; // RMVF clears the reset flags
                }
                r.set(off, next & !(1 << 24));
                self.core.follow(0x74, 0, 1, 40.0);
            }
            _ => r.set(off, v),
        }
        if off == 0x08 || off == 0x8c || off == 0x04 {
            self.update_clocks();
        }
    }
    fn event(&self, n: u32) {
        let Some((off, on_bit, ready_bit, on)) = self.core.due(n) else {
            return;
        };
        if on != 0 && !self.source_available(off, on_bit) {
            return;
        }
        self.core.settle(off, ready_bit, on);
        self.ready_interrupt(off, ready_bit, on);
        self.update_clocks();
    }
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            CLOCK_ENABLED => f64::from(u8::from(self.clock_enabled(named(a)))),
            MCO_HZ => self.core.mco_hz.get(),
            SYSCLK => self.sysclk(),
            _ => 0.0,
        }
    }
}

/// RCC of the STM32F103: HSI 8 MHz, HSE 8 MHz (ST-LINK MCO on NUCLEO-64), PLL = HSI/2 or HSE(/2) x 2..16, the APB
/// timers run at x2 when their bus is divided, and the ADC clock is PCLK2 / ADCPRE.
pub struct RccF1 {
    core: Core,
}
impl Default for RccF1 {
    fn default() -> Self {
        Self::new()
    }
}
impl RccF1 {
    pub fn new() -> RccF1 {
        RccF1 { core: Core::new() }
    }
    fn get(&self, off: u32) -> u32 {
        self.core.regs.get(off)
    }
    pub fn clock_enabled(&self, who: &str) -> bool {
        if ALWAYS.contains(&who) {
            return true;
        }
        match located(F1_ENABLE_BITS, who) {
            Some((off, n)) => bit(self.get(off), n) != 0,
            None => true,
        }
    }
    fn source_available(&self, off: u32, on_bit: u32) -> bool {
        if off == 0 && on_bit == 16 {
            return soc::option_hse();
        }
        if off == 0 && on_bit == 24 {
            let src = if bit(self.get(0x04), 16) != 0 {
                1 << 17
            } else {
                1 << 1
            };
            return self.get(0) & src != 0;
        }
        true
    }
    fn ready_interrupt(&self, off: u32, ready_bit: u32, on: u32) {
        if on == 0 {
            return;
        }
        let flag = match (off, ready_bit) {
            (0, 1) => 2,
            (0, 17) => 3,
            (0, 25) => 4,
            (0x20, 1) => 1,
            (0x24, 1) => 0,
            _ => return,
        };
        self.core.regs.set_bits(0x08, 1 << flag);
        if bit(self.get(0x08), flag + 8) != 0 {
            soc::irq("RCC", "rcc", true);
        }
    }
    fn sysclk_source(&self) -> u32 {
        field(self.get(0x04), 2, 2)
    }
    fn pll(&self) -> f64 {
        let cfgr = self.get(0x04);
        let mul = (field(cfgr, 18, 4) + 2).min(16);
        let input = if bit(cfgr, 16) != 0 {
            F1_HSE_HZ / if bit(cfgr, 17) != 0 { 2.0 } else { 1.0 }
        } else {
            F1_HSI_HZ / 2.0
        };
        input * f64::from(mul)
    }
    pub fn sysclk(&self) -> f64 {
        [F1_HSI_HZ, F1_HSE_HZ, self.pll(), F1_HSI_HZ][self.sysclk_source() as usize]
    }
    fn update_clocks(&self) {
        let cfgr = self.get(0x04);
        let sysclk = self.sysclk();
        let hclk = sysclk / AHB_DIV[field(cfgr, 4, 4) as usize];
        let apb1 = APB_DIV[field(cfgr, 8, 3) as usize];
        let apb2 = APB_DIV[field(cfgr, 11, 3) as usize];
        let (pclk1, pclk2) = (hclk / apb1, hclk / apb2);
        let clock = [
            sysclk,
            hclk,
            pclk1,
            pclk2,
            if apb1 == 1.0 { pclk1 } else { pclk1 * 2.0 },
            if apb2 == 1.0 { pclk2 } else { pclk2 * 2.0 },
            0.0,
            pclk2 / f64::from((field(cfgr, 14, 2) + 1) * 2),
        ];
        // MCO (PA8): 100 SYSCLK, 101 HSI, 110 HSE, 111 PLL/2.
        let mco = field(cfgr, 24, 3);
        let (on, hse, pll) = (
            bit(self.get(0), 1) != 0,
            bit(self.get(0), 17) != 0,
            bit(self.get(0), 25) != 0,
        );
        let hz = if mco == 4 {
            sysclk
        } else if mco == 5 && on {
            F1_HSI_HZ
        } else if mco == 6 && hse {
            F1_HSE_HZ
        } else if mco == 7 && pll {
            self.pll() / 2.0
        } else {
            0.0
        };
        self.core.mco(hz);
        soc::set_clock(&clock);
    }
}
impl Model for RccF1 {
    fn regs(&self) -> &Regs {
        &self.core.regs
    }
    fn reset(&self) {
        let r = &self.core.regs;
        r.clear();
        r.set(0x00, 0x0000_0083 | (0x80 << 8)); // HSION, HSIRDY, HSITRIM=16, factory HSICAL
        r.set(0x14, 0x0000_0014); // SRAM and FLITF clocks on during sleep
        r.set(0x24, soc::pending_csr().unwrap_or(0x0c00_0000));
        self.core.mco_hz.set(0.0);
        self.core.cancel_all();
        self.update_clocks();
    }
    fn write_reg(&self, off: u32, value: u32, mask: u32, _size: u32) {
        let r = &self.core.regs;
        let old = r.get(off);
        let v = r.merge(off, value, mask);
        match off {
            0x00 => {
                let ro = 0x0202_ff02; // ready flags + HSICAL
                let mut next = (v & !ro) | (old & ro);
                let sw = self.sysclk_source();
                if bit(next, 0) == 0 && sw == 0 {
                    next |= 1; // the running source stays on
                }
                if bit(next, 16) == 0 && sw == 1 {
                    next |= 1 << 16;
                }
                if bit(next, 24) == 0 && sw == 2 {
                    next |= 1 << 24;
                }
                r.set(0, next);
                self.core.follow(0, 0, 1, 2.0);
                self.core.follow(0, 16, 17, 100.0);
                self.core.follow(0, 24, 25, 100.0);
            }
            0x04 => {
                // SWS is read only; PLLSRC/PLLXTPRE/PLLMUL only change while the PLL is off.
                let mut next = (v & !0x0c) | (old & 0x0c);
                if bit(r.get(0), 24) != 0 {
                    next = (next & !0x003f_0000) | (old & 0x003f_0000);
                }
                let sw = next & 3;
                let ready =
                    [bit(r.get(0), 1), bit(r.get(0), 17), bit(r.get(0), 25), 0][sw as usize];
                if ready != 0 {
                    next = (next & !0x0c) | (sw << 2);
                }
                r.set(off, next);
            }
            0x08 => {
                let flags = r.get(off) & 0x9f;
                let clear = (v >> 16) & 0x9f;
                r.set(off, (flags & !clear) | (v & 0x1f00));
                let pending = (r.get(off) & 0x1f) & ((r.get(off) >> 8) & 0x1f);
                soc::irq("RCC", "rcc", pending != 0);
            }
            0x0c | 0x10 => {
                r.set(off, v);
                // APB2RSTR resets what APB2ENR (0x18) enables, APB1RSTR what APB1ENR (0x1c) does.
                let enable = if off == 0x0c { 0x18 } else { 0x1c };
                let bits = F1_ENABLE_BITS
                    .iter()
                    .find(|(en, _)| *en == enable)
                    .map_or(&[][..], |(_, bits)| *bits);
                for (who, n) in bits {
                    if bit(v, *n) != 0 && bit(old, *n) == 0 {
                        soc::reset_peripheral(who);
                    }
                }
            }
            0x20 => {
                let mut next = (v & !0x2) | (old & 0x2);
                if bit(next, 16) != 0 {
                    next = 0x0001_0000;
                    soc::reset_peripheral("RTC");
                }
                r.set(off, next);
                self.core.follow(0x20, 0, 1, 10000.0);
            }
            0x24 => {
                let mut next = (v & !0x2) | (old & 0x2);
                if bit(v, 24) != 0 {
                    next &= 0x00ff_ffff; // RMVF clears the reset flags
                }
                r.set(off, next & !(1 << 24));
                self.core.follow(0x24, 0, 1, 40.0);
            }
            _ => r.set(off, v),
        }
        if off == 0x00 || off == 0x04 {
            self.update_clocks();
        }
    }
    fn event(&self, n: u32) {
        let Some((off, on_bit, ready_bit, on)) = self.core.due(n) else {
            return;
        };
        if on != 0 && !self.source_available(off, on_bit) {
            return;
        }
        self.core.settle(off, ready_bit, on);
        self.ready_interrupt(off, ready_bit, on);
        self.update_clocks();
    }
    fn call(&self, method: u32, a: f64, _b: f64, _c: f64) -> f64 {
        match method {
            CLOCK_ENABLED => f64::from(u8::from(self.clock_enabled(named(a)))),
            MCO_HZ => self.core.mco_hz.get(),
            SYSCLK => self.sysclk(),
            _ => 0.0,
        }
    }
}

/// Every name of the enable tables is one the two sides can tell each other.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::emu::periph::{name, NAMES};

    #[test]
    fn the_enable_tables_use_known_names() {
        for (_, bits) in ENABLE_BITS.iter().chain(F1_ENABLE_BITS) {
            for (who, _) in *bits {
                assert!(NAMES.contains(who), "{who}");
            }
        }
        assert_eq!(named(f64::from(name("RTC"))), "RTC");
    }
    #[test]
    fn the_f446_switches_to_the_pll_only_when_it_is_ready() {
        let rcc = Rcc::new();
        rcc.reset();
        assert_eq!(rcc.sysclk(), 16e6);
        // HSE on: ready after the event; PLL = HSE / 4 * 180 / 2 = 180 MHz.
        rcc.write_reg(0x00, 1 << 16, 1 << 16, 4);
        assert_eq!(bit(rcc.get(0), 17), 0);
        rcc.event(16 << 8 | 17 << 16 | 1 << 24);
        assert_eq!(bit(rcc.get(0), 17), 1);
        rcc.write_reg(0x04, 0x2000_0000 | (1 << 22) | (180 << 6) | 4, u32::MAX, 4);
        rcc.write_reg(0x08, 2, 3, 4);
        assert_eq!(rcc.sysclk_source(), 0, "the PLL is not ready yet");
        rcc.write_reg(0x00, 1 << 24, 1 << 24, 4);
        rcc.event(24 << 8 | 25 << 16 | 1 << 24);
        rcc.write_reg(0x08, 2, 3, 4);
        assert_eq!(rcc.sysclk_source(), 2);
        assert_eq!(rcc.sysclk(), 180e6);
        assert!(rcc.clock_enabled("EXTI") && !rcc.clock_enabled("GPIOA"));
        rcc.write_reg(0x30, 1, 1, 4);
        assert!(rcc.clock_enabled("GPIOA"));
    }
    #[test]
    fn the_f103_pll_multiplies_the_halved_hsi() {
        let rcc = RccF1::new();
        rcc.reset();
        assert_eq!(rcc.sysclk(), 8e6);
        rcc.write_reg(0x04, 0xe << 18, 0xf << 18, 4); // x16
        rcc.write_reg(0x00, 1 << 24, 1 << 24, 4);
        rcc.event(24 << 8 | 25 << 16 | 1 << 24);
        rcc.write_reg(0x04, 2, 3, 4);
        assert_eq!(rcc.sysclk(), 64e6);
    }
}
