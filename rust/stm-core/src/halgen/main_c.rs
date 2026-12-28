//! main.c: what it is written from, `main`, the clock, the GPIO and the DMA functions.

use super::*;

/// What the functions of main.c are written from: the project's settings, read once.
pub(super) struct Main<'a> {
    pub(super) config: &'a Value,
    pub(super) family_id: String,
    pub(super) family: &'static Value,
    pub(super) f1: bool,
    pub(super) minimal: bool,
    pub(super) legacy_gpio: bool,
    pub(super) peripherals: Option<&'a Value>,
    pub(super) nvic: Option<&'a Value>,
    pub(super) timer_clock: Option<&'a Value>,
    pub(super) tree: Option<clock::Frequencies>,
    pub(super) plan: Option<Value>,
    pub(super) all_pins: Vec<(&'a String, &'a Value)>,
    pub(super) pins: Vec<(&'a String, &'a Value)>,
    pub(super) irqs: Vec<(&'a String, &'a Value)>,
    pub(super) dcmi_pins: Vec<(&'a String, &'a Value)>,
    pub(super) gpio_init: bool,
    pub(super) dma: Vec<(&'a String, &'a Value)>,
    pub(super) active: Vec<(&'a String, &'a Value)>,
}
pub(super) fn function(p: &Value) -> String {
    text(p.get("function")).to_string()
}
fn port(pin: &str) -> String {
    pin.chars()
        .nth(1)
        .map_or("undefined".to_string(), String::from)
}
fn number(pin: &str) -> String {
    pin.get(2..).unwrap_or("").to_string()
}
impl<'a> Main<'a> {
    fn new(config: &'a Value, minimal: bool, legacy_gpio: bool) -> Result<Self, String> {
        let family_id = match config.get("family") {
            None => mcu::DEFAULT_FAMILY.to_string(),
            Some(f) => js_display(Some(f)),
        };
        let family = mcu::profile(&family_id)?;
        let f1 = family["pinMux"] == "remap";
        let peripherals = config.get("peripherals");
        let nvic = config.get("nvic");
        let timer_clock = config.get("timerClockHz");
        let tree = config
            .get("clock")
            .filter(|c| js_truthy(c))
            .map(|c| clock::frequencies(&family_id, c.as_object().unwrap_or(&Map::new())));
        let plan = match &tree {
            Some(_) => None,
            None if f1 => Some(clock_plan_f1(num(timer_clock))?),
            None => Some(clock_plan(num(timer_clock))?),
        };
        let all_pins = entries(config.get("pins"));
        let pins: Vec<(&String, &Value)> = all_pins
            .iter()
            .copied()
            .filter(|(_, p)| !matches!(function(p).as_str(), "Reset" | "Reserved"))
            .collect();
        let irqs: Vec<(&String, &Value)> = entries(nvic)
            .into_iter()
            .filter(|(_, p)| truthy(p.get("enabled")))
            .collect();
        // The camera lines of the DCMI: Reserved pins that keep their signal (DCMI_D0 …, the STM32F446RE only). The Pinout
        // does not manage them, but MX_DCMI_Init is generated, so their alternate function is set with the other pins.
        let dcmi_pins: Vec<(&String, &Value)> = all_pins
            .iter()
            .copied()
            .filter(|(_, p)| {
                !f1 && function(p) == "Reserved" && text(p.get("signal")).starts_with("DCMI_")
            })
            .collect();
        let gpio_init = !minimal || !pins.is_empty() || !irqs.is_empty() || !dcmi_pins.is_empty();
        let dma = entries(config.get("dma"));
        let active: Vec<(&String, &Value)> = entries(peripherals)
            .into_iter()
            .filter(|(_, p)| truthy(p.get("enabled")))
            .collect();
        Ok(Main {
            config,
            family_id,
            family,
            f1,
            minimal,
            legacy_gpio,
            peripherals,
            nvic,
            timer_clock,
            tree,
            plan,
            all_pins,
            pins,
            irqs,
            dcmi_pins,
            gpio_init,
            dma,
            active,
        })
    }
    pub(super) fn periph_of(&self, id: &str) -> Option<&'a Value> {
        self.peripherals.and_then(|p| p.get(id))
    }
    pub(super) fn nvic_on(&self, irq: &str) -> bool {
        truthy(
            self.nvic
                .and_then(|n| n.get(irq))
                .and_then(|line| line.get("enabled")),
        )
    }
    /// A USART in synchronous mode.
    pub(super) fn sync(&self, id: &str) -> bool {
        is_serial(id)
            && self.periph_of(id).and_then(|p| p.get("mode")) == Some(&json!("synchronous"))
    }
    /// (HAL type, handle name) of a peripheral of this family.
    pub(super) fn handle(&self, id: &str) -> Result<(String, String), String> {
        let family_id = &self.family_id;
        let has = |section: &str, id: &str| self.family[section].get(id).is_some();
        let digits = || id.chars().filter(char::is_ascii_digit).collect::<String>();
        Ok(if has("timers", id) {
            ("TIM".into(), format!("htim{}", id.get(3..).unwrap_or("")))
        } else {
            match id {
                "ADC1" => ("ADC".into(), "hadc1".into()),
                "SDIO" => ("SD".into(), "hsd".into()),
                "DCMI" => ("DCMI".into(), "hdcmi".into()),
                "RTC" => ("RTC".into(), "hrtc".into()),
                "DAC" => ("DAC".into(), "hdac".into()),
                "IWDG" => ("IWDG".into(), "hiwdg".into()),
                "WWDG" => ("WWDG".into(), "hwwdg".into()),
                _ if is_can(id) && has("extra", id) => {
                    ("CAN".into(), canconfig::can_handle(&self.family_id, id))
                }
                _ if is_spi(id) => ("SPI".into(), bus_handle(id)),
                _ if is_i2c(id) => ("I2C".into(), bus_handle(id)),
                _ if has("serial", id) && self.sync(id) => {
                    ("USART".into(), format!("husart{}", digits()))
                }
                _ if has("serial", id) => ("UART".into(), serial_handle(id)),
                _ => {
                    return Err(format!(
                        "main.c 생성: {family_id}에 없는 주변장치입니다: {id}"
                    ))
                }
            }
        })
    }
    pub(super) fn init_name(&self, id: &str) -> String {
        if id == "SDIO" {
            "MX_SDIO_SD_Init".to_string()
        } else if is_can(id) {
            canconfig::can_init_name(&self.family_id, id)
        } else {
            format!(
                "MX_{id}{}_Init",
                if is_serial(id) && !self.sync(id) {
                    "_UART"
                } else {
                    ""
                }
            )
        }
    }
    pub(super) fn serials(&self) -> Vec<&(&'a String, &'a Value)> {
        self.active.iter().filter(|(id, _)| is_serial(id)).collect()
    }
    pub(super) fn timers(&self) -> Vec<&(&'a String, &'a Value)> {
        self.active.iter().filter(|(id, _)| is_timer(id)).collect()
    }
    /// The includes, the handles and the prototypes.
    fn top(&self, lines: &mut Vec<String>) -> Result<(), String> {
        let family_id = &self.family_id;
        lines.push("#include \"main.h\"".into());
        if !self.minimal {
            lines.push("#include <stdio.h>".into());
        }
        lines.push("/* USER CODE BEGIN Includes */".into());
        lines.push("/* USER CODE END Includes */".into());
        lines.push(String::new());
        lines.push(format!(
            "/* Copy this main.c into a CubeIDE {family_id} project with matching"
        ));
        lines
            .push(" * pin / peripheral / NVIC settings and Cube-generated IRQ / MSP files.".into());
        lines.push(match (&self.tree, &self.plan) {
            (Some(q), _) => {
                let c = self.config.get("clock").unwrap();
                let source = if c.get("sysclkSource") == Some(&json!("PLLCLK")) {
                    format!("{} PLL", js_display(c.get("pllSource")))
                } else {
                    format!("{} direct", js_display(c.get("sysclkSource")))
                };
                format!(
                    " * Clock: {source}, SYSCLK {}, HCLK {}, APB1 {} (timers {}), APB2 {} (timers {}).",
                    clock::mhz(q.sysclk),
                    clock::mhz(q.hclk),
                    clock::mhz(q.pclk1),
                    clock::mhz(q.tim1),
                    clock::mhz(q.pclk2),
                    clock::mhz(q.tim2)
                )
            }
            (None, plan) => format!(
                " * Clock: {}, APB1 timer clock = {} Hz.",
                if plan.as_ref().is_some_and(|p| p["source"] == "HSI") {
                    "HSI direct (PLL off)"
                } else {
                    "HSI PLL"
                },
                js_display(self.timer_clock)
            ),
        });
        if self.minimal {
            lines.push(" */".into());
        } else {
            lines.push(
                if stdio_uart(self.config) {
                    " * printf / scanf: USART2 (ST-LINK virtual COM port) through _write / _read below."
                } else {
                    " * printf: SWV ITM port 0 (enable SWV in the debugger). Enable USART2 in Pinout to print on the UART."
                }
                .into(),
            );
            lines.push(
                " * With newlib-nano, enable -u _printf_float for floating-point printf. */".into(),
            );
        }
        lines.push(String::new());
        for (id, _) in &self.active {
            let (kind, name) = self.handle(id)?;
            lines.push(format!("{kind}_HandleTypeDef {name};"));
        }
        for (request, _) in &self.dma {
            lines.push(format!("DMA_HandleTypeDef {};", dma_handle(request)));
        }
        lines.extend(
            [
                "/* USER CODE BEGIN PV */",
                "/* USER CODE END PV */",
                "",
                "void SystemClock_Config(void);",
                "void Error_Handler(void);",
            ]
            .map(String::from),
        );
        if self.gpio_init {
            lines.push("static void MX_GPIO_Init(void);".into());
        }
        if !self.dma.is_empty() {
            lines.push("static void MX_DMA_Init(void);".into());
        }
        for (id, _) in &self.active {
            lines.push(format!("static void {}(void);", self.init_name(id)));
        }
        Ok(())
    }
    /// `int main(void)` and its example loop.
    fn main_function(&self, lines: &mut Vec<String>) -> Result<(), String> {
        let (serials, timers) = (self.serials(), self.timers());
        lines.extend(
            [
                "",
                "/* USER CODE BEGIN 0 */",
                "/* USER CODE END 0 */",
                "",
                "int main(void) {",
                "  HAL_Init();",
            ]
            .map(String::from),
        );
        // CubeMX sets these in HAL_MspInit (priority group) and stm32xxxx_hal_conf.h (TICK_INT_PRIORITY); a single main.c
        // sets them right after HAL_Init(). HAL_InitTick() keeps the priority when SystemClock_Config() reconfigures SysTick.
        let setting = |key: &str, default: i64| match self.config.get(key) {
            Some(v) if !v.is_null() => v.clone(),
            _ => json!(default),
        };
        let group = setting("nvicGroup", mcu::NVIC_GROUP_DEFAULT);
        if group != json!(mcu::NVIC_GROUP_DEFAULT) {
            lines.push(format!(
                "  HAL_NVIC_SetPriorityGrouping(NVIC_PRIORITYGROUP_{});",
                js_display(Some(&group))
            ));
        }
        let tick = setting("tickPriority", mcu::TICK_PRIORITY_DEFAULT);
        if tick != json!(mcu::TICK_PRIORITY_DEFAULT) {
            lines.push(format!("  HAL_InitTick({});", js_display(Some(&tick))));
        }
        lines.push("  SystemClock_Config();".into());
        if self.gpio_init {
            lines.push("  MX_GPIO_Init();".into());
        }
        if !self.dma.is_empty() {
            lines.push("  MX_DMA_Init();".into());
        }
        for (id, _) in &self.active {
            lines.push(format!("  {}();", self.init_name(id)));
        }
        lines.push("  /* USER CODE BEGIN 2 */".into());
        if !self.minimal {
            for (id, p) in timers.iter().map(|t| (t.0, t.1)) {
                let h = self.handle(id)?.1;
                let mode = text(p.get("mode"));
                if mode == "encoder" {
                    lines.push(format!("  HAL_TIM_Encoder_Start(&{h}, TIM_CHANNEL_ALL);"));
                } else if matches!(mode, "pwm" | "oc" | "capture") {
                    for (_, value) in &self.all_pins {
                        let f = function(value);
                        if let Some(ch) = channel_of(&f, id, false) {
                            let start = if mode == "pwm" {
                                "PWM_Start".to_string()
                            } else {
                                format!(
                                    "{}_Start{}",
                                    if mode == "oc" { "OC" } else { "IC" },
                                    if self.nvic_on(&timer_cc_irq(id, self.f1)) {
                                        "_IT"
                                    } else {
                                        ""
                                    }
                                )
                            };
                            lines.push(format!("  HAL_TIM_{start}(&{h}, TIM_CHANNEL_{ch});"));
                        }
                        // Complementary output of an advanced timer (TIMx_CHnN).
                        if let Some(ch) = channel_of(&f, id, true).filter(|_| mode != "capture") {
                            lines.push(format!(
                                "  HAL_TIMEx_{}_Start(&{h}, TIM_CHANNEL_{ch});",
                                if mode == "pwm" { "PWMN" } else { "OCN" }
                            ));
                        }
                    }
                } else if self.nvic_on(&timer_irq(id, self.f1)) {
                    lines.push(format!("  HAL_TIM_Base_Start_IT(&{h});"));
                }
            }
            if truthy(self.periph_of("DAC").and_then(|p| p.get("enabled"))) {
                for (_, p) in &self.all_pins {
                    if let Some(ch) = mcu::dac_channel_of(&function(p)) {
                        let n = &ch[3..];
                        if !self.dma.iter().any(|(r, _)| **r == format!("DAC{n}")) {
                            lines.push(format!("  HAL_DAC_Start(&hdac, DAC_CHANNEL_{n});"));
                        }
                    }
                }
            }
            if serials.iter().any(|(id, _)| !self.sync(id)) {
                lines.push("  uint8_t message[] = \"HAL ready\\r\\n\";".into());
                for (id, _) in serials.iter().map(|s| (s.0, s.1)) {
                    if !self.sync(id) {
                        lines.push(format!(
                            "  HAL_UART_Transmit(&{}, message, sizeof(message)-1, 100);",
                            serial_handle(id)
                        ));
                    }
                }
            }
        }
        lines.extend(
            [
                "  /* USER CODE END 2 */",
                "  while (1) {",
                "    /* USER CODE BEGIN 3 */",
            ]
            .map(String::from),
        );
        if !self.minimal {
            if let Some((pin, _)) = self
                .all_pins
                .iter()
                .find(|(_, p)| function(p) == "GPIO_Output")
            {
                lines.push(format!(
                    "    HAL_GPIO_TogglePin(GPIO{}, GPIO_PIN_{});",
                    pin.chars()
                        .nth(1)
                        .map_or("undefined".to_string(), String::from),
                    pin.get(2..).unwrap_or("")
                ));
            }
        }
        // IWDG: the example loop refreshes it and waits at most half its timeout (CubeMX's default is about 0.4-0.5 s).
        let iwdg = self.periph_of("IWDG").filter(|p| truthy(p.get("enabled")));
        if !self.minimal {
            if iwdg.is_some() {
                lines.push("    HAL_IWDG_Refresh(&hiwdg);".into());
            }
            let delay = match iwdg {
                Some(p) => {
                    let half = (mcu::iwdg_timeout_ms(p, &self.family_id) / 2.0).floor();
                    if half.is_nan() {
                        f64::NAN
                    } else {
                        half.clamp(1.0, 500.0)
                    }
                }
                None => 500.0,
            };
            lines.push(format!("    HAL_Delay({});", js_number(delay)));
        }
        lines.extend(["    /* USER CODE END 3 */", "  }", "}", ""].map(String::from));
        Ok(())
    }
    /// SystemClock_Config: from the clock tree, or for the timer clock alone.
    fn clock_config(&self, lines: &mut Vec<String>) {
        if self.tree.is_some() {
            lines.extend(tree_clock_lines(self.config, self.f1));
        } else {
            let plan = self.plan.as_ref().unwrap();
            lines.extend(
                [
                    "void SystemClock_Config(void) {",
                    "  RCC_OscInitTypeDef osc = {0};",
                    "  RCC_ClkInitTypeDef clk = {0};",
                ]
                .map(String::from),
            );
            if !self.f1 {
                lines.push("  __HAL_RCC_PWR_CLK_ENABLE();".into());
                lines.push(
                    "  __HAL_PWR_VOLTAGESCALING_CONFIG(PWR_REGULATOR_VOLTAGE_SCALE1);".into(),
                );
            }
            lines.extend(
                [
                    "  osc.OscillatorType = RCC_OSCILLATORTYPE_HSI;",
                    "  osc.HSIState = RCC_HSI_ON;",
                    "  osc.HSICalibrationValue = RCC_HSICALIBRATION_DEFAULT;",
                ]
                .map(String::from),
            );
            if plan["source"] == "HSI" {
                lines.push("  osc.PLL.PLLState = RCC_PLL_OFF;".into());
            } else if self.f1 {
                lines.push("  osc.PLL.PLLState = RCC_PLL_ON;".into());
                lines.push("  osc.PLL.PLLSource = RCC_PLLSOURCE_HSI_DIV2;".into());
                lines.push(format!("  osc.PLL.PLLMUL = RCC_PLL_MUL{};", plan["mul"]));
            } else {
                lines.push("  osc.PLL.PLLState = RCC_PLL_ON;".into());
                lines.push("  osc.PLL.PLLSource = RCC_PLLSOURCE_HSI;".into());
                lines.push("  osc.PLL.PLLM = 16;".into());
                lines.push(format!("  osc.PLL.PLLN = {};", plan["n"]));
                lines.push(format!("  osc.PLL.PLLP = RCC_PLLP_DIV{};", plan["divider"]));
                lines.push("  osc.PLL.PLLQ = 7;".into());
                lines.push("  osc.PLL.PLLR = 2;".into());
            }
            lines.push("  if (HAL_RCC_OscConfig(&osc) != HAL_OK) Error_Handler();".into());
            lines.push("  clk.ClockType = RCC_CLOCKTYPE_HCLK | RCC_CLOCKTYPE_SYSCLK | RCC_CLOCKTYPE_PCLK1 | RCC_CLOCKTYPE_PCLK2;".into());
            lines.push(format!(
                "  clk.SYSCLKSource = RCC_SYSCLKSOURCE_{};",
                text(plan.get("source"))
            ));
            lines.push("  clk.AHBCLKDivider = RCC_SYSCLK_DIV1;".into());
            lines.push(format!(
                "  clk.APB1CLKDivider = RCC_HCLK_DIV{};",
                plan["apb1"]
            ));
            lines.push("  clk.APB2CLKDivider = RCC_HCLK_DIV1;".into());
            lines.push(format!(
                "  if (HAL_RCC_ClockConfig(&clk, FLASH_LATENCY_{}) != HAL_OK) Error_Handler();",
                plan["latency"]
            ));
            // F1 ADC clock (PCLK2 = SYSCLK here) must stay at or below 14 MHz.
            if self.f1 && truthy(self.periph_of("ADC1").and_then(|p| p.get("enabled"))) {
                let hz = num(self.timer_clock);
                let div = [2.0, 4.0, 6.0, 8.0]
                    .into_iter()
                    .find(|n| hz / n <= 14e6)
                    .map_or("undefined".to_string(), js_number);
                lines.push("  RCC_PeriphCLKInitTypeDef periph = {0};".into());
                lines.push("  periph.PeriphClockSelection = RCC_PERIPHCLK_ADC;".into());
                lines.push(format!(
                    "  periph.AdcClockSelection = RCC_ADCPCLK2_DIV{div};"
                ));
                lines.push(
                    "  if (HAL_RCCEx_PeriphCLKConfig(&periph) != HAL_OK) Error_Handler();".into(),
                );
            }
            lines.push("}".into());
        }
    }
    /// MX_GPIO_Init: the pins, the remaps of the F1 and the interrupt lines.
    fn gpio_config(&self, lines: &mut Vec<String>) -> Result<(), String> {
        if self.gpio_init {
            lines.push(String::new());
            lines.push("static void MX_GPIO_Init(void) {".into());
            if !self.pins.is_empty() || !self.dcmi_pins.is_empty() {
                lines.push("  GPIO_InitTypeDef GPIO_InitStruct = {0};".into());
            }
            let mut ports: Vec<String> = Vec::new();
            for (pin, _) in self.pins.iter().chain(self.dcmi_pins.iter()) {
                let p = port(pin);
                if !ports.contains(&p) {
                    ports.push(p);
                }
            }
            for p in &ports {
                lines.push(format!("  __HAL_RCC_GPIO{p}_CLK_ENABLE();"));
            }
            if self.f1 {
                // AFIO routes EXTI lines and remaps; PA15/PB3/PB4 are JTAG pins until JTAG is released (SWD stays on).
                let mut remaps: Vec<String> = Vec::new();
                for (id, options) in entries(self.family.get("remaps")) {
                    let prefix = format!("{id}_");
                    let mut assigned = Map::new();
                    for (pin, p) in &self.pins {
                        if let Some(signal) = function(p).strip_prefix(&prefix) {
                            assigned.insert(signal.to_string(), json!(pin));
                        }
                    }
                    let option = mcu::remap_for(&self.family_id, id, &Value::Object(assigned))?
                        .and_then(|index| options.get(index));
                    if let Some(name) = option.and_then(|o| o.get("macro")).filter(|m| js_truthy(m))
                    {
                        remaps.push(js_display(Some(name)));
                    }
                }
                let jtag_pins: Vec<&str> = self.family["jtagPins"]
                    .as_array()
                    .map(|list| list.iter().filter_map(Value::as_str).collect())
                    .unwrap_or_default();
                let jtag = self
                    .pins
                    .iter()
                    .any(|(pin, _)| jtag_pins.contains(&pin.as_str()));
                // PD0/PD1 are OSC_IN/OSC_OUT until PD01 remap (RM0008 9.3.2).
                if self
                    .pins
                    .iter()
                    .any(|(pin, _)| *pin == "PD0" || *pin == "PD1")
                {
                    remaps.push("__HAL_AFIO_REMAP_PD01_ENABLE".into());
                }
                if !remaps.is_empty()
                    || jtag
                    || self.pins.iter().any(|(_, p)| function(p) == "GPIO_EXTI")
                {
                    lines.push("  __HAL_RCC_AFIO_CLK_ENABLE();".into());
                }
                if jtag {
                    lines.push("  __HAL_AFIO_REMAP_SWJ_NOJTAG();".into());
                }
                for name in &remaps {
                    lines.push(format!("  {name}();"));
                }
            }
            for (pin, p) in &self.pins {
                let f = function(p);
                let (gpio, n) = (port(pin), number(pin));
                if f == "GPIO_Output" {
                    lines.push(format!(
                        "  HAL_GPIO_WritePin(GPIO{gpio}, GPIO_PIN_{n}, GPIO_PIN_{});",
                        if truthy(p.get("initial")) {
                            "SET"
                        } else {
                            "RESET"
                        }
                    ));
                }
                // The mode of the timer a TIMx_CHy function belongs to (F1: capture and encoder channels are inputs).
                let timer_mode = if self.f1 {
                    self.periph_of(f.split('_').next().unwrap_or(""))
                        .and_then(|t| t.get("mode"))
                        .and_then(Value::as_str)
                        .unwrap_or("")
                } else {
                    ""
                };
                let mode = gpio_mode(
                    &f,
                    text(p.get("outputType")),
                    &js_display(p.get("edge")),
                    timer_mode,
                    self.f1,
                );
                lines.push(format!("  GPIO_InitStruct.Pin = GPIO_PIN_{n};"));
                lines.push(format!("  GPIO_InitStruct.Mode = GPIO_MODE_{mode};"));
                lines.push(format!(
                    "  GPIO_InitStruct.Pull = GPIO_{};",
                    js_display(p.get("pull"))
                ));
                let speed = if self.legacy_gpio {
                    !self.minimal || mode == "OUTPUT_PP" || mode.starts_with("AF_")
                } else {
                    has_speed(&mode)
                };
                if speed {
                    let value = if self.legacy_gpio {
                        if self.f1 { "HIGH" } else { "VERY_HIGH" }.to_string()
                    } else {
                        or(p.get("speed"), default_speed(&f, self.f1))
                    };
                    lines.push(format!(
                        "  GPIO_InitStruct.Speed = GPIO_SPEED_FREQ_{value};"
                    ));
                }
                if mode.starts_with("AF_") && !self.f1 {
                    // USART<digit>_CK is a pin of that USART too.
                    let clock_pin = f.strip_suffix("_CK").filter(|id| {
                        id.strip_prefix("USART")
                            .is_some_and(|d| d.len() == 1 && d.as_bytes()[0].is_ascii_digit())
                    });
                    let serial = serial_function(&f).or(clock_pin);
                    let first = f.split('_').next().unwrap_or("");
                    let af = if let Some(serial) = serial {
                        format!("GPIO_AF{}_{serial}", serial_af(serial))
                    } else if let Some(af) = bus_af(&f, pin).filter(|af| *af != 0) {
                        format!("GPIO_AF{af}_{first}")
                    } else if f.starts_with("SDIO_") {
                        "GPIO_AF12_SDIO".into()
                    } else {
                        format!("GPIO_AF{}_{first}", timer_af(first))
                    };
                    lines.push(format!("  GPIO_InitStruct.Alternate = {af};"));
                }
                lines.push(format!("  HAL_GPIO_Init(GPIO{gpio}, &GPIO_InitStruct);"));
            }
            for (pin, _) in &self.dcmi_pins {
                lines.push(format!("  GPIO_InitStruct.Pin = GPIO_PIN_{};", number(pin)));
                lines.push("  GPIO_InitStruct.Mode = GPIO_MODE_AF_PP;".into());
                lines.push("  GPIO_InitStruct.Pull = GPIO_NOPULL;".into());
                lines.push("  GPIO_InitStruct.Speed = GPIO_SPEED_FREQ_LOW;".into());
                lines.push("  GPIO_InitStruct.Alternate = GPIO_AF13_DCMI;".into());
                lines.push(format!(
                    "  HAL_GPIO_Init(GPIO{}, &GPIO_InitStruct);",
                    port(pin)
                ));
            }
            for (irq, p) in &self.irqs {
                if mcu::is_dma_irq(irq) {
                    continue;
                }
                lines.push(format!(
                    "  HAL_NVIC_SetPriority({irq}, {}, {});",
                    js_display(p.get("priority")),
                    or(p.get("sub"), "0")
                ));
                lines.push(format!("  HAL_NVIC_EnableIRQ({irq});"));
            }
            lines.push("}".into());
        }
        Ok(())
    }
    fn dma_config(&self, lines: &mut Vec<String>) {
        let stream = |d: &Value| js_display(d.get("stream"));
        if !self.dma.is_empty() {
            lines.push(String::new());
            lines.push("static void MX_DMA_Init(void) {".into());
            let mut units: Vec<String> = Vec::new();
            for (_, d) in &self.dma {
                let unit: String = text(d.get("stream")).chars().take(4).collect();
                if !units.contains(&unit) {
                    units.push(unit);
                }
            }
            units.sort();
            for unit in &units {
                lines.push(format!("  __HAL_RCC_{unit}_CLK_ENABLE();"));
            }
            for (request, d) in &self.dma {
                if *request == "MEMTOMEM" {
                    lines.extend(dma_lines(&dma_handle(request), request, d, self.f1));
                }
            }
            for (_, d) in &self.dma {
                let irq = format!("{}_IRQn", stream(d));
                let line = self.nvic.and_then(|n| n.get(&irq));
                lines.push(format!(
                    "  HAL_NVIC_SetPriority({irq}, {}, {});",
                    or(line.and_then(|l| l.get("priority")), "0"),
                    or(line.and_then(|l| l.get("sub")), "0")
                ));
                lines.push(format!("  HAL_NVIC_EnableIRQ({irq});"));
            }
            lines.push("}".into());
        }
    }
}

/// The generated main.c. `minimal`: no example code in `main`, no callbacks. `legacy_gpio`: the pre-1.16 rule (one
/// fixed speed, also on inputs) that removing old Docs code has to match.
pub fn generate_main(config: &Value, minimal: bool, legacy_gpio: bool) -> Result<String, String> {
    let main = Main::new(config, minimal, legacy_gpio)?;
    let mut lines: Vec<String> = Vec::new();
    main.top(&mut lines)?;
    main.main_function(&mut lines)?;
    main.clock_config(&mut lines);
    main.gpio_config(&mut lines)?;
    main.dma_config(&mut lines);
    for (id, p) in &main.active {
        main.peripheral(id, p, &mut lines)?;
    }
    main.callbacks(&mut lines);
    Ok(lines.join("\n") + "\n")
}
