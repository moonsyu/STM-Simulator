//! The interrupt handlers and callbacks at the end of main.c.

use super::*;

impl Main<'_> {
    /// The interrupt handlers, the callbacks, printf / scanf and Error_Handler.
    pub(super) fn callbacks(&self, lines: &mut Vec<String>) {
        let (serials, timers) = (self.serials(), self.timers());
        let mut block = |items: &[&str]| {
            lines.push(String::new());
            lines.extend(items.iter().map(|s| s.to_string()));
        };
        if !self.minimal {
            // Interrupt handlers (CubeMX writes them into stm32xxxx_it.c): enabling USART2 with its NVIC line gives
            // USART2_IRQHandler here.
            for h in irq_handlers(self.config) {
                if truthy(h.get("shown")) && truthy(h.get("body")) {
                    let text = handler_text(&h);
                    block(&text.iter().map(String::as_str).collect::<Vec<_>>());
                }
            }
            if self.pins.iter().any(|(_, p)| function(p) == "GPIO_EXTI") {
                block(&[
                    "void HAL_GPIO_EXTI_Callback(uint16_t GPIO_Pin) {",
                    "  UNUSED(GPIO_Pin);",
                    "  /* USER CODE BEGIN EXTI_Callback */",
                    "  /* 핀 번호에 따라 인터럽트 처리를 작성하세요. */",
                    "  /* USER CODE END EXTI_Callback */",
                    "}",
                ]);
            }
            if !serials.is_empty() {
                block(&[
                    "void HAL_UART_RxCpltCallback(UART_HandleTypeDef *huart) {",
                    "  UNUSED(huart);",
                    "  /* USER CODE BEGIN UART_RxCplt */",
                    "  /* HAL_UART_Receive_IT() 수신 완료 */",
                    "  /* USER CODE END UART_RxCplt */",
                    "}",
                ]);
            }
            // A CAN instance with its RX0 line on: the callback of a frame waiting in FIFO 0.
            if self.active.iter().any(|(id, _)| {
                is_can(id)
                    && canconfig::can_irqs(&self.family_id, id)
                        .get(1)
                        .is_some_and(|irq| self.nvic_on(irq))
            }) {
                block(&[
                    "void HAL_CAN_RxFifo0MsgPendingCallback(CAN_HandleTypeDef *hcan) {",
                    "  UNUSED(hcan);",
                    "  /* USER CODE BEGIN CAN_RxFifo0MsgPending */",
                    "  /* FIFO 0에 프레임이 있음: HAL_CAN_GetRxMessage(hcan, CAN_RX_FIFO0, &header, data)로 읽으세요. */",
                    "  /* USER CODE END CAN_RxFifo0MsgPending */",
                    "}",
                ]);
            }
            if !timers.is_empty() {
                block(&[
                    "void HAL_TIM_PeriodElapsedCallback(TIM_HandleTypeDef *htim) {",
                    "  UNUSED(htim);",
                    "  /* USER CODE BEGIN TIM_PeriodElapsed */",
                    "  /* 타이머 주기 인터럽트 */",
                    "  /* USER CODE END TIM_PeriodElapsed */",
                    "}",
                ]);
            }
            if timers.iter().any(|(id, p)| {
                p.get("mode") == Some(&json!("oc")) && self.nvic_on(&timer_cc_irq(id, self.f1))
            }) {
                block(&[
                    "void HAL_TIM_OC_DelayElapsedCallback(TIM_HandleTypeDef *htim) {",
                    "  UNUSED(htim);",
                    "  /* USER CODE BEGIN TIM_OC_DelayElapsed */",
                    "  /* 출력 비교 일치(CCR) 인터럽트 */",
                    "  /* USER CODE END TIM_OC_DelayElapsed */",
                    "}",
                ]);
            }
            // WWDG early wakeup (counter 0x40): the example refreshes there, one count before the reset.
            let wwdg = self.periph_of("WWDG");
            if truthy(wwdg.and_then(|w| w.get("enabled")))
                && truthy(wwdg.and_then(|w| w.get("ewi")))
                && self.nvic_on("WWDG_IRQn")
            {
                block(&["void HAL_WWDG_EarlyWakeupCallback(WWDG_HandleTypeDef *hwwdg) {", "  /* USER CODE BEGIN WWDG_EarlyWakeup */", "  HAL_WWDG_Refresh(hwwdg); /* 카운터 0x40: 지금 갱신하지 않으면 다음 카운트에 리셋 */", "  /* USER CODE END WWDG_EarlyWakeup */", "}"]);
            }
            let rtc = self.periph_of("RTC").filter(|r| truthy(r.get("enabled")));
            if truthy(rtc.and_then(|r| r.get("alarm"))) && self.nvic_on("RTC_Alarm_IRQn") {
                block(&[
                    "void HAL_RTC_AlarmAEventCallback(RTC_HandleTypeDef *hrtc) {",
                    "  UNUSED(hrtc);",
                    "  /* USER CODE BEGIN RTC_AlarmA */",
                    "  /* 알람 A 시각이 됨 (HAL_RTC_GetTime으로 시각 읽기) */",
                    "  /* USER CODE END RTC_AlarmA */",
                    "}",
                ]);
            }
            if truthy(rtc.and_then(|r| r.get("wakeUp"))) && self.nvic_on("RTC_WKUP_IRQn") {
                block(&[
                    "void HAL_RTCEx_WakeUpTimerEventCallback(RTC_HandleTypeDef *hrtc) {",
                    "  UNUSED(hrtc);",
                    "  /* USER CODE BEGIN RTC_WakeUp */",
                    "  /* WakeUp 타이머 주기 인터럽트 */",
                    "  /* USER CODE END RTC_WakeUp */",
                    "}",
                ]);
            }
            if timers
                .iter()
                .any(|(_, p)| p.get("mode") == Some(&json!("capture")))
            {
                block(&[
                    "void HAL_TIM_IC_CaptureCallback(TIM_HandleTypeDef *htim) {",
                    "  UNUSED(htim);",
                    "  /* USER CODE BEGIN TIM_IC_Capture */",
                    "  /* Read HAL_TIM_ReadCapturedValue(htim, TIM_CHANNEL_1). */",
                    "  /* USER CODE END TIM_IC_Capture */",
                    "}",
                ]);
            }
            // printf / scanf: with USART2 (the ST-LINK virtual COM port) enabled, newlib's _write / _read use it, as in the
            // lecture code; without it printf goes to SWV ITM port 0.
            if stdio_uart(self.config) {
                block(&[
                    "int _write(int file, char *ptr, int len) {",
                    "  UNUSED(file);",
                    "  HAL_UART_Transmit(&huart2, (uint8_t *)ptr, len, HAL_MAX_DELAY);",
                    "  return len;",
                    "}",
                ]);
                if or(
                    get(self.config, &["peripherals", "USART2", "direction"]),
                    "TX_RX",
                ) == "TX_RX"
                {
                    block(&["int _read(int file, char *ptr, int len) {", "  UNUSED(file);", "  UNUSED(len);", "  /* One character at a time, echoed back so the terminal shows what is typed. */", "  if (HAL_UART_Receive(&huart2, (uint8_t *)ptr, 1, HAL_MAX_DELAY) != HAL_OK) return 0;", "  HAL_UART_Transmit(&huart2, (uint8_t *)ptr, 1, HAL_MAX_DELAY);", "  return 1;", "}"]);
                }
            } else {
                block(&[
                    "int __io_putchar(int ch) {",
                    "  ITM_SendChar(ch);",
                    "  return ch;",
                    "}",
                ]);
            }
        }
        block(&[
            "/* USER CODE BEGIN 4 */",
            "/* USER CODE END 4 */",
            "",
            "void Error_Handler(void) {",
            "  __disable_irq();",
            "  while (1) { }",
            "}",
        ]);
    }
}
