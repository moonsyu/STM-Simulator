//! Renesas RA MCU profiles and the FPB-RA6E1 board's pin facts, shared by the project model, the code generator, the
//! build and the emulator. Sources: RA6E1 Group User's Manual: Hardware R01UH0930EJ0140 Rev.1.40 (Table 1.16 Pin
//! list, LQFP100) and FPB-RA6E1 v1 User's Manual R20UT4960EG0100 Rev.1.00 (Tables 5-9).
//!
//! Moved here from `src/ra-config.js` (feature 62). The comments on each table and check are in that file's history;
//! the ones that explain a decision are kept next to the code below.

use crate::js_re;
use crate::jsre::trim;
use crate::jsval::{
    fixed3, js_number, js_round, marker, num, number, out, show, there, to_num, truthy,
    without_undefined,
};
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

mod names;
mod queries;
mod rates;
mod tables;
mod validate;
mod values;
pub use names::*;
pub use queries::*;
pub use rates::*;
pub use tables::*;
pub use validate::*;
pub(crate) use values::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_numbers() {
        assert_eq!(pin_name(Some(&json!(" p408 "))), "P408");
        assert_eq!(pin_name(Some(&json!("BSP_IO_PORT_04_PIN_08"))), "P408");
        assert_eq!(port_bit(Some(&json!("P1008"))).unwrap(), (10, 8));
        assert!(port_bit(Some(&json!("PA5")))
            .unwrap_err()
            .ends_with(": PA5"));
        assert_eq!(irq_name("P205"), "IRQ1-DS");
        assert_eq!(irq_name("P104"), "IRQ1");
        assert_eq!(irq_name("P003"), "");
        assert_eq!(crate::jsval::js_to_number(" 0x10 "), 16.0);
        assert!(crate::jsval::js_to_number("1e").is_nan());
        assert_eq!(fixed3(3.9375), "3.938");
        assert_eq!(fixed3(0.0625), "0.063");
        assert_eq!(fixed3(133.333_333_333_333_34), "133.333");
        assert_eq!(
            name_problem(Some(&json!("int"))),
            "int은(는) C나 생성 코드가 쓰는 이름입니다"
        );
        assert_eq!(name_problem(Some(&json!("g_button_on_press"))), "");
        assert!(name_problem(Some(&json!("g_uart0_ctrl"))).ends_with("인스턴스 이름입니다"));
        assert_eq!(psel("SCI9_TXD").unwrap(), 5);
        assert_eq!(psel("GPT1_GTIOCA").unwrap(), 3);
    }

    #[test]
    fn rates() {
        assert_eq!(
            spi_bitrate(100e6, 1e6, "1000000").unwrap(),
            json!({"spbr": 49, "brdv": 0, "actual": 1_000_000})
        );
        assert_eq!(
            gpt_counts(100e6, "1", true, 1.0, "kHz", 50.0).unwrap(),
            json!({"div": 0, "counts": 100_000, "duty": 50_000, "hz": 1000})
        );
        assert_eq!(can_timing(50e6, 500.0)["brp"], 5);
        assert_eq!(iic_clock(50e6, Some(&json!("STANDARD"))).unwrap()["cks"], 3);
    }

    #[test]
    fn a_new_project_is_valid() {
        let mcu = default_mcu(None).unwrap();
        let checked = validate_ra_mcu(&mcu).unwrap();
        assert_eq!(
            checked["pins"]["P205"],
            json!({"function": "IRQ", "label": "SW1", "pull": "PULLUP", "edge": "FALLING", "priority": 12, "callback": "external_irq1_callback"})
        );
        let mut two = mcu.clone();
        two["pins"]["P104"] = json!({"function": "IRQ"});
        assert_eq!(
            validate_ra_mcu(&two).unwrap_err(),
            "P104: IRQ1는 이미 P205(IRQ1-DS)에서 씁니다. IRQ1와 같은 채널이라 함께 쓸 수 없습니다."
        );
        assert_eq!(ofs0(&json!({})), 0xffff_ffff);
    }
}
