//! The clock: which plan reaches a timer clock, SystemClock_Config from the clock tree, the ADC sampling times.

use super::*;

/// printf / scanf go to USART2 when it is enabled as an asynchronous UART that can transmit.
pub fn stdio_uart(config: &Value) -> bool {
    let Some(u) = get(config, &["peripherals", "USART2"]).filter(|u| js_truthy(u)) else {
        return false;
    };
    truthy(u.get("enabled"))
        && u.get("mode") != Some(&json!("synchronous"))
        && or(u.get("direction"), "TX_RX") != "RX"
}
/// The HSI plan of the older single clock setting on the F446: `{source, apb1, n?, divider?, latency}`.
pub fn clock_plan(hz: f64) -> Result<Value, String> {
    if hz == DEFAULT_TIMER_CLOCK_HZ {
        return Ok(json!({"source": "HSI", "apb1": 1, "latency": 0}));
    }
    // HSI removes any dependency on the Nucleo ST-LINK MCO / HSE jumper. APB1=/2, TIMx=HCLK, APB2=/1; F446 APB1 is
    // limited to 45 MHz.
    for divider in [4.0, 2.0, 6.0, 8.0] {
        let n = hz * divider / 1e6;
        if hz <= 90e6 && n.is_finite() && n.fract() == 0.0 && (100.0..=432.0).contains(&n) {
            return Ok(
                json!({"source": "PLLCLK", "apb1": 2, "n": crate::jsval::number(n), "divider": crate::jsval::number(divider), "latency": crate::jsval::number((hz / 30e6).ceil() - 1.0)}),
            );
        }
    }
    Err("main.c 생성: HSI 기본 16 MHz 또는 HSI PLL로 만들 수 있는 APB1 타이머 클록(12.5~90 MHz)을 사용하세요.".into())
}
/// STM32F103: SYSCLK = HSI 8 MHz, or HSI/2 × PLLMUL (2..16). APB1 ≤ 36 MHz, so above that it runs at /2 and the timer
/// clocks double back to SYSCLK. Flash: 0 WS ≤ 24 MHz, 1 WS ≤ 48 MHz, 2 WS above.
pub fn clock_plan_f1(hz: f64) -> Result<Value, String> {
    let latency = if hz <= 24e6 {
        0
    } else if hz <= 48e6 {
        1
    } else {
        2
    };
    if hz == 8e6 {
        return Ok(json!({"source": "HSI", "apb1": 1, "latency": 0}));
    }
    let mul = hz / 4e6;
    if mul.is_finite() && mul.fract() == 0.0 && (2.0..=16.0).contains(&mul) {
        return Ok(
            json!({"source": "PLLCLK", "apb1": if hz > 36e6 { 2 } else { 1 }, "mul": crate::jsval::number(mul), "latency": latency}),
        );
    }
    Err("main.c 생성: STM32F103은 HSI 8 MHz 또는 HSI/2 PLL로 만들 수 있는 8~64 MHz(4 MHz 단위) 타이머 클록을 사용하세요.".into())
}

/// ADC sampling times in cycles, shortest first (the last one is the default).
pub fn adc_sampling(family: &str) -> Option<&'static [f64]> {
    match family {
        mcu::F4 => Some(&[3.0, 15.0, 28.0, 56.0, 84.0, 112.0, 144.0, 480.0]),
        mcu::F1 => Some(&[1.5, 7.5, 13.5, 28.5, 41.5, 55.5, 71.5, 239.5]),
        _ => None,
    }
}
/// `ADC_SAMPLETIME_480CYCLES` / `ADC_SAMPLETIME_239CYCLES_5`.
pub fn adc_sampling_macro(cycles: Option<&Value>) -> String {
    // A whole number is one only when the setting is a number; otherwise JavaScript's conversion (null is 0).
    let c = match cycles {
        Some(Value::Null) => 0.0,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::String(s)) if s.trim().is_empty() => 0.0,
        Some(Value::String(s)) => s.trim().parse().unwrap_or(f64::NAN),
        other => num(other),
    };
    if cycles.is_some_and(Value::is_number) && c.is_finite() && c.fract() == 0.0 {
        format!("ADC_SAMPLETIME_{}CYCLES", js_number(c))
    } else {
        format!(
            "ADC_SAMPLETIME_{}CYCLE{}_5",
            js_number(c.floor()),
            if c < 2.0 { "" } else { "S" }
        )
    }
}
/// The sampling time of the project's ADC1: its own, or the family's longest.
pub(super) fn adc_sampling_of(config: &Value) -> Option<Value> {
    match get(config, &["peripherals", "ADC1", "samplingTime"]) {
        Some(v) if !v.is_null() => Some(v.clone()),
        _ => adc_sampling(text(config.get("family")))
            .and_then(|list| list.last())
            .map(|c| crate::jsval::number(*c)),
    }
}

