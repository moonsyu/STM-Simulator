//! A HAL project's sources as the program the interpreter runs (`compileHal` of `src/hal-source.js` before the
//! move; feature 62 stage 6): the HAL structure layouts, the type names that are plain integers, the headers that read
//! as empty, and preprocessing and parsing in one go.

use crate::cparse::{self, Options};
use crate::cprep;
use crate::csedit::MAX_SOURCE_FILES;
use serde_json::{json, Map, Value};
use std::collections::HashSet;

// These are interpreter value layouts, not STM32 register or ABI definitions: `field` is a uint32_t, `field:Type`
// another type, `field:type[n]` an array. FATFS / FIL / DIR / FILINFO are FatFs R0.12 objects as interpreter values;
// file state lives in the SD card model.
pub const HAL_STRUCTS: [(&str, &str); 54] = [
    ("CAN_InitTypeDef", "Prescaler Mode SyncJumpWidth TimeSeg1 TimeSeg2 TimeTriggeredMode AutoBusOff AutoWakeUp AutoRetransmission ReceiveFifoLocked TransmitFifoPriority"),
    ("CAN_HandleTypeDef", "Instance Init:CAN_InitTypeDef State ErrorCode"),
    ("CAN_FilterTypeDef", "FilterIdHigh FilterIdLow FilterMaskIdHigh FilterMaskIdLow FilterFIFOAssignment FilterBank FilterMode FilterScale FilterActivation SlaveStartFilterBank"),
    ("CAN_TxHeaderTypeDef", "StdId ExtId IDE RTR DLC TransmitGlobalTime"),
    ("CAN_RxHeaderTypeDef", "StdId ExtId IDE RTR DLC Timestamp FilterMatchIndex"),
    ("I2S_InitTypeDef", "Mode Standard DataFormat MCLKOutput AudioFreq CPOL ClockSource FullDuplexMode"),
    ("I2S_HandleTypeDef", "Instance Init:I2S_InitTypeDef"),
    ("RCC_PLLI2SInitTypeDef", "PLLI2SM PLLI2SN PLLI2SP PLLI2SR PLLI2SQ"),
    ("RCC_PeriphCLKInitTypeDef", "PeriphClockSelection PLLI2S:RCC_PLLI2SInitTypeDef PLLI2SDivQ I2sApb1ClockSelection RTCClockSelection"),
    ("RTC_InitTypeDef", "HourFormat AsynchPrediv SynchPrediv OutPut OutPutRemap OutPutPolarity OutPutType"),
    ("RTC_TimeTypeDef", "Hours Minutes Seconds TimeFormat SubSeconds SecondFraction DayLightSaving StoreOperation"),
    ("RTC_DateTypeDef", "WeekDay Month Date Year"),
    ("RTC_AlarmTypeDef", "AlarmTime:RTC_TimeTypeDef AlarmMask AlarmSubSecondMask AlarmDateWeekDaySel AlarmDateWeekDay Alarm"),
    ("RTC_HandleTypeDef", "Instance Init:RTC_InitTypeDef Lock State"),
    ("DAC_HandleTypeDef", "Instance State Lock DMA_Handle1 DMA_Handle2 ErrorCode"),
    ("DAC_ChannelConfTypeDef", "DAC_Trigger DAC_OutputBuffer"),
    ("IWDG_InitTypeDef", "Prescaler Reload"),
    ("IWDG_HandleTypeDef", "Instance Init:IWDG_InitTypeDef"),
    ("WWDG_InitTypeDef", "Prescaler Window Counter EWIMode"),
    ("WWDG_HandleTypeDef", "Instance Init:WWDG_InitTypeDef"),
    ("GPIO_InitTypeDef", "Pin Mode Pull Speed Alternate"),
    ("UART_InitTypeDef", "BaudRate WordLength StopBits Parity Mode HwFlowCtl OverSampling"),
    ("UART_HandleTypeDef", "Instance Init:UART_InitTypeDef ErrorCode gState RxState hdmatx hdmarx RxEventType ReceptionType"),
    ("I2C_InitTypeDef", "ClockSpeed DutyCycle OwnAddress1 AddressingMode DualAddressMode OwnAddress2 GeneralCallMode NoStretchMode"),
    ("I2C_HandleTypeDef", "Instance Init:I2C_InitTypeDef ErrorCode hdmatx hdmarx State"),
    ("SPI_InitTypeDef", "Mode Direction DataSize CLKPolarity CLKPhase NSS BaudRatePrescaler FirstBit TIMode CRCCalculation CRCPolynomial"),
    ("SPI_HandleTypeDef", "Instance Init:SPI_InitTypeDef ErrorCode hdmatx hdmarx State"),
    ("ADC_InitTypeDef", "ClockPrescaler Resolution ScanConvMode ContinuousConvMode DiscontinuousConvMode NbrOfDiscConversion ExternalTrigConvEdge ExternalTrigConv DataAlign NbrOfConversion DMAContinuousRequests EOCSelection"),
    ("ADC_HandleTypeDef", "Instance Init:ADC_InitTypeDef ErrorCode DMA_Handle State"),
    ("ADC_ChannelConfTypeDef", "Channel Rank SamplingTime Offset"),
    ("TIM_Base_InitTypeDef", "Prescaler CounterMode Period ClockDivision RepetitionCounter AutoReloadPreload"),
    ("TIM_HandleTypeDef", "Instance Init:TIM_Base_InitTypeDef Channel hdma:uint32_t[7] State"),
    ("TIM_ClockConfigTypeDef", "ClockSource ClockPolarity ClockPrescaler ClockFilter"),
    ("TIM_MasterConfigTypeDef", "MasterOutputTrigger MasterSlaveMode"),
    ("TIM_BreakDeadTimeConfigTypeDef", "OffStateRunMode OffStateIDLEMode LockLevel DeadTime BreakState BreakPolarity BreakFilter AutomaticOutput"),
    ("TIM_IC_InitTypeDef", "ICPolarity ICSelection ICPrescaler ICFilter"),
    ("TIM_Encoder_InitTypeDef", "EncoderMode IC1Polarity IC1Selection IC1Prescaler IC1Filter IC2Polarity IC2Selection IC2Prescaler IC2Filter"),
    ("TIM_OC_InitTypeDef", "OCMode Pulse OCPolarity OCNPolarity OCFastMode OCIdleState OCNIdleState"),
    ("RCC_PLLInitTypeDef", "PLLState PLLSource PLLM PLLN PLLP PLLQ PLLR"),
    ("RCC_OscInitTypeDef", "OscillatorType HSEState LSEState HSIState HSICalibrationValue LSIState PLL:RCC_PLLInitTypeDef"),
    ("RCC_ClkInitTypeDef", "ClockType SYSCLKSource AHBCLKDivider APB1CLKDivider APB2CLKDivider"),
    ("DMA_InitTypeDef", "Channel Direction PeriphInc MemInc PeriphDataAlignment MemDataAlignment Mode Priority FIFOMode FIFOThreshold MemBurst PeriphBurst"),
    ("DMA_HandleTypeDef", "Instance Init:DMA_InitTypeDef Parent State ErrorCode XferCpltCallback XferHalfCpltCallback XferM1CpltCallback XferM1HalfCpltCallback XferErrorCallback XferAbortCallback"),
    ("USART_InitTypeDef", "BaudRate WordLength StopBits Parity Mode CLKPolarity CLKPhase CLKLastBit"),
    ("USART_HandleTypeDef", "Instance Init:USART_InitTypeDef hdmatx hdmarx State ErrorCode"),
    ("DCMI_InitTypeDef", "SynchroMode PCKPolarity VSPolarity HSPolarity CaptureRate ExtendedDataMode SyncroCode JPEGMode ByteSelectMode ByteSelectStart LineSelectMode LineSelectStart"),
    ("DCMI_HandleTypeDef", "Instance Init:DCMI_InitTypeDef DMA_Handle State ErrorCode XferCount XferSize XferTransferNumber pBuffPtr"),
    ("SD_InitTypeDef", "ClockEdge ClockBypass ClockPowerSave BusWide HardwareFlowControl ClockDiv"),
    ("HAL_SD_CardInfoTypeDef", "CardType CardVersion Class RelCardAdd BlockNbr BlockSize LogBlockNbr LogBlockSize"),
    ("SD_HandleTypeDef", "Instance Init:SD_InitTypeDef hdmatx hdmarx State ErrorCode SdCard:HAL_SD_CardInfoTypeDef Context"),
    ("FATFS", "fs_type pdrv n_fats wflag fsi_flag id n_rootdir csize n_fatent fsize volbase fatbase dirbase database winsect free_clst last_clst"),
    ("FIL", "obj_id flag err fptr clust sect fsize sclust"),
    ("DIR", "obj_id dptr clust sect blk_ofs"),
    ("FILINFO", "fsize fdate ftime fattrib fname:char[13]"),
];
pub const F1_STRUCTS: [(&str, &str); 11] = [
    ("RCC_PeriphCLKInitTypeDef", "PeriphClockSelection RTCClockSelection AdcClockSelection UsbClockSelection"),
    ("RTC_InitTypeDef", "AsynchPrediv OutPut"),
    ("RTC_TimeTypeDef", "Hours Minutes Seconds"),
    ("RTC_AlarmTypeDef", "AlarmTime:RTC_TimeTypeDef Alarm"),
    ("RTC_HandleTypeDef", "Instance Init:RTC_InitTypeDef DateToUpdate:RTC_DateTypeDef Lock State"),
    ("GPIO_InitTypeDef", "Pin Mode Pull Speed"),
    ("ADC_InitTypeDef", "DataAlign ScanConvMode ContinuousConvMode NbrOfConversion DiscontinuousConvMode NbrOfDiscConversion ExternalTrigConv"),
    ("ADC_ChannelConfTypeDef", "Channel Rank SamplingTime"),
    ("RCC_PLLInitTypeDef", "PLLState PLLSource PLLMUL"),
    ("RCC_OscInitTypeDef", "OscillatorType HSEState HSEPredivValue LSEState HSIState HSICalibrationValue LSIState PLL:RCC_PLLInitTypeDef"),
    ("DMA_InitTypeDef", "Direction PeriphInc MemInc PeriphDataAlignment MemDataAlignment Mode Priority"),
];
pub const HAL_ALIASES: [(&str, &str); 28] = [
    ("FRESULT", "int"),
    ("UINT", "uint32_t"),
    ("BYTE", "uint8_t"),
    ("WORD", "uint16_t"),
    ("DWORD", "uint32_t"),
    ("QWORD", "uint32_t"),
    ("FSIZE_t", "uint32_t"),
    ("LBA_t", "uint32_t"),
    ("TCHAR", "char"),
    ("DSTATUS", "uint8_t"),
    ("HAL_SD_CardStateTypeDef", "uint32_t"),
    ("HAL_DMA_StateTypeDef", "int"),
    ("HAL_UART_StateTypeDef", "int"),
    ("HAL_USART_StateTypeDef", "int"),
    ("HAL_DCMI_StateTypeDef", "int"),
    ("HAL_SD_StateTypeDef", "int"),
    ("HAL_SPI_StateTypeDef", "int"),
    ("HAL_I2C_StateTypeDef", "int"),
    ("HAL_LockTypeDef", "int"),
    ("HAL_RTCStateTypeDef", "int"),
    ("HAL_DAC_StateTypeDef", "int"),
    ("FunctionalState", "int"),
    ("FlagStatus", "int"),
    ("ITStatus", "int"),
    ("IRQn_Type", "int"),
    ("HAL_DMA_LevelCompleteTypeDef", "int"),
    ("HAL_DMA_CallbackIDTypeDef", "int"),
    ("HAL_UART_RxEventTypeTypeDef", "uint32_t"),
];
/// The F4-only types are not declared for F1 sources: `^(I2S_|RCC_PLLI2S|DCMI_|SD_|HAL_SD_|DAC_)`.
fn f4_only(name: &str) -> bool {
    ["I2S_", "RCC_PLLI2S", "DCMI_", "SD_", "HAL_SD_", "DAC_"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}
/// `halStructs(family)`: the layouts as texts, F1's own (stm32f1xx_hal_*.h) where they differ from the F4's.
pub fn hal_structs(f1: bool) -> Vec<(&'static str, &'static str)> {
    if !f1 {
        return HAL_STRUCTS.to_vec();
    }
    HAL_STRUCTS
        .iter()
        .filter(|(name, _)| !f4_only(name))
        .map(|&(name, fields)| {
            let own = F1_STRUCTS.iter().find(|(n, _)| *n == name);
            (name, own.map_or(fields, |(_, f)| f))
        })
        .collect()
}
/// A layout text as the fields the parser knows a structure by.
fn fields(text: &str) -> Value {
    let list: Vec<Value> = text
        .split(' ')
        .map(|f| {
            let mut parts = f.split(':');
            let key = parts.next().unwrap_or("");
            let spec = parts.next().unwrap_or("uint32_t");
            // `^(\w+)\[(\d+)\]$`
            let array = spec.strip_suffix(']').and_then(|s| s.split_once('[')).filter(|(t, n)| {
                let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                word(t) && !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())
            });
            match array {
                Some((t, n)) => json!({"name": key, "type": t, "constant": false, "array": true, "size": n.parse::<f64>().unwrap_or(0.0)}),
                None => json!({"name": key, "type": spec, "constant": false}),
            }
        })
        .collect();
    Value::Array(list)
}
/// The headers of a HAL project that read as empty (`prefix`: stm32f4xx / stm32f1xx).
pub fn system_headers(prefix: &str) -> HashSet<String> {
    let mut set: HashSet<String> = [
        "main.h",
        "stdint.h",
        "stddef.h",
        "stdbool.h",
        "string.h",
        "stdlib.h",
        "ctype.h",
        "stdio.h",
        "math.h",
        "fatfs.h",
        "ff.h",
        "ff_gen_drv.h",
        "diskio.h",
        "sd_diskio.h",
        "user_diskio.h",
        "bsp_driver_sd.h",
        "fatfs_platform.h",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for name in ["_hal.h", ".h", "_it.h", "_hal_conf.h"] {
        set.insert(format!("{prefix}{name}"));
    }
    for part in [
        "gpio", "gpio_ex", "uart", "usart", "tim", "tim_ex", "adc", "adc_ex", "i2c", "spi", "rcc",
        "rcc_ex", "cortex", "pwr", "pwr_ex", "dma", "dma_ex", "dcmi", "sd", "uart_ex",
    ] {
        set.insert(format!("{prefix}_hal_{part}.h"));
    }
    set
}
/// What stops `compile_hal`: the message and, when it is known, the place `{file, line}`.
pub struct Refused {
    pub message: String,
    pub location: Option<Value>,
}
impl Refused {
    pub fn plain(message: String) -> Refused {
        Refused {
            message,
            location: None,
        }
    }
}
impl From<cprep::Stop> for Refused {
    fn from(stop: cprep::Stop) -> Refused {
        match stop {
            cprep::Stop::At(message, file, line) => Refused {
                message,
                location: Some(json!({"file": file, "line": line})),
            },
            cprep::Stop::Plain(message) => Refused::plain(message),
        }
    }
}
/// `compileHal(source, files, family)`: the program of cparse (`same` and all), for a family that exists.
pub fn compile_hal(source: &str, files: &[Value], family: &str) -> Result<Value, Refused> {
    let plain = |message: String| Refused {
        message,
        location: None,
    };
    let profile = crate::mcu::profile(family).map_err(plain)?;
    let text = |key: &str| profile["hal"][key].as_str().unwrap_or("").to_string();
    let structs: Map<String, Value> = hal_structs(profile["pinMux"] == "remap")
        .into_iter()
        .map(|(name, layout)| (name.to_string(), fields(layout)))
        .collect();
    if source.encode_utf16().count() > 300_000 || files.len() > MAX_SOURCE_FILES {
        return Err(plain(cprep::LIMITS.into()));
    }
    let defines = [
        (text("define"), "1".to_string()),
        ("USE_HAL_DRIVER".to_string(), "1".to_string()),
    ];
    let (prepared, lines) = cprep::prepare(
        source,
        files,
        &system_headers(&text("prefix")),
        &defines,
        &Map::new(),
    )
    .map_err(Refused::from)?;
    let source_map: Vec<Value> = lines
        .iter()
        .map(|(file, line)| json!({"file": file, "line": line}))
        .collect();
    let options = Options {
        hal: true,
        structs,
        aliases: HAL_ALIASES
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        source_map: Some(source_map),
        ..Options::default()
    };
    compile_prepared(&prepared, &lines, &options)
}
/// The program of a preprocessed text; a message names the file and the line each of its lines came from.
pub fn compile_prepared(
    text: &str,
    lines: &[(String, usize)],
    options: &Options,
) -> Result<Value, Refused> {
    cparse::compile(text, options).map_err(|stop| match stop {
        cparse::Stop::At(message, location) => {
            let shown = |key: &str| location.get(key).map_or("undefined".into(), cparse::plain);
            Refused {
                message: format!("{}:{}: {message}", shown("file"), shown("line")),
                location: Some(location),
            }
        }
        // An error of the tokens names the line of the preprocessed text: `N행:` becomes the file and line it was.
        cparse::Stop::Plain(message) => {
            let digits = message.chars().take_while(char::is_ascii_digit).count();
            let place = (digits > 0 && message[digits..].starts_with("행:"))
                .then(|| message[..digits].parse::<usize>().ok())
                .flatten()
                .and_then(|n| n.checked_sub(1))
                .and_then(|n| lines.get(n));
            match place {
                Some((file, line)) => Refused {
                    message: format!("{file}:{line}:{}", &message[digits + "행:".len()..]),
                    location: Some(json!({"file": file, "line": line})),
                },
                None => Refused::plain(message),
            }
        }
    })
}
pub fn failed(refused: Refused) -> Value {
    json!({"failed": {"message": refused.message, "location": refused.location}})
}
/// `[source, files, family]`: `{program}` or `{failed: {message, location}}`.
pub fn call(args: &Value) -> Value {
    let (Some(source), Some(files)) = (
        args.get(0).and_then(Value::as_str),
        args.get(1).and_then(Value::as_array),
    ) else {
        return failed(Refused {
            message: cprep::LIMITS.into(),
            location: None,
        });
    };
    match compile_hal(
        source,
        files,
        args.get(2).and_then(Value::as_str).unwrap_or(""),
    ) {
        Ok(program) => json!({"program": program}),
        Err(refused) => failed(refused),
    }
}
/// The tables `hal-source.js` exports: `{structs, f1Structs, aliases}`.
pub fn tables() -> Value {
    let object = |list: &[(&str, &str)]| -> Value {
        Value::Object(
            list.iter()
                .map(|(k, v)| (k.to_string(), json!(v)))
                .collect(),
        )
    };
    json!({"structs": object(&HAL_STRUCTS), "f1Structs": object(&hal_structs(true)), "aliases": object(&HAL_ALIASES)})
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hal_source_becomes_a_program_and_an_error_names_its_file() {
        let files = [json!({"name": "app.h", "text": "#define N 3\n"})];
        let source = "#include \"main.h\"\n#include \"app.h\"\nGPIO_InitTypeDef g;\nint main(void) { g.Alternate = N; return 0; }\n";
        let Ok(program) = compile_hal(source, &files, crate::mcu::DEFAULT_FAMILY) else {
            panic!("refused");
        };
        assert!(program["functions"]["main"].is_object());
        assert_eq!(program["structs"]["TIM_HandleTypeDef"][3]["size"], 7.0);
        let Err(refused) = compile_hal(
            "int main(void) {\n  return 0 +;\n}\n",
            &[],
            crate::mcu::DEFAULT_FAMILY,
        ) else {
            panic!("accepted");
        };
        assert!(
            refused.message.starts_with("main.c:2:"),
            "{}",
            refused.message
        );
        assert_eq!(refused.location, Some(json!({"file": "main.c", "line": 2})));
        let Err(refused) = compile_hal("int a;\nchar c = '';\n", &[], crate::mcu::DEFAULT_FAMILY)
        else {
            panic!("accepted");
        };
        assert!(
            refused.message.starts_with("main.c:"),
            "{}",
            refused.message
        );
    }
    #[test]
    fn the_f1_has_its_own_layouts_and_no_f4_only_types() {
        let f1 = hal_structs(true);
        assert_eq!(f1.len(), 44);
        assert!(f1
            .iter()
            .any(|(n, f)| *n == "GPIO_InitTypeDef" && *f == "Pin Mode Pull Speed"));
        assert!(!f1.iter().any(|(n, _)| n.starts_with("DCMI_")));
        assert_eq!(hal_structs(false).len(), 54);
    }
}
