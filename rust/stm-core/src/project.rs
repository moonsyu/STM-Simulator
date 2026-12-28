//! A project (circuit file): the empty projects a board starts with, and the check every project goes through when it
//! is opened, pasted or changed — it answers a clean copy (version 2, sources with \n line ends) or the reason the
//! project cannot be used.
//!
//! Moved here from `src/project.js` (feature 62). The project comes exactly as the JavaScript side has it
//! (`rustExact`: a setting that is `undefined` or not a number is told apart from one that is missing or null), so
//! each check refuses what it refused before, with the same message.

use crate::csedit::{name_clash, normalize_text, MAX_SOURCE_BYTES, MAX_SOURCE_FILES, SOURCE_PATH};
use crate::devboards::MAX_DEVBOARDS;
use crate::js_re;
use crate::jsre::trim;
use crate::jsval::{js_number, num, out, show, there, to_num, truthy, NF};
use crate::mcu::DEFAULT_FAMILY;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

mod checks;
mod earlier;
mod reading;
mod starting;
mod tables;
mod validate;
pub use checks::*;
pub use earlier::*;
pub(crate) use reading::*;
pub use starting::*;
pub(crate) use tables::*;
pub use validate::*;

type R<T> = Result<T, String>;
const FORMAT: &str = "stm32-circuit-lab";
/// What the JavaScript threw on its own when it read a property of something that is not there.
pub(crate) const BROKEN: &str = "Cannot read properties of undefined";
const ZS042: &str = "ref_ds3231_zs042_10";
const QUARTERS: [f64; 4] = [0.0, 90.0, 180.0, 270.0];
const LED_COLORS: [&str; 4] = ["red", "green", "blue", "yellow"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_projects_pass_their_own_check() {
        for project in [
            blank_project(None).unwrap(),
            project_for_board(Some(&json!("nucleo-f103rb"))).unwrap(),
            project_for_board(Some(&json!("fpb-ra6e1"))).unwrap(),
            start_project().unwrap(),
            project_for_board(None).unwrap(),
            example_project().unwrap(),
        ] {
            let clean = validate_project(&project).unwrap();
            assert_eq!(clean["code"], project["code"]);
            assert_eq!(clean["mcu"]["family"], project["mcu"]["family"]);
        }
        let blank = blank_project(None).unwrap();
        assert!(blank["code"]
            .as_str()
            .unwrap()
            .contains("printf(\"HAL ready\\n\");"));
        assert!(!blank["code"]
            .as_str()
            .unwrap()
            .contains("uint8_t message[]"));
        assert_eq!(blank["mcu"]["peripherals"]["USART2"]["baud"], 115200);
        assert!(!has_board_changes(&blank).unwrap());
        assert!(!has_board_changes(&start_project().unwrap()).unwrap());
    }

    #[test]
    fn parts_and_wires_are_checked() {
        let mut project = project_for_board(None).unwrap();
        project["surfaces"]["breadboard"]["hidden"] = json!(false);
        project["components"] = json!([
            {"id": "r1", "type": "resistor", "name": "R1", "x": 700, "y": 200, "rotation": 0, "value": 330, "attachA": "bb:a1", "attachB": "bb:a5"},
            {"id": "led", "type": "led", "name": "LED", "x": 720, "y": 260, "rotation": 90, "color": "red"},
        ]);
        let hole = crate::pins::half_holes()[0]["id"]
            .as_str()
            .unwrap()
            .to_string();
        project["components"][0]["attachA"] = json!(hole);
        project["components"][0]
            .as_object_mut()
            .unwrap()
            .shift_remove("attachB");
        project["wires"] =
            json!([{"id": "w1", "from": "part:led:a", "to": "board:CN7:1", "color": "#23a68a"}]);
        let clean = validate_project(&project).unwrap();
        assert_eq!(clean["components"][0]["span"], 70);
        assert_eq!(clean["wires"][0]["to"], "board:CN7:1");
        assert!(has_board_changes(&project).unwrap());
        project["wires"][0]["to"] = json!("part:led:z");
        assert_eq!(
            validate_project(&project).unwrap_err(),
            "배선 정보가 올바르지 않습니다."
        );
        project["wires"] = json!([]);
        project["components"][1]["color"] = json!("pink");
        assert_eq!(
            validate_project(&project).unwrap_err(),
            "LED 색상이 올바르지 않습니다."
        );
    }

    #[test]
    fn unsupported_boards_leave_with_their_wires() {
        let mut project = project_for_board(None).unwrap();
        project["components"] = json!([
            {"id": "e1", "type": "devboard", "model": "esp32-devkit", "name": "ESP32-1", "x": 0, "y": 0, "rotation": 0},
            {"id": "led", "type": "led", "name": "LED", "x": 720, "y": 260, "rotation": 90, "color": "red", "attachA": "devboard:e1:GPIO2"},
        ]);
        project["wires"] = json!([{"id": "w1", "from": "devboard:e1:GND", "to": "part:led:b", "color": "#000000"}]);
        let (data, removed) = strip_unsupported_boards(&project).unwrap();
        assert_eq!(data["components"].as_array().unwrap().len(), 1);
        assert!(data["components"][0].get("attachA").is_none());
        assert_eq!(
            removed,
            json!({"boards": [{"id": "e1", "name": "ESP32-1", "model": "esp32-devkit"}], "wires": 1, "attachments": 1, "target": false})
        );
        assert!(removed_boards_message(&removed)
            .unwrap()
            .contains("보드 1개(ESP32-1)와 그 보드에 연결된 배선 1개를"));
        assert!(validate_project(&project).is_ok());
        assert!(strip_unsupported_boards(&blank_project(None).unwrap()).is_none());
    }

    #[test]
    fn the_small_checks() {
        assert!(
            valid_card_image(Some(&json!(""))) && valid_card_image(Some(&json!("SD1:64:AAA=")))
        );
        assert!(!valid_card_image(Some(&json!("SD1:32:AAA="))) && !valid_card_image(None));
        assert!(valid_camera_image(Some(&json!(
            "data:image/png;base64,AAAA"
        ))));
        assert!(!valid_camera_image(Some(&json!("data:image/png;base64,"))));
        assert_eq!(
            validate_data_flash(&json!([{"at": 0, "hex": "00112233"}, {"at": 4, "hex": "44556677"}, {"at": 16, "hex": "ffffffff"}])).unwrap().unwrap(),
            vec![json!({"at": 0, "hex": "0011223344556677"}), json!({"at": 16, "hex": "ffffffff"})]
        );
        assert!(validate_data_flash(&json!([{"at": 2, "hex": "00112233"}])).is_err());
        assert_eq!(validate_noise(&Value::Null).unwrap()["jitterNs"], 0);
        assert!(validate_noise(&json!({"glitchRate": 2})).is_err());
    }
}
