//! The peripheral models of the Renesas RA6E1 (`src/emu/ra6e1` before they moved, feature 62 stage 5 ③). Their
//! registers are bytes and half-words at odd places: a model is given the offset and size of each access as they
//! are (`read_reg(off, size, _)`, `write_reg(off, value, _, size)`).

pub mod adc;
pub mod agt;
pub mod can;
pub mod chip;
pub mod dmac;
pub mod dtc;
pub mod elc;
pub mod faci;
pub mod gpt;
pub mod iic;
pub mod lpm;
pub mod rtc;
pub mod sci;
pub mod spi;
pub mod usbfs;
pub mod wdt;
