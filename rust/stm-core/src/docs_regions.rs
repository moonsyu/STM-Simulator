//! The code a device's Docs example puts into main.c, one marked region per piece:
//!
//! ```text
//! /* STM-DOCS BEGIN <type>:<key> <ROLE> · Docs 예제 */ … /* STM-DOCS END <type>:<key> <ROLE> */
//! ```
//!
//! Ported from `src/device-code-insertion.js` (installDeviceRegions, removeDeviceRegions and their helpers) with
//! feature 51: in a project that generates a pair of `.c/.h` files per peripheral, the initialisation of a device is
//! in `gpio.c`, `i2c.c` … (the generator writes it there from the Pinout settings Docs changed), and main.c gets the
//! `#include "i2c.h"` and the `MX_I2C1_Init();` call instead of a second definition.
//!
//! Regions are found by their markers only, so the code between them may be edited freely. Offsets are byte offsets.

use crate::csource::{c_functions, find, is_space, is_word, is_word_start, mask_c, Function};
use std::collections::{HashMap, HashSet};

mod anchors;
mod install;
mod matchers;
mod regions;
use anchors::*;
pub use install::*;
pub use matchers::*;
pub use regions::*;

/// Roles every device has for itself; the others (headers, handles, MX_<PERIPH>_Init …) are written once and owned by
/// one device.
pub const PER_DEVICE_ROLES: [&str; 4] = ["DECL", "INIT", "LOOP", "MX_GPIO_Init"];
pub const DOCS_INCLUDES: [&str; 2] = ["#include <stdio.h>", "#include <math.h>"];
const USER_2: &[u8] = b"/* USER CODE BEGIN 2 */";
const USER_3: &[u8] = b"/* USER CODE BEGIN 3 */";
const TAIL_FUNCTIONS: [&str; 3] = ["_write", "__io_putchar", "Error_Handler"];
const NO_MAIN: &str = "main.c에 main(void) 함수가 필요합니다.";
const NO_LOOP: &str = "main(void)에 while (1) { ... } 실행 루프를 추가하세요.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Region {
    pub tag: String,
    pub role: String,
    /// The whole lines of the region, markers included.
    pub start: usize,
    pub end: usize,
    pub body_start: usize,
    pub body_end: usize,
    /// The BEGIN and END markers themselves.
    pub begin: (usize, usize),
    pub close: (usize, usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken {
    pub tag: String,
    pub role: String,
    pub reason: &'static str,
}

/// What one device contributes (device-assistance.js deviceModule).
#[derive(Clone, Debug, Default)]
pub struct Module {
    pub declarations: String,
    pub init: String,
    pub step: String,
    /// Body of MX_GPIO_Init for the device's pins.
    pub gpio: String,
    /// MX_<PERIPH>_Init: (name, body).
    pub functions: Vec<(String, String)>,
    /// Handles: (type, name).
    pub handles: Vec<(String, String)>,
    pub coupled: Option<Coupled>,
}

/// The per-peripheral files of the project (feature 51).
#[derive(Clone, Debug, Default)]
pub struct Coupled {
    /// Init function → the pair that defines it ("MX_I2C1_Init" → "i2c").
    pub functions: HashMap<String, String>,
    /// Handle → the pair that defines it ("hi2c1" → "i2c").
    pub handles: HashMap<String, String>,
    /// Statements that must run before a call Docs adds (the F1 ADC clock before MX_ADC1_Init).
    pub before: HashMap<String, String>,
    /// The pair already holds the body (the generator wrote it from the Pinout). False for register-level examples:
    /// their bodies are returned as `FileRegion`s for the caller to put into the pair.
    pub in_pair: bool,
    /// Pairs the project stores (an example's hand-written init, a file the user edited): the generator does not
    /// write them, so the device's bodies for them are returned as `FileRegion`s too.
    pub stored: HashSet<String>,
}

/// Another applied device and the shared roles it needs: a shared region this device stops needing goes to it.
#[derive(Clone, Debug)]
pub struct Other {
    pub tag: String,
    pub needs: HashSet<String>,
}

/// A body for a function of a per-peripheral file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRegion {
    pub group: String,
    pub function: String,
    pub body: String,
}

