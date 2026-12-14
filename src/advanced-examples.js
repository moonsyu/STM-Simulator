import {exampleProject} from './project.js';
import {halExample as baseExample} from './hal-examples.js';
import {deviceExample} from './device-examples.js';
import {validateMcu,generateHal} from './mcu-config.js';
import {boardPin} from './pins.js';
import {EXAMPLE_TIMER_CLOCK_HZ} from './mcu-defaults.js';
// HAL interpreter examples for NVIC preemption, DMA, synchronous USART, camera, SD card, wire noise and CAN.
export const ADVANCED_EXAMPLES={dma_uart_echo:'HAL · DMA UART 에코 (ReceiveToIdle)',adc_dma_scan:'HAL · ADC DMA 2채널 스캔',nvic_preemption:'HAL · NVIC 선점 우선순위 데모',
 usart_sync_matrix:'HAL · USART 동기 모드 → MAX7219 시프트 레지스터',camera_tft:'HAL · 카메라 캡처 → TFT 표시 (DCMI DMA)',sd_logger:'HAL · SD 카드 데이터 로거 (FatFs)',noise_errors:'HAL · 통신 노이즈와 오류 처리',
 can_loopback:'HAL · CAN 루프백 (부품 없이 송수신)',can_node:'HAL · CAN 통신 (트랜시버 + 가상 노드)',can_dual:'HAL · CAN1 ⇄ CAN2 통신 (트랜시버 2개)'};
export const ADVANCED_GUIDES={
 dma_uart_echo:'USART2 PA2/PA3 115200 baud, RX DMA1 Stream5 순환 + IDLE 감지, TX DMA1 Stream6 · 실행 후 하단 직렬 모니터 탭(ST-LINK VCP → USART2)에 문자열을 입력해 보내면 같은 문자열이 오른쪽 수신 창에 돌아오고, 출력에 RX event·TX DMA done이 찍힘 · HAL_UARTEx_RxEventCallback',
 adc_dma_scan:'조이스틱 X→PA0(IN0), Y→PA1(IN1) · ADC1 스캔 2채널 연속 변환, DMA2 Stream0 순환 · HAL_ADC_ConvHalfCpltCallback/ConvCpltCallback으로 평균 계산',
 nvic_preemption:'PA5 LED, USER 버튼 PC13 EXTI(우선순위 0) · TIM2 주기 인터럽트(우선순위 3)의 긴 반복을 버튼 인터럽트가 중간에 선점 · SysTick 우선순위 확인',
 usart_sync_matrix:'USART1 동기: CK PA8(D7) → CLK, TX PA9(D8) → DIN, PB6 → LOAD · 5V/GND · LSB 우선 USART를 비트 반전해 MSB 우선 MAX7219에 전송, CPOL/CPHA/LastBit 실습',
 camera_tft:'OV2640: 3V3/GND, SCCB PB10/PC12(I2C2), RESET PC5, PWDN PC6, XCLK PA8(MCO), DCMI D0~D7 PA9/PA10/PC8/PC9/PC11/PB6/PB8/PB9 · VSYNC PB7 · HSYNC PA4 · PIXCLK PA6(데이터선은 Pinout에만 두고 회로에는 그리지 않음) · ST7735: PA5/PA7 SPI, PB13 CS, PB14 DC, PC7 RST · DCMI DMA 스냅샷(QQVGA RGB565) → SPI DMA로 화면 표시',
 sd_logger:'Micro SD 보드: 3V3/GND, PA5 CLK, PA7 CMD(MOSI), PA6 D0(MISO), PB6 D3(CS) · FatFs f_mount/f_open/f_printf/f_gets로 LOG.TXT 기록 · 카드 이미지는 프로젝트에 저장',
 can_loopback:'CAN1 Loopback 모드, 500 kbit/s(Prescaler 2 · BS1 13 · BS2 2) · 0.5초마다 ID 0x123을 보내면 자신의 FIFO 0으로 돌아와 수신 인터럽트(HAL_CAN_RxFifo0MsgPendingCallback)가 PA5 LED를 뒤집음 · 트랜시버 없이 동작',
 can_node:'CAN 트랜시버: 3V3/GND, CAN-TX ← PB9(CAN1_TX), CAN-RX → PB8(CAN1_RX) · CAN1 Normal 모드 500 kbit/s · 1초마다 ID 0x100을 보내고, 받은 프레임은 ID+1로 되돌려 보냄 · 하단 직렬 모니터의 대상을 "CAN 가상 노드"로 바꾸면 보드가 보낸 프레임이 보이고, 123 01 02 처럼 적어 보내면 보드가 받음',
 can_dual:'트랜시버 2개: 첫째 CAN-TX ← PB9 · CAN-RX → PB8 (CAN1), 둘째 CAN-TX ← PB13 · CAN-RX → PB12 (CAN2), CANH끼리·CANL끼리 연결 · CAN1이 0.5초마다 ID 0x101을 보내면 CAN2가 받아 ID 0x202로 답하고 CAN1이 그 답을 받음 · 필터 뱅크 0~13은 CAN1, 14~27은 CAN2',
 noise_errors:'project.simulation.noise 활성 · USART2 수신 오류(FE/PE/NE) HAL_UART_ErrorCallback, I²C 메모리(0x50) NACK 재시도 · 신호 분석기에서 깨진 비트 확인'};