/// SystemClock_Config from the project's Clock Configuration, as CubeMX writes it (HSE = ST-LINK MCO in BYPASS mode).
pub(super) fn tree_clock_lines(config: &Value, f1: bool) -> Vec<String> {
    let family = text(config.get("family"));
    let empty = Map::new();
    let t = config
        .get("clock")
        .and_then(Value::as_object)
        .unwrap_or(&empty);
    let q = clock::frequencies(family, t);
    let word = |key: &str| t.get(key).and_then(Value::as_str).unwrap_or("");
    let d = |key: &str| js_display(t.get(key));
    let pll = word("sysclkSource") == "PLLCLK";
    let hse = word("sysclkSource") == "HSE" || (pll && word("pllSource") == "HSE");
    let hsi = word("sysclkSource") == "HSI" || (pll && word("pllSource") == "HSI");
    let mut types: Vec<&str> = Vec::new();
    if hsi {
        types.push("RCC_OSCILLATORTYPE_HSI");
    }
    if hse {
        types.push("RCC_OSCILLATORTYPE_HSE");
    }
    let mut lines: Vec<String> = vec![
        "void SystemClock_Config(void) {".into(),
        "  RCC_OscInitTypeDef osc = {0};".into(),
        "  RCC_ClkInitTypeDef clk = {0};".into(),
    ];
    if !f1 {
        lines.push("  __HAL_RCC_PWR_CLK_ENABLE();".into());
        lines.push("  __HAL_PWR_VOLTAGESCALING_CONFIG(PWR_REGULATOR_VOLTAGE_SCALE1);".into());
    }
    lines.push(format!("  osc.OscillatorType = {};", types.join(" | ")));
    if hse {
        lines.push("  osc.HSEState = RCC_HSE_BYPASS;".into());
        if f1 {
            lines.push(format!(
                "  osc.HSEPredivValue = RCC_HSE_PREDIV_DIV{};",
                d("hsePrediv")
            ));
        }
    }
    if hsi {
        lines.push("  osc.HSIState = RCC_HSI_ON;".into());
        lines.push("  osc.HSICalibrationValue = RCC_HSICALIBRATION_DEFAULT;".into());
    }
    if !pll {
        lines.push("  osc.PLL.PLLState = RCC_PLL_OFF;".into());
    } else if f1 {
        lines.push("  osc.PLL.PLLState = RCC_PLL_ON;".into());
        lines.push(format!(
            "  osc.PLL.PLLSource = {};",
            if word("pllSource") == "HSE" {
                "RCC_PLLSOURCE_HSE"
            } else {
                "RCC_PLLSOURCE_HSI_DIV2"
            }
        ));
        lines.push(format!("  osc.PLL.PLLMUL = RCC_PLL_MUL{};", d("pllMul")));
    } else {
        lines.push("  osc.PLL.PLLState = RCC_PLL_ON;".into());
        lines.push(format!(
            "  osc.PLL.PLLSource = RCC_PLLSOURCE_{};",
            d("pllSource")
        ));
        lines.push(format!("  osc.PLL.PLLM = {};", d("pllM")));
        lines.push(format!("  osc.PLL.PLLN = {};", d("pllN")));
        lines.push(format!("  osc.PLL.PLLP = RCC_PLLP_DIV{};", d("pllP")));
        lines.push(format!("  osc.PLL.PLLQ = {};", d("pllQ")));
        lines.push("  osc.PLL.PLLR = 2;".into());
    }
    lines.push("  if (HAL_RCC_OscConfig(&osc) != HAL_OK) Error_Handler();".into());
    if clock::needs_over_drive(family, q.hclk) {
        lines.push("  /* HCLK above 168 MHz: the regulator runs in over-drive mode. */".into());
        lines.push("  if (HAL_PWREx_EnableOverDrive() != HAL_OK) Error_Handler();".into());
    }
    lines.push("  clk.ClockType = RCC_CLOCKTYPE_HCLK | RCC_CLOCKTYPE_SYSCLK | RCC_CLOCKTYPE_PCLK1 | RCC_CLOCKTYPE_PCLK2;".into());
    lines.push(format!(
        "  clk.SYSCLKSource = RCC_SYSCLKSOURCE_{};",
        d("sysclkSource")
    ));
    lines.push(format!("  clk.AHBCLKDivider = RCC_SYSCLK_DIV{};", d("ahb")));
    lines.push(format!("  clk.APB1CLKDivider = RCC_HCLK_DIV{};", d("apb1")));
    lines.push(format!("  clk.APB2CLKDivider = RCC_HCLK_DIV{};", d("apb2")));
    lines.push(format!(
        "  if (HAL_RCC_ClockConfig(&clk, FLASH_LATENCY_{}) != HAL_OK) Error_Handler();",
        clock::flash_latency(family, q.hclk)
    ));
    if f1 && truthy(get(config, &["peripherals", "ADC1", "enabled"])) {
        lines.push("  RCC_PeriphCLKInitTypeDef periph = {0};".into());
        lines.push("  periph.PeriphClockSelection = RCC_PERIPHCLK_ADC;".into());
        lines.push(format!(
            "  periph.AdcClockSelection = RCC_ADCPCLK2_DIV{};",
            d("adcPrescaler")
        ));
        lines.push("  if (HAL_RCCEx_PeriphCLKConfig(&periph) != HAL_OK) Error_Handler();".into());
    }
    lines.push("}".into());
    lines
}

// DMA handle names / link fields / data widths per request (CubeMX naming).