#[derive(Debug)]
pub enum Outcome<T> {
    Done(T),
    /// A shared region has to be released and the other devices were not given: call again with them.
    NeedOthers,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct RemoveReport {
    pub removed: usize,
    pub retagged: usize,
    pub missing: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_pair_gets_the_body_as_a_region() {
        let coupled = Coupled {
            functions: HashMap::from([
                ("MX_GPIO_Init".to_string(), "gpio".to_string()),
                ("MX_I2C1_Init".to_string(), "i2c".to_string()),
            ]),
            handles: HashMap::from([("hi2c1".to_string(), "i2c".to_string())]),
            before: HashMap::new(),
            in_pair: true,
            stored: HashSet::from(["gpio".to_string()]),
        };
        let (_, files) = done(install_device_regions(
            COUPLED_MAIN,
            "lcd:u1",
            &i2c_module(Some(coupled)),
            Some(&[]),
        ));
        assert_eq!(files.len(), 1);
        assert_eq!(
            (files[0].group.as_str(), files[0].function.as_str()),
            ("gpio", "MX_GPIO_Init")
        );
        // A stored i2c.c whose function already initialises the bus is left as it is.
        let i2c_c = "void MX_I2C1_Init(void) {\n  hi2c1.Init.ClockSpeed = 400000;\n  HAL_I2C_Init(&hi2c1);\n}\n";
        let body = "hi2c1.Instance = I2C1;\nHAL_I2C_Init(&hi2c1);";
        assert_eq!(
            set_file_function_region(i2c_c, "lcd:u1", "MX_I2C1_Init", body).unwrap(),
            i2c_c
        );
    }

    #[test]
    fn the_pairs_say_what_they_define() {
        let files = [
            ("i2c.h".to_string(), "extern I2C_HandleTypeDef hi2c1;\nvoid MX_I2C1_Init(void);\n".to_string()),
            ("Core/Src/i2c.c".to_string(), "#include \"i2c.h\"\nI2C_HandleTypeDef hi2c1;\n\nvoid MX_I2C1_Init(void) {\n  int x;\n}\n".to_string()),
            ("gpio.c".to_string(), "void MX_GPIO_Init(void) {\n}\n".to_string()),
        ];
        let (functions, handles) = coupling_of(&files);
        assert_eq!(functions.len(), 2);
        assert_eq!(functions["MX_I2C1_Init"], "i2c");
        assert_eq!(functions["MX_GPIO_Init"], "gpio");
        assert_eq!(
            handles,
            HashMap::from([("hi2c1".to_string(), "i2c".to_string())])
        );
    }

    const MAIN: &str = "#include \"main.h\"\n\nstatic void MX_GPIO_Init(void);\n\nint main(void) {\n  HAL_Init();\n  SystemClock_Config();\n  MX_GPIO_Init();\n  /* USER CODE BEGIN 2 */\n  /* USER CODE END 2 */\n  while (1) {\n    /* USER CODE BEGIN 3 */\n    /* USER CODE END 3 */\n  }\n}\n\nstatic void MX_GPIO_Init(void) {\n  GPIO_InitTypeDef GPIO_InitStruct = {0};\n  __HAL_RCC_GPIOA_CLK_ENABLE();\n}\n";
    const COUPLED_MAIN: &str = "#include \"main.h\"\n#include \"gpio.h\"\n\nint main(void) {\n  HAL_Init();\n  SystemClock_Config();\n  MX_GPIO_Init();\n  /* USER CODE BEGIN 2 */\n  /* USER CODE END 2 */\n  while (1) {\n    /* USER CODE BEGIN 3 */\n    /* USER CODE END 3 */\n  }\n}\n";

    fn i2c_module(coupled: Option<Coupled>) -> Module {
        Module {
            declarations: "uint8_t value;".into(),
            init: "value = 1;".into(),
            step: "int local = value; HAL_Delay(local);".into(),
            gpio: "GPIO_InitTypeDef GPIO_InitStruct = {0};\nGPIO_InitStruct.Pin = GPIO_PIN_8;\nHAL_GPIO_Init(GPIOB, &GPIO_InitStruct);".into(),
            functions: vec![("MX_I2C1_Init".into(), "hi2c1.Instance = I2C1;\nHAL_I2C_Init(&hi2c1);".into())],
            handles: vec![("I2C_HandleTypeDef".into(), "hi2c1".into())],
            coupled,
        }
    }

    fn done(
        outcome: Result<Outcome<(String, Vec<FileRegion>)>, String>,
    ) -> (String, Vec<FileRegion>) {
        match outcome.unwrap() {
            Outcome::Done(x) => x,
            Outcome::NeedOthers => panic!("others needed"),
        }
    }

    #[test]
    fn markers_and_regions() {
        let text = format!(
            "a\n  {}\n  x();\n  {}\nb\n",
            docs_marker("lcd:u1", "INIT", true),
            docs_marker("lcd:u1", "INIT", false)
        );
        let (regions, broken) = docs_regions(&text);
        assert!(broken.is_empty());
        assert_eq!(regions.len(), 1);
        let r = &regions[0];
        assert_eq!((r.tag.as_str(), r.role.as_str()), ("lcd:u1", "INIT"));
        assert_eq!(&text[r.body_start..r.body_end], "  x();\n");
        assert_eq!(without_docs_regions(&text), "a\nb\n");
        let (_, broken) = docs_regions("/* STM-DOCS END lcd:u1 INIT */");
        assert_eq!(broken[0].reason, "BEGIN 표시를 찾을 수 없습니다");
    }

    #[test]
    fn one_file_main_gets_the_init_code_itself() {
        let (code, files) = done(install_device_regions(
            MAIN,
            "lcd:u1",
            &i2c_module(None),
            Some(&[]),
        ));
        assert!(files.is_empty());
        assert!(code.contains("static void MX_I2C1_Init(void) {"));
        assert!(code.contains("I2C_HandleTypeDef hi2c1;"));
        assert!(code.contains("/* STM-DOCS BEGIN lcd:u1 MX_GPIO_Init · Docs 예제 */\n  GPIO_InitStruct.Pin = GPIO_PIN_8;"));
        assert!(code.contains("  MX_GPIO_Init();\n  /* STM-DOCS BEGIN lcd:u1 MX_I2C1_Init_CALL · Docs 예제 */\n  MX_I2C1_Init();"));
        // A local declaration gets its own scope.
        assert!(code.contains("    {\n      int local = value; HAL_Delay(local);\n    }"));
        // Applying again changes nothing, and removing gives the file back.
        assert_eq!(
            done(install_device_regions(
                &code,
                "lcd:u1",
                &i2c_module(None),
                Some(&[])
            ))
            .0,
            code
        );
        match remove_device_regions(&code, "lcd:u1", Some(&[])) {
            Outcome::Done((back, report)) => {
                // The blank line in front of a definition added at the end of the file stays.
                assert_eq!(back, format!("{MAIN}\n"));
                assert!(report.missing.is_empty() && report.retagged == 0 && report.removed > 0);
            }
            Outcome::NeedOthers => panic!(),
        }
    }

    #[test]
    fn with_per_peripheral_files_main_includes_and_calls() {
        let coupled = Coupled {
            functions: HashMap::from([
                ("MX_GPIO_Init".to_string(), "gpio".to_string()),
                ("MX_I2C1_Init".to_string(), "i2c".to_string()),
            ]),
            handles: HashMap::from([("hi2c1".to_string(), "i2c".to_string())]),
            before: HashMap::new(),
            in_pair: true,
            stored: HashSet::new(),
        };
        let module = i2c_module(Some(coupled));
        let (code, files) = done(install_device_regions(
            COUPLED_MAIN,
            "lcd:u1",
            &module,
            Some(&[]),
        ));
        assert!(files.is_empty());
        assert!(!code.contains("static void MX_"), "{code}");
        assert!(!code.contains("I2C_HandleTypeDef hi2c1;"));
        assert!(!code.contains("GPIO_InitStruct"));
        assert!(code.contains("#include \"main.h\"\n/* STM-DOCS BEGIN lcd:u1 INC_i2c · Docs 예제 */\n#include \"i2c.h\"\n"), "{code}");
        assert!(!code.contains("INC_gpio"), "gpio.h is already included");
        assert!(code.contains("  MX_GPIO_Init();\n  /* STM-DOCS BEGIN lcd:u1 MX_I2C1_Init_CALL · Docs 예제 */\n  MX_I2C1_Init();"));
        assert_eq!(
            done(install_device_regions(&code, "lcd:u1", &module, Some(&[]))).0,
            code
        );
        match remove_device_regions(&code, "lcd:u1", Some(&[])) {
            Outcome::Done((back, _)) => assert_eq!(back, COUPLED_MAIN),
            Outcome::NeedOthers => panic!(),
        }
        // A register-level example: the bodies go to the files.
        let mut bare = module.clone();
        bare.coupled.as_mut().unwrap().in_pair = false;
        let (_, files) = done(install_device_regions(
            COUPLED_MAIN,
            "lcd:u1",
            &bare,
            Some(&[]),
        ));
        assert_eq!(
            files
                .iter()
                .map(|f| (f.group.as_str(), f.function.as_str()))
                .collect::<Vec<_>>(),
            [("gpio", "MX_GPIO_Init"), ("i2c", "MX_I2C1_Init")]
        );
        let gpio_c = "#include \"gpio.h\"\n\nvoid MX_GPIO_Init(void) {\n  GPIO_InitTypeDef GPIO_InitStruct = {0};\n}\n";
        let file =
            set_file_function_region(gpio_c, "lcd:u1", "MX_GPIO_Init", &files[0].body).unwrap();
        assert!(file.contains("  /* STM-DOCS BEGIN lcd:u1 MX_GPIO_Init · Docs 예제 */\n  GPIO_InitStruct.Pin = GPIO_PIN_8;"));
        assert_eq!(
            set_file_function_region(&file, "lcd:u1", "MX_GPIO_Init", "").unwrap(),
            gpio_c
        );
    }

    #[test]
    fn a_shared_region_goes_to_the_device_that_still_needs_it() {
        let module = i2c_module(None);
        let (code, _) = done(install_device_regions(MAIN, "lcd:u1", &module, Some(&[])));
        assert!(matches!(
            remove_device_regions(&code, "lcd:u1", None),
            Outcome::NeedOthers
        ));
        let other = Other {
            tag: "rtc:u2".into(),
            needs: module_needs(&module),
        };
        match remove_device_regions(&code, "lcd:u1", Some(&[other])) {
            Outcome::Done((kept, report)) => {
                assert!(kept.contains("/* STM-DOCS BEGIN rtc:u2 MX_I2C1_Init · Docs 예제 */"));
                assert!(!kept.contains("lcd:u1"));
                assert!(report.retagged >= 3);
            }
            Outcome::NeedOthers => panic!(),
        }
    }

    #[test]
    fn declarations_and_statements() {
        assert_eq!(
            statements("a(); if (x) { b(); } else { c(); } d();"),
            ["a();", " if (x) { b(); } else { c(); }", " d();"]
        );
        for text in [
            "int x;",
            "unsigned x = 1;",
            "static const char *name = 0;",
            "uint8_t data[4];",
            "struct point p;",
        ] {
            assert!(is_declaration(text.as_bytes()), "{text}");
        }
        for text in [
            "return x;",
            "x = 1;",
            "f(a, b);",
            "goto done;",
            "HAL_Delay(1);",
        ] {
            assert!(!is_declaration(text.as_bytes()), "{text}");
        }
        assert_eq!(loose_find("a  =\n b ;", "a = b;", 0, 99), None);
        assert_eq!(loose_find("x a  =\n b; y", "a = b;", 0, 99), Some((2, 10)));
    }
}