const pin=(fn,extra={})=>({function:fn,pull:'NOPULL',edge:'FALLING',initial:0,label:'',...extra});
const section=(code,n,text)=>code.replace(new RegExp(`/\\* USER CODE BEGIN ${n} \\*/[\\s\\S]*?/\\* USER CODE END ${n} \\*/`),`/* USER CODE BEGIN ${n} */\n${text}\n    /* USER CODE END ${n} */`);
function finish(p,kind,{globals='',init='',loop='    HAL_Delay(10);',callbacks=''}){
 p.name=ADVANCED_EXAMPLES[kind];p.mcu=validateMcu(p.mcu);
 let code=generateHal(p.mcu,{minimal:true}).replace('int main(void) {',globals+'\nint main(void) {');code=section(section(code,2,init),3,loop);
 p.code='#include "main.h"\n#include <stdio.h>\n// '+ADVANCED_GUIDES[kind]+'\n'+code.replace('#include "main.h"\n','').replace('#include <stdio.h>\n','')+(callbacks?'\n'+callbacks+'\n':'');
 // printf goes to SWV ITM port 0 on the board and the firmware emulator, as in the generated examples.
 if(/\bprintf\(/.test(p.code)&&!/__io_putchar/.test(p.code))p.code+='\nint __io_putchar(int ch) {\n    ITM_SendChar(ch);\n    return ch;\n}\n';
 p.firmware={mode:'hal',files:[]};return p;
}
const TFT_HELPERS=`void transferByte(uint8_t data) {
  uint8_t bytes[1] = {data};
  HAL_SPI_Transmit(&hspi1, bytes, 1, 100);
}
void tftCommand(uint8_t command) {
  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_RESET);
  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_7, GPIO_PIN_RESET);
  transferByte(command);
  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_7, GPIO_PIN_SET);
}
void tftEnd(void) { HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_SET); }
void tftWindow(uint8_t width, uint8_t height) {
  tftCommand(0x2A); transferByte(0); transferByte(0); transferByte(0); transferByte(width - 1); tftEnd();
  tftCommand(0x2B); transferByte(0); transferByte(0); transferByte(0); transferByte(height - 1); tftEnd();
}`;
export function advancedExample(kind){
 if(!ADVANCED_EXAMPLES[kind])throw new Error('HAL 예제를 확인하세요.');
 if(kind==='dma_uart_echo'){
  const p=exampleProject();p.components=[];p.wires=[];p.simulation={stepMs:1,pwmWaveform:false};p.mcu.timerClockHz=EXAMPLE_TIMER_CLOCK_HZ;
  Object.assign(p.mcu,{pins:{PA2:pin('USART2_TX'),PA3:pin('USART2_RX')},peripherals:{USART2:{enabled:true,baud:115200}},nvic:{USART2_IRQn:{enabled:true,priority:1}},dma:{USART2_RX:{mode:'circular',priority:'high'},USART2_TX:{}}});
  return finish(p,kind,{globals:'uint8_t rxBuf[32];\nuint8_t txBuf[32];\nvolatile uint16_t lastPos = 0;\nvolatile uint32_t echoed = 0;',
   init:'  HAL_UARTEx_ReceiveToIdle_DMA(&huart2, rxBuf, 32);\n  __HAL_DMA_DISABLE_IT(&hdma_usart2_rx, DMA_IT_HT);\n  printf("DMA UART echo ready (USART2 115200)\\n");',
   loop:'    HAL_Delay(100);',
   callbacks:`void HAL_UARTEx_RxEventCallback(UART_HandleTypeDef *huart, uint16_t size) {
  uint16_t end = size % 32, n = 0;
  while (lastPos != end && n < 32) { txBuf[n++] = rxBuf[lastPos]; lastPos = (lastPos + 1) % 32; }
  if (n > 0 && HAL_UART_Transmit_DMA(&huart2, txBuf, n) == HAL_OK) echoed += n;
  printf("RX event: %u bytes (DMA counter=%lu)\\n", n, __HAL_DMA_GET_COUNTER(huart->hdmarx));
}
void HAL_UART_TxCpltCallback(UART_HandleTypeDef *huart) {
  printf("TX DMA done, total echoed=%lu\\n", echoed);
}`});
 }
 if(kind==='adc_dma_scan'){
  const p=deviceExample('joystick');p.mcu.timerClockHz=EXAMPLE_TIMER_CLOCK_HZ;p.mcu.peripherals={ADC1:{enabled:true}};p.mcu.dma={ADC1:{mode:'circular',priority:'high'}};p.mcu.nvic={};
  const out=finish(p,kind,{globals:'uint16_t adc[64];  /* X,Y,X,Y,... */\nvolatile uint32_t avgX = 0, avgY = 0, blocks = 0;\nvoid average(int from) {\n  uint32_t x = 0, y = 0;\n  for (int i = from; i < from + 32; i += 2) { x += adc[i]; y += adc[i + 1]; }\n  avgX = x / 16; avgY = y / 16;\n}',
   init:'  HAL_ADC_Start_DMA(&hadc1, (uint32_t*)adc, 64);\n  printf("ADC DMA scan: IN0(X), IN1(Y), 32 samples per channel\\n");',
   loop:'    HAL_Delay(500);\n    printf("X=%lu Y=%lu (DMA blocks=%lu)\\n", avgX, avgY, blocks);',
   callbacks:`void HAL_ADC_ConvHalfCpltCallback(ADC_HandleTypeDef *hadc) {
  average(0);   /* first half is stable while DMA fills the second half */
}
void HAL_ADC_ConvCpltCallback(ADC_HandleTypeDef *hadc) {
  average(32); blocks++;
}`});
  out.code=out.code.replace('hadc1.Init.ScanConvMode = DISABLE;','hadc1.Init.ScanConvMode = ENABLE;').replace('hadc1.Init.ContinuousConvMode = DISABLE;','hadc1.Init.ContinuousConvMode = ENABLE;').replace('hadc1.Init.NbrOfConversion = 1;','hadc1.Init.NbrOfConversion = 2;').replace('hadc1.Init.DMAContinuousRequests = DISABLE;','hadc1.Init.DMAContinuousRequests = ENABLE;').replace('hadc1.Init.ClockPrescaler = ADC_CLOCK_SYNC_PCLK_DIV4;','hadc1.Init.ClockPrescaler = ADC_CLOCK_SYNC_PCLK_DIV8;')
   .replace('  HAL_ADC_ConfigChannel(&hadc1, &sConfig);','  HAL_ADC_ConfigChannel(&hadc1, &sConfig);\n  sConfig.Channel = ADC_CHANNEL_1;\n  sConfig.Rank = 2;\n  HAL_ADC_ConfigChannel(&hadc1, &sConfig);');
  return out;
 }
 if(kind==='nvic_preemption'){
  const p=baseExample('exti');p.mcu.peripherals.TIM2={enabled:true,prescaler:8399,period:999};p.mcu.nvic={EXTI15_10_IRQn:{enabled:true,priority:0},TIM2_IRQn:{enabled:true,priority:3}};
  return finish(p,kind,{globals:'volatile uint32_t timerBusy = 0, preempted = 0, ticks = 0;',
   init:'  HAL_TIM_Base_Start_IT(&htim2);\n  printf("TIM2 priority 3, EXTI15_10 priority 0, SysTick priority %lu\\n", (uint32_t)TICK_INT_PRIORITY);',
   loop:'    HAL_Delay(50);',
   callbacks:`void HAL_TIM_PeriodElapsedCallback(TIM_HandleTypeDef *htim) {
  if (htim->Instance != TIM2) return;
  timerBusy = 1; ticks++;
  printf("TIM2 #%lu: long work start\\n", ticks);
  for (volatile uint32_t i = 0; i < 300000; i++) {
    if ((i & 0xFFFF) == 0) HAL_GPIO_TogglePin(GPIOA, GPIO_PIN_5);
  }
  timerBusy = 0;
  printf("TIM2 #%lu: long work end (preempted=%lu)\\n", ticks, preempted);
}
void HAL_GPIO_EXTI_Callback(uint16_t GPIO_Pin) {
  if (GPIO_Pin != GPIO_PIN_13) return;
  if (timerBusy) preempted++;
  printf("EXTI PC13: %s\\n", timerBusy ? "TIM2 callback preempted" : "idle");
}`});
 }
 if(kind==='usart_sync_matrix'){
  const p=deviceExample('matrix');p.wires.find(w=>w.to==='part:demo:p4').from=boardPin('PA8');p.wires.find(w=>w.to==='part:demo:p5').from=boardPin('PA9');p.mcu.timerClockHz=EXAMPLE_TIMER_CLOCK_HZ;
  p.mcu.pins={PA9:pin('USART1_TX'),PA10:pin('USART1_RX'),PA8:pin('USART1_CK'),PB6:pin('GPIO_Output',{initial:1})};p.mcu.peripherals={USART1:{enabled:true,baud:100000,mode:'synchronous',cpol:0,cpha:0,lastBit:1}};p.mcu.nvic={};
  return finish(p,kind,{globals:`uint32_t matrixFrame = 0;
uint8_t reverse8(uint8_t v) { uint8_t r = 0; for (int i = 0; i < 8; i++) { r = (r << 1) | (v & 1); v >>= 1; } return r; }
void matrixWrite(uint8_t reg, uint8_t value) {
  uint8_t frame[2] = {reverse8(reg), reverse8(value)};  /* USART: LSB first, MAX7219: MSB first */
  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_RESET);
  HAL_USART_Transmit(&husart1, frame, 2, 10);
  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_SET);   /* LOAD rising edge latches 16 bits */
}`,init:'  matrixWrite(12,1); matrixWrite(11,7); matrixWrite(10,4); matrixWrite(9,0);\n  printf("USART1 synchronous: CK=PA8 100 kHz, CPOL=0 CPHA=0 LastBit=1\\n");',
   loop:'    for (int row = 0; row < 8; row++) matrixWrite(row + 1, 0x81 | (1 << ((row + matrixFrame) % 8)));\n    matrixFrame = (matrixFrame + 1) % 8;\n    HAL_Delay(200);'});
 }
 if(kind==='camera_tft'){
  const p=baseExample('ref_ov2640_camera'),tft=deviceExample('tft');p.mcu.timerClockHz=EXAMPLE_TIMER_CLOCK_HZ;
  p.components[0].id='cam';p.wires.forEach(w=>{w.to=w.to.replace('part:demo:','part:cam:');w.id='c'+w.id;});p.wires.find(w=>w.to==='part:cam:p17').from=boardPin('PC5');
  const t=tft.components[0];t.id='tft';t.y=120;p.components.push(t);for(const w of tft.wires)p.wires.push({...w,id:'t'+w.id,to:w.to.replace('part:demo:','part:tft:')});
  // The DCMI of the STM32F446RE (LQFP64) has one place for most of its lines: D2 PC8, D3 PC9, D4 PC11, D5 PB6, D6 PB8, D7 PB9,
  // VSYNC PB7, HSYNC PA4, PIXCLK PA6 (D0 and D1 are on PA9 / PA10 here; PC6 / PC7 are the other choice). Everything else
  // stays off those pins: the SCCB is I2C2 (I2C1 has only PB6-PB9), the TFT's CS / DC are PB13 / PB14, SPI1 MISO is PB4
  // (pins on the same header as before, so the wires stay short).
  const move=(from,to)=>{for(const w of p.wires)if(w.from===boardPin(from))w.from=boardPin(to);};
  move('PB8','PB10');move('PB9','PC12');move('PB6','PB13');move('PB7','PB14');
  // The eleven DVP lines are set in the Pinout (as CubeMX needs them) and not drawn as wires: the camera model hands its
  // frame to the DCMI without them, as before.
  const DVP={p5:['PB7','DCMI_VSYNC'],p6:['PA4','DCMI_HSYNC'],p7:['PA6','DCMI_PIXCLK'],p9:['PB9','DCMI_D7'],p10:['PB8','DCMI_D6'],p11:['PB6','DCMI_D5'],p12:['PC11','DCMI_D4'],p13:['PC9','DCMI_D3'],p14:['PC8','DCMI_D2'],p15:['PA10','DCMI_D1'],p16:['PA9','DCMI_D0']};
  p.mcu.pins={PB10:pin('I2C2_SCL'),PC12:pin('I2C2_SDA'),PC5:pin('GPIO_Output'),PC6:pin('GPIO_Output'),PA8:pin('Reserved',{signal:'RCC_MCO_1'}),PA5:pin('SPI1_SCK'),PB4:pin('SPI1_MISO'),PA7:pin('SPI1_MOSI'),PB13:pin('GPIO_Output',{initial:1}),PB14:pin('GPIO_Output'),PC7:pin('GPIO_Output',{initial:1}),
   ...Object.fromEntries(Object.values(DVP).map(([name,signal])=>[name,pin('Reserved',{signal})]))};
  p.mcu.peripherals={I2C2:{enabled:true,clock:100000},SPI1:{enabled:true,clock:10500000},DCMI:{enabled:true}};p.mcu.dma={DCMI:{mode:'normal',priority:'high'},SPI1_TX:{}};p.mcu.nvic={DCMI_IRQn:{enabled:true,priority:2}};
  return finish(p,kind,{globals:`uint32_t frame[9600];  /* 160 x 120 RGB565 = 38400 bytes */
volatile uint8_t frameReady = 0, sending = 0;
volatile uint32_t frames = 0, shown = 0;
${TFT_HELPERS.replaceAll('GPIOB, GPIO_PIN_6','GPIOB, GPIO_PIN_13').replaceAll('GPIOB, GPIO_PIN_7','GPIOB, GPIO_PIN_14')}
void sccb(uint8_t reg, uint8_t value) {
  uint8_t v[1] = {value};
  if (HAL_I2C_Mem_Write(&hi2c2, 0x30 << 1, reg, I2C_MEMADD_SIZE_8BIT, v, 1, 100) != HAL_OK) printf("SCCB 0x%02x failed\\n", reg);
}`,init:`  HAL_GPIO_WritePin(GPIOC, GPIO_PIN_7, GPIO_PIN_RESET); HAL_Delay(1); HAL_GPIO_WritePin(GPIOC, GPIO_PIN_7, GPIO_PIN_SET); HAL_Delay(120);
  tftCommand(0x11); tftEnd(); HAL_Delay(120);
  tftCommand(0x3A); transferByte(0x55); tftEnd();
  tftCommand(0x36); transferByte(0x20); tftEnd();   /* MV: 160 x 128 landscape */
  tftCommand(0x29); tftEnd();
  HAL_RCC_MCOConfig(RCC_MCO1, RCC_MCO1SOURCE_HSI, RCC_MCODIV_1);  /* XCLK on PA8 */
  HAL_GPIO_WritePin(GPIOC, GPIO_PIN_6, GPIO_PIN_RESET);
  HAL_GPIO_WritePin(GPIOC, GPIO_PIN_5, GPIO_PIN_RESET); HAL_Delay(10);
  HAL_GPIO_WritePin(GPIOC, GPIO_PIN_5, GPIO_PIN_SET); HAL_Delay(20);
  sccb(0xFF, 0x00);   /* DSP bank */
  sccb(0xDA, 0x08);   /* IMAGE_MODE: RGB565 */
  sccb(0x5A, 160 / 4); sccb(0x5B, 120 / 4); sccb(0x5C, 0x00);  /* output 160 x 120 (QQVGA) */
  printf("OV2640: QQVGA RGB565, DCMI snapshot start\\n");
  HAL_DCMI_Start_DMA(&hdcmi, DCMI_MODE_SNAPSHOT, (uint32_t)frame, 9600);`,
   loop:`    if (frameReady && !sending) {
      frameReady = 0; sending = 1;
      tftWindow(160, 120);
      tftCommand(0x2C);
      HAL_SPI_Transmit_DMA(&hspi1, (uint8_t*)frame, 38400);
    }
    HAL_Delay(5);`,
   callbacks:`void HAL_DCMI_FrameEventCallback(DCMI_HandleTypeDef *hdcmi) {
  frames++; frameReady = 1;
}
void HAL_SPI_TxCpltCallback(SPI_HandleTypeDef *hspi) {
  tftEnd(); sending = 0; shown++;
  printf("frame %lu shown on TFT\\n", shown);
  HAL_DCMI_Start_DMA(&hdcmi, DCMI_MODE_SNAPSHOT, (uint32_t)frame, 9600);
}`});
 }
 if(kind==='sd_logger'){
  const p=baseExample('ref_sd_storage_board');p.mcu.timerClockHz=EXAMPLE_TIMER_CLOCK_HZ;p.mcu.peripherals.SPI1.clock=10500000;
  return finish(p,kind,{globals:'uint32_t samples = 0;\nchar line[64];',
   init:`  MX_FATFS_Init();
  FRESULT res = f_mount(&SDFatFS, SDPath, 1);
  if (res != FR_OK) printf("f_mount failed: %d\\n", res);
  DWORD freeClusters = 0; FATFS *fs;
  if (f_getfree(SDPath, &freeClusters, &fs) == FR_OK) printf("SD free: %lu KB\\n", freeClusters * fs->csize / 2);`,
   loop:`    if (f_open(&SDFile, "LOG.TXT", FA_OPEN_APPEND | FA_WRITE) == FR_OK) {
      f_printf(&SDFile, "t=%lu sample=%lu\\n", HAL_GetTick(), samples++);
      f_close(&SDFile);
    }
    if (samples % 5 == 0 && f_open(&SDFile, "LOG.TXT", FA_READ) == FR_OK) {
      printf("LOG.TXT size=%lu\\n", f_size(&SDFile));
      if (f_gets(line, sizeof(line), &SDFile)) printf("first line: %s", line);
      f_close(&SDFile);
    }
    HAL_Delay(500);`});
 }

 // bxCAN (feature 65): 16 MHz PCLK1 / (2 x 16 tq) = 500 kbit/s. Every frame passes the filter (ID 0, mask 0) into FIFO 0.
 const CAN_TIMING={prescaler:2,bs1:13,bs2:2,sjw:1};
 const canFilter=(h,bank)=>'  filter.FilterBank = '+bank+';\n  filter.FilterMode = CAN_FILTERMODE_IDMASK;\n  filter.FilterScale = CAN_FILTERSCALE_32BIT;\n  filter.FilterIdHigh = 0x0000;      /* ID 0 with mask 0: every frame passes */\n  filter.FilterIdLow = 0x0000;\n  filter.FilterMaskIdHigh = 0x0000;\n  filter.FilterMaskIdLow = 0x0000;\n  filter.FilterFIFOAssignment = CAN_RX_FIFO0;\n  filter.FilterActivation = ENABLE;\n  filter.SlaveStartFilterBank = 14;  /* banks 0-13: CAN1, 14-27: CAN2 */\n  HAL_CAN_ConfigFilter(&'+h+', &filter);\n  HAL_CAN_Start(&'+h+');\n  HAL_CAN_ActivateNotification(&'+h+', CAN_IT_RX_FIFO0_MSG_PENDING);\n';
 if(kind==='can_loopback'){
  // (HSI 16 MHz without the PLL, as the other CAN examples: PCLK1 16 MHz gives 500 kbit/s with these numbers.)
  const p=baseExample('blink');p.mcu.timerClockHz=16000000;delete p.mcu.clock;p.mcu.pins.PB8=pin('CAN1_RX');p.mcu.pins.PB9=pin('CAN1_TX');p.mcu.peripherals.CAN1={enabled:true,mode:'LOOPBACK',...CAN_TIMING};p.mcu.nvic={CAN1_RX0_IRQn:{enabled:true,priority:1}};
  return finish(p,kind,{globals:'CAN_TxHeaderTypeDef txHeader;\nCAN_RxHeaderTypeDef rxHeader;\nuint8_t txData[8], rxData[8];\nuint32_t txMailbox;\nvolatile uint32_t received = 0;',
   init:'  CAN_FilterTypeDef filter = {0};\n'+canFilter('hcan1',0)+'  txHeader.StdId = 0x123;\n  txHeader.IDE = CAN_ID_STD;\n  txHeader.RTR = CAN_RTR_DATA;\n  txHeader.DLC = 2;\n  printf("CAN1 loopback, 500 kbit/s\\n");',
   loop:'    txData[0]++;\n    txData[1] = 0xA5;\n    if (HAL_CAN_AddTxMessage(&hcan1, &txHeader, txData, &txMailbox) != HAL_OK) printf("TX error 0x%lX\\n", HAL_CAN_GetError(&hcan1));\n    HAL_Delay(500);',
   callbacks:'void HAL_CAN_RxFifo0MsgPendingCallback(CAN_HandleTypeDef *hcan) {\n  if (HAL_CAN_GetRxMessage(hcan, CAN_RX_FIFO0, &rxHeader, rxData) != HAL_OK) return;\n  received++;\n  HAL_GPIO_TogglePin(GPIOA, GPIO_PIN_5);\n  printf("RX id=0x%03lX dlc=%lu data=%02X %02X (#%lu)\\n", rxHeader.StdId, rxHeader.DLC, rxData[0], rxData[1], received);\n}'});
 }
 if(kind==='can_node'){
  const p=baseExample('ref_can_transceiver_6');p.mcu.peripherals={CAN1:{enabled:true,mode:'NORMAL',...CAN_TIMING}};p.mcu.nvic={CAN1_RX0_IRQn:{enabled:true,priority:1}};
  return finish(p,kind,{globals:'CAN_TxHeaderTypeDef txHeader;\nCAN_RxHeaderTypeDef rxHeader;\nuint8_t txData[8], rxData[8];\nuint32_t txMailbox, beats = 0;\nvolatile uint32_t received = 0;',
   init:'  CAN_FilterTypeDef filter = {0};\n'+canFilter('hcan1',0)+'  printf("CAN1 normal mode, 500 kbit/s. Serial monitor target: CAN virtual node\\n");',
   loop:'    txHeader.StdId = 0x100;\n    txHeader.IDE = CAN_ID_STD;\n    txHeader.RTR = CAN_RTR_DATA;\n    txHeader.DLC = 1;\n    txData[0] = (uint8_t)beats++;\n    if (HAL_CAN_AddTxMessage(&hcan1, &txHeader, txData, &txMailbox) != HAL_OK) printf("TX error 0x%lX\\n", HAL_CAN_GetError(&hcan1));\n    HAL_Delay(50);\n    if (HAL_CAN_GetError(&hcan1) & HAL_CAN_ERROR_ACK) printf("no ACK: check the transceiver wiring\\n");\n    HAL_Delay(950);',
   callbacks:'/* A frame from the bus: print it and send it back with ID + 1. */\nvoid HAL_CAN_RxFifo0MsgPendingCallback(CAN_HandleTypeDef *hcan) {\n  CAN_TxHeaderTypeDef reply = {0};\n  uint32_t mailbox;\n  if (HAL_CAN_GetRxMessage(hcan, CAN_RX_FIFO0, &rxHeader, rxData) != HAL_OK) return;\n  received++;\n  printf("RX id=0x%lX dlc=%lu first=%02X (#%lu)\\n", rxHeader.IDE == CAN_ID_EXT ? rxHeader.ExtId : rxHeader.StdId, rxHeader.DLC, rxData[0], received);\n  if (rxHeader.RTR == CAN_RTR_REMOTE) return;\n  reply.IDE = rxHeader.IDE;\n  reply.StdId = (rxHeader.StdId + 1) & 0x7FF;\n  reply.ExtId = (rxHeader.ExtId + 1) & 0x1FFFFFFF;\n  reply.RTR = CAN_RTR_DATA;\n  reply.DLC = rxHeader.DLC;\n  HAL_CAN_AddTxMessage(hcan, &reply, rxData, &mailbox);\n}'});
 }
 if(kind==='can_dual'){
  const p=baseExample('ref_can_transceiver_6'),first=p.components.find(c=>c.id==='demo'),second={...structuredClone(first),id:'demo2',name:'CAN 트랜시버 보드 2',x:first.x+150};
  delete second.attachments;p.components.push(second);
  const wire=(from,to,color='#23a68a')=>p.wires.push({id:'w'+(p.wires.length+1),from,to,color});
  wire(boardPin('3V3'),'part:demo2:p1');wire(boardPin('GND'),'part:demo2:p2','#4e647b');wire(boardPin('PB13'),'part:demo2:p3');wire(boardPin('PB12'),'part:demo2:p4');
  wire('part:demo:p5','part:demo2:p5','#e0a020');wire('part:demo:p6','part:demo2:p6','#3b82c4');
  p.mcu.pins.PB12=pin('CAN2_RX');p.mcu.pins.PB13=pin('CAN2_TX');
  p.mcu.peripherals={CAN1:{enabled:true,mode:'NORMAL',...CAN_TIMING},CAN2:{enabled:true,mode:'NORMAL',...CAN_TIMING}};p.mcu.nvic={CAN1_RX0_IRQn:{enabled:true,priority:1},CAN2_RX0_IRQn:{enabled:true,priority:1}};
  return finish(p,kind,{globals:'CAN_TxHeaderTypeDef txHeader;\nuint8_t txData[8];\nuint32_t txMailbox;\nvolatile uint32_t requests = 0, replies = 0;',
   init:'  CAN_FilterTypeDef filter = {0};\n'+canFilter('hcan1',0)+canFilter('hcan2',14)+'  txHeader.StdId = 0x101;\n  txHeader.IDE = CAN_ID_STD;\n  txHeader.RTR = CAN_RTR_DATA;\n  txHeader.DLC = 1;\n  printf("CAN1 <-> CAN2 on one bus, 500 kbit/s\\n");',
   loop:'    txData[0]++;\n    if (HAL_CAN_AddTxMessage(&hcan1, &txHeader, txData, &txMailbox) != HAL_OK) printf("CAN1 TX error 0x%lX\\n", HAL_CAN_GetError(&hcan1));\n    HAL_Delay(500);',
   callbacks:'/* CAN2 answers what CAN1 sent (data + 1, ID 0x202); CAN1 prints the answer. */\nvoid HAL_CAN_RxFifo0MsgPendingCallback(CAN_HandleTypeDef *hcan) {\n  CAN_RxHeaderTypeDef rx = {0};\n  uint8_t data[8] = {0};\n  if (HAL_CAN_GetRxMessage(hcan, CAN_RX_FIFO0, &rx, data) != HAL_OK) return;\n  if (hcan->Instance == CAN2) {\n    CAN_TxHeaderTypeDef reply = {0};\n    uint32_t mailbox;\n    requests++;\n    printf("CAN2 RX id=0x%03lX data=%02X\\n", rx.StdId, data[0]);\n    reply.StdId = 0x202;\n    reply.IDE = CAN_ID_STD;\n    reply.RTR = CAN_RTR_DATA;\n    reply.DLC = 1;\n    data[0]++;\n    HAL_CAN_AddTxMessage(hcan, &reply, data, &mailbox);\n  } else {\n    replies++;\n    printf("CAN1 RX id=0x%03lX data=%02X (requests=%lu replies=%lu)\\n", rx.StdId, data[0], requests, replies);\n  }\n}'});
 }
 if(kind==='noise_errors'){
  const p=baseExample('i2c');p.mcu.pins.PA2=pin('USART2_TX');p.mcu.pins.PA3=pin('USART2_RX');p.mcu.peripherals.USART2={enabled:true,baud:9600};p.mcu.nvic={USART2_IRQn:{enabled:true,priority:1}};
  p.simulation={...(p.simulation||{stepMs:1,pwmWaveform:false}),noise:{enabled:true,bitErrorRate:.003,glitchRate:.01,jitterNs:200}};
  return finish(p,kind,{globals:'uint8_t rx[1];\nvolatile uint32_t uartErrors = 0, i2cRetries = 0, i2cOk = 0;',
   init:'  HAL_UART_Receive_IT(&huart2, rx, 1);\n  printf("noise: BER=0.003 glitch=0.01 jitter=200 ns\\n");',
   loop:`    uint8_t tx[4] = {0x11, 0x22, 0x33, 0x44}, back[4] = {0};
    int tries = 0;
    while (tries < 3) {
      tries++;
      if (HAL_I2C_Mem_Write(&hi2c1, 0x50 << 1, 0x00, I2C_MEMADD_SIZE_8BIT, tx, 4, 100) == HAL_OK &&
          HAL_I2C_Mem_Read(&hi2c1, 0x50 << 1, 0x00, I2C_MEMADD_SIZE_8BIT, back, 4, 100) == HAL_OK &&
          back[0] == 0x11 && back[3] == 0x44) { i2cOk++; break; }
      i2cRetries++;
    }
    printf("I2C ok=%lu retries=%lu, UART errors=%lu\\n", i2cOk, i2cRetries, uartErrors);
    HAL_Delay(500);`,
   callbacks:`void HAL_UART_RxCpltCallback(UART_HandleTypeDef *huart) {
  HAL_UART_Transmit_IT(huart, rx, 1);
  HAL_UART_Receive_IT(huart, rx, 1);
}
void HAL_UART_ErrorCallback(UART_HandleTypeDef *huart) {
  uartErrors++;
  printf("UART error:%s%s%s%s\\n", (huart->ErrorCode & HAL_UART_ERROR_FE) ? " FE" : "", (huart->ErrorCode & HAL_UART_ERROR_PE) ? " PE" : "",
         (huart->ErrorCode & HAL_UART_ERROR_NE) ? " NE" : "", (huart->ErrorCode & HAL_UART_ERROR_ORE) ? " ORE" : "");
}`});
 }
}
