//! The MX_…_Init functions of the peripherals.

use super::*;

impl Main<'_> {
    /// The MX_…_Init function of one peripheral.
    pub(super) fn peripheral(
        &self,
        id: &str,
        p: &Value,
        lines: &mut Vec<String>,
    ) -> Result<(), String> {
        let (kind, name) = self.handle(id)?;
        // RTC: clock source, prescalers, calendar, alarm and wakeup; it has no __HAL_RCC_RTC_CLK_ENABLE.
        if id == "RTC" {
            lines.push(String::new());
            lines.push("static void MX_RTC_Init(void) {".into());
            lines.extend(mcu::rtc_init_lines(self.config));
            lines.push("}".into());
            return Ok(());
        }
        // IWDG runs on the LSI (HAL_IWDG_Init starts it): no __HAL_RCC_IWDG_CLK_ENABLE.
        if id == "IWDG" {
            lines.push(String::new());
            lines.push("static void MX_IWDG_Init(void) {".into());
            lines.extend(mcu::iwdg_init_lines(p));
            lines.push("}".into());
            return Ok(());
        }
        lines.push(String::new());
        lines.push(format!("static void {}(void) {{", self.init_name(id)));
        // CAN2 works through CAN1's filter banks: CAN1's clock is on too (CubeMX's HAL_CAN_MspInit).
        if id == "CAN2" {
            lines.push("  __HAL_RCC_CAN1_CLK_ENABLE();".into());
        }
        lines.push(format!("  __HAL_RCC_{id}_CLK_ENABLE();"));
        lines.push(format!("  {name}.Instance = {id};"));
        if is_can(id) {
            lines.extend(canconfig::init_lines(&self.family_id, id, p));
            lines.push("}".into());
            return Ok(());
        }
        if id == "WWDG" {
            lines.extend(mcu::wwdg_init_lines(p));
            lines.push("}".into());
            return Ok(());
        }
        if id == "DAC" {
            lines.extend(mcu::dac_init_lines(self.config));
            self.link_dma(id, &name, lines);
            lines.push("}".into());
            return Ok(());
        }
        self.bus_settings(id, p, &name, lines);
        self.adc_and_timer_settings(id, p, &name, lines);
        let g = |key: &str| p.get(key);
        let on = |key: &str| truthy(p.get(key));
        let mode = text(g("mode"));
        if is_timer(id) && mode == "encoder" {
            lines.push("  TIM_Encoder_InitTypeDef encoder = {0};".into());
            lines.push("  encoder.EncoderMode = TIM_ENCODERMODE_TI12;".into());
            for n in [1, 2] {
                lines.push(format!("  encoder.IC{n}Polarity = TIM_ICPOLARITY_RISING;"));
                lines.push(format!(
                    "  encoder.IC{n}Selection = TIM_ICSELECTION_DIRECTTI;"
                ));
                lines.push(format!("  encoder.IC{n}Prescaler = TIM_ICPSC_DIV1;"));
                lines.push(format!("  encoder.IC{n}Filter = 0;"));
            }
            lines.push(format!("  HAL_TIM_Encoder_Init(&{name}, &encoder);"));
        } else if id == "SDIO" {
            lines.push(
                "  /* HAL_SD_Init(&hsd) is called by FatFs BSP_SD_Init() or user code. */".into(),
            );
        } else {
            let suffix = if !is_timer(id) {
                ""
            } else {
                match mode {
                    "pwm" => "_PWM",
                    "oc" => "_OC",
                    "capture" => "_IC",
                    _ => "_Base",
                }
            };
            lines.push(format!("  HAL_{kind}{suffix}_Init(&{name});"));
        }
        // One Pulse Mode: CubeMX calls HAL_TIM_OnePulse_Init after the base / channel init.
        if is_timer(id) && on("onePulse") {
            lines.push(format!(
                "  if (HAL_TIM_OnePulse_Init(&{name}, TIM_OPMODE_SINGLE) != HAL_OK) Error_Handler();"
            ));
        }
        // TRGO Parameters of a basic timer (CubeMX always writes them): the trigger output a DAC or ADC conversion can
        // start on.
        if is_basic_timer(id) || on("trgo") {
            lines.push("  TIM_MasterConfigTypeDef sMasterConfig = {0};".into());
            lines.push(format!(
                "  sMasterConfig.MasterOutputTrigger = TIM_TRGO_{};",
                or(g("trgo"), "RESET")
            ));
            lines.push("  sMasterConfig.MasterSlaveMode = TIM_MASTERSLAVEMODE_DISABLE;".into());
            lines.push(format!(
                "  HAL_TIMEx_MasterConfigSynchronization(&{name}, &sMasterConfig);"
            ));
        }
        if id == "ADC1" {
            self.adc_channels(lines);
        }
        if is_timer(id) {
            self.timer_channels(id, p, &name, lines);
        }
        self.link_dma(id, &name, lines);
        lines.push("}".into());
        Ok(())
    }
    /// The DMA streams of a peripheral, linked to its handle.
    fn link_dma(&self, id: &str, name: &str, lines: &mut Vec<String>) {
        for (request, d) in &self.dma {
            if dma_owner(request).as_deref() == Some(id) {
                let h = dma_handle(request);
                lines.extend(dma_lines(&h, request, d, self.f1));
                lines.push(format!(
                    "  __HAL_LINKDMA(&{name}, {}, {h});",
                    dma_link(request)
                ));
            }
        }
    }
    /// The `Init` fields of USART, SDIO, DCMI, I2C and SPI.
    fn bus_settings(&self, id: &str, p: &Value, name: &str, lines: &mut Vec<String>) {
        let g = |key: &str| p.get(key);
        let on = |key: &str| truthy(p.get(key));
        let mut set =
            |key: &str, value: String| lines.push(format!("  {name}.Init.{key} = {value};"));
        if is_serial(id) && !self.sync(id) {
            set("BaudRate", js_display(g("baud")));
            set(
                "WordLength",
                format!("UART_WORDLENGTH_{}B", or(g("wordLength"), "8")),
            );
            set(
                "StopBits",
                format!("UART_STOPBITS_{}", or(g("stopBits"), "1")),
            );
            set("Parity", format!("UART_PARITY_{}", or(g("parity"), "NONE")));
            set("Mode", format!("UART_MODE_{}", or(g("direction"), "TX_RX")));
            set("HwFlowCtl", "UART_HWCONTROL_NONE".into());
            set(
                "OverSampling",
                format!("UART_OVERSAMPLING_{}", or(g("overSampling"), "16")),
            );
        }
        if self.sync(id) {
            set("BaudRate", js_display(g("baud")));
            set("WordLength", "USART_WORDLENGTH_8B".into());
            set("StopBits", "USART_STOPBITS_1".into());
            set("Parity", "USART_PARITY_NONE".into());
            set("Mode", "USART_MODE_TX_RX".into());
            set(
                "CLKPolarity",
                if on("cpol") {
                    "USART_POLARITY_HIGH"
                } else {
                    "USART_POLARITY_LOW"
                }
                .into(),
            );
            set(
                "CLKPhase",
                if on("cpha") {
                    "USART_PHASE_2EDGE"
                } else {
                    "USART_PHASE_1EDGE"
                }
                .into(),
            );
            set(
                "CLKLastBit",
                if on("lastBit") {
                    "USART_LASTBIT_ENABLE"
                } else {
                    "USART_LASTBIT_DISABLE"
                }
                .into(),
            );
        }
        if id == "SDIO" {
            for (key, value) in [
                ("ClockEdge", "SDIO_CLOCK_EDGE_RISING"),
                ("ClockBypass", "SDIO_CLOCK_BYPASS_DISABLE"),
                ("ClockPowerSave", "SDIO_CLOCK_POWER_SAVE_DISABLE"),
                ("BusWide", "SDIO_BUS_WIDE_1B"),
                ("HardwareFlowControl", "SDIO_HARDWARE_FLOW_CONTROL_DISABLE"),
                ("ClockDiv", "0"),
            ] {
                set(key, value.into());
            }
        }
        if id == "DCMI" {
            for (key, value) in [
                ("SynchroMode", "DCMI_SYNCHRO_HARDWARE"),
                ("PCKPolarity", "DCMI_PCKPOLARITY_RISING"),
                ("VSPolarity", "DCMI_VSPOLARITY_LOW"),
                ("HSPolarity", "DCMI_HSPOLARITY_LOW"),
                ("CaptureRate", "DCMI_CR_ALL_FRAME"),
                ("ExtendedDataMode", "DCMI_EXTEND_DATA_8B"),
                ("JPEGMode", "DCMI_JPEG_DISABLE"),
            ] {
                set(key, value.into());
            }
        }
        if is_i2c(id) {
            set("ClockSpeed", js_display(g("clock")));
            set(
                "DutyCycle",
                format!("I2C_DUTYCYCLE_{}", or(g("dutyCycle"), "2")),
            );
            set(
                "OwnAddress1",
                if on("ownAddress") {
                    // `(ownAddress << 1).toString(16).toUpperCase()`
                    let shifted = (num(g("ownAddress")).trunc() as i64 as i32).wrapping_shl(1);
                    if shifted < 0 {
                        format!("0x-{:X}", -(i64::from(shifted)))
                    } else {
                        format!("0x{shifted:X}")
                    }
                } else {
                    "0".into()
                },
            );
            set("AddressingMode", "I2C_ADDRESSINGMODE_7BIT".into());
            set("DualAddressMode", "I2C_DUALADDRESS_DISABLE".into());
            set("OwnAddress2", "0".into());
            set("GeneralCallMode", "I2C_GENERALCALL_DISABLE".into());
            set(
                "NoStretchMode",
                if on("noStretch") {
                    "I2C_NOSTRETCH_ENABLE"
                } else {
                    "I2C_NOSTRETCH_DISABLE"
                }
                .into(),
            );
        }
        if is_spi(id) {
            // The smallest power of two that brings the bus clock down to the SPI clock, 2 to 256.
            let ratio = (num(self.timer_clock) / num(g("clock"))).log2().ceil();
            let prescaler = if ratio.is_nan() {
                f64::NAN
            } else {
                2f64.powf(ratio.max(1.0)).min(256.0)
            };
            set("Mode", "SPI_MODE_MASTER".into());
            set("Direction", "SPI_DIRECTION_2LINES".into());
            set(
                "DataSize",
                format!("SPI_DATASIZE_{}BIT", or(g("dataSize"), "8")),
            );
            set(
                "CLKPolarity",
                format!("SPI_POLARITY_{}", or(g("cpol"), "LOW")),
            );
            set("CLKPhase", format!("SPI_PHASE_{}", or(g("cpha"), "1EDGE")));
            set("NSS", "SPI_NSS_SOFT".into());
            set(
                "BaudRatePrescaler",
                format!("SPI_BAUDRATEPRESCALER_{}", js_number(prescaler)),
            );
            set(
                "FirstBit",
                format!("SPI_FIRSTBIT_{}", or(g("firstBit"), "MSB")),
            );
            set("TIMode", "SPI_TIMODE_DISABLE".into());
            set("CRCCalculation", "SPI_CRCCALCULATION_DISABLE".into());
            set("CRCPolynomial", "10".into());
        }
    }
    /// The `Init` fields of the ADC and the timers.
    fn adc_and_timer_settings(&self, id: &str, p: &Value, name: &str, lines: &mut Vec<String>) {
        let conversions = match get(self.config, &["peripherals", "ADC1", "conversions"]) {
            Some(v) if !v.is_null() => v.clone(),
            _ => json!(1),
        };
        let scan = num(Some(&conversions)) > 1.0;
        let g = |key: &str| p.get(key);
        let on = |key: &str| truthy(p.get(key));
        let mut set =
            |key: &str, value: String| lines.push(format!("  {name}.Init.{key} = {value};"));
        let enable = |yes: bool| if yes { "ENABLE" } else { "DISABLE" }.to_string();
        let trigger = g("trigger").filter(|t| js_truthy(t));
        let trigger_text = trigger.map_or("ADC_SOFTWARE_START".to_string(), |t| {
            format!("ADC_EXTERNALTRIGCONV_{}", js_display(Some(t)))
        });
        if id == "ADC1" && self.f1 {
            set(
                "ScanConvMode",
                if scan {
                    "ADC_SCAN_ENABLE"
                } else {
                    "ADC_SCAN_DISABLE"
                }
                .into(),
            );
            set("ContinuousConvMode", enable(on("continuous")));
            set("DiscontinuousConvMode", "DISABLE".into());
            set("ExternalTrigConv", trigger_text.clone());
            set("DataAlign", "ADC_DATAALIGN_RIGHT".into());
            set("NbrOfConversion", js_display(Some(&conversions)));
        }
        if id == "ADC1" && !self.f1 {
            set(
                "ClockPrescaler",
                format!(
                    "ADC_CLOCK_SYNC_PCLK_DIV{}",
                    or(get(self.config, &["clock", "adcPrescaler"]), "4")
                ),
            );
            set("Resolution", "ADC_RESOLUTION_12B".into());
            set("ScanConvMode", enable(scan));
            set("ContinuousConvMode", enable(on("continuous")));
            set("DiscontinuousConvMode", "DISABLE".into());
            set(
                "ExternalTrigConvEdge",
                if trigger.is_some() {
                    "ADC_EXTERNALTRIGCONVEDGE_RISING"
                } else {
                    "ADC_EXTERNALTRIGCONVEDGE_NONE"
                }
                .into(),
            );
            set("ExternalTrigConv", trigger_text.clone());
            set("DataAlign", "ADC_DATAALIGN_RIGHT".into());
            set("NbrOfConversion", js_display(Some(&conversions)));
            set("DMAContinuousRequests", "DISABLE".into());
            set("EOCSelection", "ADC_EOC_SINGLE_CONV".into());
        }
        if is_timer(id) {
            set("Prescaler", js_display(g("prescaler")));
            set(
                "CounterMode",
                format!("TIM_COUNTERMODE_{}", or(g("counterMode"), "UP")),
            );
            set("Period", js_display(g("period")));
            if !is_basic_timer(id) {
                set("ClockDivision", "TIM_CLOCKDIVISION_DIV1".into());
            }
            if is_advanced_timer(id) {
                set("RepetitionCounter", or(g("repetition"), "0"));
            }
            set("AutoReloadPreload", "TIM_AUTORELOAD_PRELOAD_DISABLE".into());
        }
    }
    /// One HAL_ADC_ConfigChannel per rank of the regular group (Number Of Conversion), as CubeMX writes them.
    fn adc_channels(&self, lines: &mut Vec<String>) {
        lines.push("  ADC_ChannelConfTypeDef sConfig = {0};".into());
        let sampling = adc_sampling_macro(adc_sampling_of(self.config).as_ref());
        for (i, channel) in mcu::adc_ranks(self.config).iter().enumerate() {
            lines.push(format!(
                "  sConfig.Channel = ADC_CHANNEL_{};",
                js_display(Some(channel))
            ));
            lines.push(format!(
                "  sConfig.Rank = {};",
                if self.f1 {
                    format!("ADC_REGULAR_RANK_{}", i + 1)
                } else {
                    (i + 1).to_string()
                }
            ));
            lines.push(format!("  sConfig.SamplingTime = {sampling};"));
            lines.push("  HAL_ADC_ConfigChannel(&hadc1, &sConfig);".into());
        }
        if self.f1 {
            lines.push("  HAL_ADCEx_Calibration_Start(&hadc1);".into());
        }
    }
    /// The channels of a timer, and the break and dead time of an advanced one.
    fn timer_channels(&self, id: &str, p: &Value, name: &str, lines: &mut Vec<String>) {
        let g = |key: &str| p.get(key);
        let mode = text(g("mode"));
        if is_timer(id) && matches!(mode, "pwm" | "oc" | "capture") {
            let out = mode != "capture";
            let kind = match mode {
                "pwm" => "PWM",
                "oc" => "OC",
                _ => "IC",
            };
            let oc_default = if mode == "oc" { "TIMING" } else { "PWM1" };
            lines.push(format!(
                "  {} channel = {{0}};",
                if out {
                    "TIM_OC_InitTypeDef"
                } else {
                    "TIM_IC_InitTypeDef"
                }
            ));
            if out {
                lines.push(format!("  channel.OCMode = TIM_OCMODE_{oc_default};"));
                lines.push("  channel.OCPolarity = TIM_OCPOLARITY_HIGH;".into());
                lines.push(format!("  channel.Pulse = {};", js_display(g("pulse"))));
                lines.push("  channel.OCFastMode = TIM_OCFAST_DISABLE;".into());
                if is_advanced_timer(id) {
                    lines.push("  channel.OCNPolarity = TIM_OCNPOLARITY_HIGH;".into());
                    lines.push("  channel.OCIdleState = TIM_OCIDLESTATE_RESET;".into());
                    lines.push("  channel.OCNIdleState = TIM_OCNIDLESTATE_RESET;".into());
                }
            } else {
                lines.extend(
                    [
                        "  channel.ICPolarity = TIM_ICPOLARITY_RISING;",
                        "  channel.ICSelection = TIM_ICSELECTION_DIRECTTI;",
                        "  channel.ICPrescaler = TIM_ICPSC_DIV1;",
                        "  channel.ICFilter = 0;",
                    ]
                    .map(String::from),
                );
            }
            // Channels with their own Pulse / polarity / mode set the shared structure again before their
            // ConfigChannel.
            let channels = g("channels").filter(|c| js_truthy(c));
            let own =
                out && channels.is_some_and(|c| c.as_object().is_some_and(|map| !map.is_empty()));
            let mut numbers: Vec<char> = Vec::new();
            for (_, value) in &self.all_pins {
                let f = function(value);
                if let Some(n) = channel_of(&f, id, false).or_else(|| channel_of(&f, id, true)) {
                    if !numbers.contains(&n) {
                        numbers.push(n);
                    }
                }
            }
            numbers.sort_unstable();
            for n in numbers {
                if own {
                    let c = channels
                        .and_then(|c| c.get(format!("CH{n}")))
                        .filter(|c| js_truthy(c));
                    let of = |key: &str| c.and_then(|c| c.get(key));
                    lines.push(format!(
                        "  channel.OCMode = TIM_OCMODE_{};",
                        or(of("ocMode"), oc_default)
                    ));
                    lines.push(format!(
                        "  channel.OCPolarity = TIM_OCPOLARITY_{};",
                        or(of("polarity"), "HIGH")
                    ));
                    lines.push(format!(
                        "  channel.Pulse = {};",
                        match of("pulse") {
                            Some(v) if !v.is_null() => js_display(Some(v)),
                            _ => js_display(g("pulse")),
                        }
                    ));
                }
                lines.push(format!(
                    "  HAL_TIM_{kind}_ConfigChannel(&{name}, &channel, TIM_CHANNEL_{n});"
                ));
            }
        }
        // Break and dead time of an advanced timer's outputs (CubeMX writes it for PWM / output compare; break input
        // off).
        if is_advanced_timer(id) && matches!(mode, "pwm" | "oc") {
            lines.push("  TIM_BreakDeadTimeConfigTypeDef sBreakDeadTimeConfig = {0};".into());
            lines.push("  sBreakDeadTimeConfig.OffStateRunMode = TIM_OSSR_DISABLE;".into());
            lines.push("  sBreakDeadTimeConfig.OffStateIDLEMode = TIM_OSSI_DISABLE;".into());
            lines.push("  sBreakDeadTimeConfig.LockLevel = TIM_LOCKLEVEL_OFF;".into());
            lines.push(format!(
                "  sBreakDeadTimeConfig.DeadTime = {};",
                or(g("deadTime"), "0")
            ));
            lines.push("  sBreakDeadTimeConfig.BreakState = TIM_BREAK_DISABLE;".into());
            lines.push("  sBreakDeadTimeConfig.BreakPolarity = TIM_BREAKPOLARITY_HIGH;".into());
            lines.push(
                "  sBreakDeadTimeConfig.AutomaticOutput = TIM_AUTOMATICOUTPUT_DISABLE;".into(),
            );
            lines.push(format!(
                "  HAL_TIMEx_ConfigBreakDeadTime(&{name}, &sBreakDeadTimeConfig);"
            ));
        }
    }
}
