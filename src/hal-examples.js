import {CATALOG_EXAMPLES,CATALOG_GUIDES,catalogExample,physicalExample} from './catalog-examples.js';
import {arrangeExampleOnBreadboards} from './example-breadboard.js';
import {L298_EXAMPLES,L298_GUIDES,l298Example} from './l298n-example.js';
import {BASIC_EXAMPLES,BASIC_GUIDES,basicHalExample} from './basic-hal-examples.js';
import {TIMER_EXAMPLES,TIMER_GUIDES,timerExample} from './timer-examples.js';
import {BUZZER_EXAMPLES,BUZZER_GUIDES,passiveBuzzerExample} from './passive-buzzer-example.js';
import {DEVICE_EXAMPLES,DEVICE_GUIDES,deviceExample} from './device-examples.js';
import {exampleProject} from './project.js';
import {defaultMcu,validateMcu,generateHal,consoleUart} from './mcu-config.js';
import {compileHal} from './hal-source.js';
import {rustCall} from './rust-core.js';
import {activeBoard,setActiveBoard} from './pins.js';
import {peripheralFiles,halFiles} from './peripheral-files.js';
import {configureHalCircuit} from './hal-circuits.js';
import {EXAMPLE_TIMER_CLOCK_HZ} from './mcu-defaults.js';
import {expandC} from './c-format.js';
import {adoptOutsideCode,cFunctions} from './c-source-edit.js';
import {getBoard,projectBoard,DEFAULT_BOARD_ID} from './boards.js';
import {F1_FAMILY,portExampleToF1,portMcu} from './example-port.js';
import {ADVANCED_EXAMPLES,ADVANCED_GUIDES,advancedExample} from './advanced-examples.js';

export const HAL_EXAMPLES={...CATALOG_EXAMPLES,...BASIC_EXAMPLES,...L298_EXAMPLES,...BUZZER_EXAMPLES,...DEVICE_EXAMPLES,...TIMER_EXAMPLES,blink:'HAL · GPIO LED',button:'HAL · GPIO 버튼 입력',exti:'HAL · USER 버튼 EXTI',uart:'HAL · USART2 내장 터미널 (ST-LINK VCP)',uart_external:'HAL · 외부 UART 장치 배선 연습',timer:'HAL · TIM2 주기 인터럽트',adc:'HAL · ADC 입력',temperature:'HAL · TMP36 온도',samples:'HAL · ADC 배열 샘플링',i2c:'HAL · I²C 메모리',spi:'HAL · SPI 메모리',language:'HAL · 함수·배열·구조체',pwm:'HAL · TIM2 PWM',ultrasonic:'HAL · 초음파 거리 측정'};
export const HAL_GUIDES={...CATALOG_GUIDES,...BASIC_GUIDES,...L298_GUIDES,...BUZZER_GUIDES,...DEVICE_GUIDES,...TIMER_GUIDES,blink:'PA5 → 330 Ω → LED → GND · 500 ms 점멸',button:'PA10 입력(PULLUP)–버튼–GND · 누르는 동안 PA5 LED 점등',exti:'보드 USER(PC13) → EXTI15_10_IRQn · 누를 때마다 PA5 LED 전환',uart:'USART2 PA2(TX)/PA3(RX), 9600 baud · 별도 부품·배선 없이 하단 직렬 모니터 탭 ST-LINK VCP에서 송수신·인터럽트 에코',uart_external:'VCC→3V3, GND→GND, 장치 TX→PA10(D2, USART1 RX), 장치 RX→PA9(D8, USART1 TX), 9600 baud · 하단 직렬 모니터 탭에서 외부 UART 장치 → USART1 선택 · PA2/PA3(D1/D0)은 보드 기본 상태(SB62/SB63 열림)에서 ST-LINK 가상 COM 전용',timer:'TIM2 100 ms 인터럽트 · PA5 → 330 Ω → LED → GND',adc:'3V3–10 kΩ–PA0–10 kΩ–GND · 약 1.65 V, ADC 2048',temperature:'TMP36 VOUT→PA0, VCC→3V3, GND · 센서 속성에서 온도 조절',samples:'PA0에 연결된 10 kΩ / 10 kΩ 분압 · HAL polling으로 8개 값을 배열에 저장',i2c:'I2C1 PB8(SCL)/PB9(SDA) · 주소 0x50 메모리, 3V3/GND와 모듈 내부 10 kΩ 풀업',spi:'SPI1 PA5(SCK)/PA6(MISO)/PA7(MOSI), PB6(CS) · 3V3/GND 메모리',language:'외부 부품 없이 printf 로그로 평균값 확인',pwm:'TIM2 CH1 PA5 → 1 kΩ / 10 µF RC 필터 → PA0 · 100 Hz, 50%; PWM 파형 자동 활성화',ultrasonic:'HC-SR04 TRIG→PC7, ECHO→1 kΩ / 2 kΩ 분압→PA9, 5V/GND · TIM2 1 MHz, 0.1 ms 폴링'};
const pin=(fn,pull='NOPULL',label='')=>({function:fn,pull,label,edge:'FALLING',initial:0});
// HAL_EXAMPLES keeps the historical menu; the interpreter examples (DMA/NVIC/USART/camera/SD/noise) are added here.
// Examples that rely on simulator-provided middleware (FatFs) and do not build with the bare ST HAL.
export const SIMULATOR_ONLY_EXAMPLES=new Set(['sd_logger']);
export const allHalExamples=()=>({...HAL_EXAMPLES,...ADVANCED_EXAMPLES});
export const allHalGuides=()=>({...HAL_GUIDES,...ADVANCED_GUIDES});
// A HAL example is wired to NUCLEO header pins. While an RA board is the one being edited the pin table is that board's,
// so the example is built with the NUCLEO table in its place (it was a crash before: the new-project page of an app
// started with an RA project could not list its templates).
export function halExample(kind){
  const was=activeBoard();if(getBoard(was)?.vendor!=='renesas')return buildHalExample(kind);
  setActiveBoard(DEFAULT_BOARD_ID);try{return buildHalExample(kind);}finally{setActiveBoard(was);}
}
function buildHalExample(kind){
  if(Object.hasOwn(ADVANCED_EXAMPLES,kind))return advancedExample(kind);
  if(CATALOG_EXAMPLES[kind])return catalogExample(kind,halExample);
  if(BASIC_EXAMPLES[kind])return basicHalExample(kind);
  if(L298_EXAMPLES[kind])return l298Example();
  if(BUZZER_EXAMPLES[kind])return passiveBuzzerExample();
  if(TIMER_EXAMPLES[kind])return timerExample(kind);
  if(DEVICE_EXAMPLES[kind])return deviceExample(kind);
  if(!HAL_EXAMPLES[kind])throw new Error('HAL 예제를 확인하세요.');
  const exampleId=kind;if(kind==='uart_external')kind='uart';
  const p=exampleProject();p.name=HAL_EXAMPLES[exampleId];p.mcu=defaultMcu();p.mcu.timerClockHz=EXAMPLE_TIMER_CLOCK_HZ;if(['blink','button','exti','timer'].includes(kind))p.mcu.pins.PA5=pin('GPIO_Output','NOPULL','LD2');
  const m=p.mcu;
  if(kind==='exti'){m.pins.PC13=pin('GPIO_EXTI','PULLUP','B1');m.nvic.EXTI15_10_IRQn={enabled:true,priority:0};}
  if(kind==='button')m.pins.PA10=pin('GPIO_Input','PULLUP','BUTTON');
  // An external UART device uses USART1 (D8/D2): PA2/PA3 reach only the ST-LINK VCP while SB62/SB63 are open.
  const usart=exampleId==='uart_external'?{id:'USART1',tx:'PA9',rx:'PA10'}:{id:'USART2',tx:'PA2',rx:'PA3'},handle='huart'+usart.id.slice(-1);
  if(kind==='uart'){m.pins[usart.tx]=pin(usart.id+'_TX');m.pins[usart.rx]=pin(usart.id+'_RX');m.peripherals[usart.id]={enabled:true,baud:9600};m.nvic[usart.id+'_IRQn']={enabled:true,priority:0};}
  if(kind==='timer'){m.peripherals.TIM2={enabled:true,prescaler:8399,period:999};m.nvic.TIM2_IRQn={enabled:true,priority:0};}
  if(['adc','temperature','samples'].includes(kind)){m.pins.PA0=pin('ADC1_IN0');m.peripherals.ADC1={enabled:true};}
  if(kind==='i2c'){m.pins.PB8=pin('I2C1_SCL');m.pins.PB9=pin('I2C1_SDA');m.peripherals.I2C1={enabled:true,clock:100000};}
  if(kind==='spi'){m.pins.PA5=pin('SPI1_SCK');m.pins.PA6=pin('SPI1_MISO');m.pins.PA7=pin('SPI1_MOSI');m.pins.PB6=pin('GPIO_Output');m.pins.PB6.initial=1;m.peripherals.SPI1={enabled:true,clock:1000000};}
  if(kind==='pwm'){m.pins.PA5=pin('TIM2_CH1');m.pins.PA0=pin('GPIO_Input');m.peripherals.TIM2={enabled:true,prescaler:839,period:999,mode:'pwm'};}
  if(kind==='ultrasonic'){m.pins.PC7=pin('GPIO_Output');m.pins.PA9=pin('GPIO_Input');m.peripherals.TIM2={enabled:true,prescaler:83,period:4294967295};}
  p.mcu=validateMcu(m);p.code=generateHal(p.mcu);
  const user=(section,text)=>{const re=new RegExp(`/\\* USER CODE BEGIN ${section} \\*/[\\s\\S]*?/\\* USER CODE END ${section} \\*/`);p.code=p.code.replace(re,`/* USER CODE BEGIN ${section} */\n${text}\n    /* USER CODE END ${section} */`);};
  if(kind==='blink')user(3,'    HAL_GPIO_TogglePin(GPIOA, GPIO_PIN_5);\n    printf("PA5=%u\\n", HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_5));\n    HAL_Delay(500);');
  if(kind==='button')user(3,'    GPIO_PinState pressed = HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_10) == GPIO_PIN_RESET;\n    HAL_GPIO_WritePin(GPIOA, GPIO_PIN_5, pressed);\n    printf("button=%u\\n", pressed);\n    HAL_Delay(100);');
  if(kind==='exti'||kind==='timer'){
    user(3,'    HAL_Delay(10);');
    p.code=p.code.replace(kind==='exti'?'  /* 핀 번호에 따라 인터럽트 처리를 작성하세요. */':'  /* 타이머 주기 인터럽트 */',kind==='exti'?'  if (GPIO_Pin == GPIO_PIN_13) { HAL_GPIO_TogglePin(GPIOA, GPIO_PIN_5); printf("EXTI PC13\\n"); }':'  if (htim->Instance == TIM2) { HAL_GPIO_TogglePin(GPIOA, GPIO_PIN_5); printf("TIM2 tick=%lu\\n", HAL_GetTick()); }');
  }
  if(kind==='uart'){
    // The interrupt only queues each byte; the loop echoes them. A Transmit_IT from the callback would return BUSY
    // (and drop the byte) while the previous echo is still being sent.
    p.code='uint8_t rx[1];\nvolatile uint8_t echo[64];\nvolatile uint32_t echoHead = 0, echoTail = 0;\n'+p.code;user(2,'  uint8_t message[] = "HAL UART ready\\r\\n";\n  HAL_UART_Transmit(&'+handle+', message, sizeof(message)-1, 100);\n  HAL_UART_Receive_IT(&'+handle+', rx, 1);');
    user(3,'    while (echoTail != echoHead) {\n      uint8_t c = echo[echoTail % 64];\n      echoTail++;\n      HAL_UART_Transmit(&'+handle+', &c, 1, 10);\n    }\n    HAL_Delay(1);');
    p.code=p.code.replace('  /* HAL_UART_Receive_IT() 수신 완료 */','  echo[echoHead % 64] = rx[0];\n  echoHead++;\n  HAL_UART_Receive_IT(huart, rx, 1);');
  }
  if(['adc','temperature'].includes(kind))user(3,'    HAL_ADC_Start(&hadc1);\n    HAL_ADC_PollForConversion(&hadc1, 10);\n    uint32_t value = HAL_ADC_GetValue(&hadc1);\n'+(kind==='temperature'?'    float celsius = (value * 3.3 / 4095 - 0.5) * 100;\n    printf("TMP36=%.1f C\\n", celsius);':'    printf("%lu\\n", value);')+'\n    HAL_Delay(500);');
  if(kind==='samples')user(3,'    uint16_t values[8];\n    for (int i = 0; i < 8; i++) {\n      HAL_ADC_Start(&hadc1);\n      HAL_ADC_PollForConversion(&hadc1, 10);\n      values[i] = HAL_ADC_GetValue(&hadc1);\n      printf("sample[%d]=%u\\n", i, values[i]);\n      HAL_Delay(10);\n    }\n    HAL_Delay(500);');
  if(kind==='i2c')user(2,'  uint8_t tx[1] = {42};\n  uint8_t rx[1] = {0};\n  HAL_StatusTypeDef writeStatus = HAL_I2C_Mem_Write(&hi2c1, 0x50 << 1, 0x10, I2C_MEMADD_SIZE_8BIT, tx, 1, 100);\n  HAL_StatusTypeDef readStatus = HAL_I2C_Mem_Read(&hi2c1, 0x50 << 1, 0x10, I2C_MEMADD_SIZE_8BIT, rx, 1, 100);\n  printf("I2C write=%d read=%d\\n", writeStatus, readStatus);\n  printf("%u\\n", rx[0]);');
  if(kind==='spi'){
    user(2,'  uint8_t tx[3] = {0x02, 0x10, 42};\n  uint8_t readCmd[2] = {0x03, 0x10};\n  uint8_t rx[1] = {0};\n  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_RESET);\n  HAL_SPI_Transmit(&hspi1, tx, 3, 100);\n  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_SET);\n  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_RESET);\n  HAL_SPI_Transmit(&hspi1, readCmd, 2, 100);\n  HAL_SPI_Receive(&hspi1, rx, 1, 100);\n  HAL_GPIO_WritePin(GPIOB, GPIO_PIN_6, GPIO_PIN_SET);\n  printf("%u\\n", rx[0]);');user(3,'    HAL_Delay(100);');
  }
  if(kind==='language'){p.code='struct Reading { int total; int count; };\nint average(int data[], int count) {\n  struct Reading result = {0, count};\n  struct Reading *p = &result;\n  for (int i = 0; i < count; i++) p->total += data[i];\n  return result.total / result.count;\n}\n'+p.code;user(2,'  int samples[] = {10, 20, 30, 40};\n  printf("average=%d\\n", average(samples, 4));');}
  if(kind==='pwm'){p.code=p.code.replace('HAL_TIM_Base_Init(&htim2)','HAL_TIM_PWM_Init(&htim2)');user(2,'  TIM_OC_InitTypeDef channel = {0};\n  channel.OCMode = TIM_OCMODE_PWM1;\n  channel.Pulse = 500;\n  channel.OCPolarity = TIM_OCPOLARITY_HIGH;\n  HAL_TIM_PWM_ConfigChannel(&htim2, &channel, TIM_CHANNEL_1);\n  HAL_TIM_PWM_Start(&htim2, TIM_CHANNEL_1);\n  printf("TIM2 PWM: 100 Hz, duty 50%%\\n");');}
  if(kind==='ultrasonic'){
    p.code='uint32_t phase = 0, started = 0, echoStarted = 0;\n'+p.code;
    user(2,'  HAL_TIM_Base_Start(&htim2);');
    user(3,'    uint32_t now = __HAL_TIM_GET_COUNTER(&htim2);\n    if (phase == 0) { HAL_GPIO_WritePin(GPIOC, GPIO_PIN_7, GPIO_PIN_SET); started = now; phase = 1; }\n    else if (phase == 1 && (uint32_t)(now - started) >= 10) { HAL_GPIO_WritePin(GPIOC, GPIO_PIN_7, GPIO_PIN_RESET); started = now; phase = 2; }\n    else if (phase == 2) {\n      if (HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_9) == GPIO_PIN_SET) { echoStarted = now; phase = 3; }\n      else if ((uint32_t)(now - started) >= 30000) { printf("HC-SR04 timeout\\n"); phase = 4; }\n    }\n    else if (phase == 3) {\n      if (HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_9) == GPIO_PIN_RESET) { printf("distance=%.1f cm\\n", (uint32_t)(now - echoStarted) / 58.0); phase = 4; }\n      else if ((uint32_t)(now - started) >= 30000) { printf("HC-SR04 timeout\\n"); phase = 4; }\n    }\n    else if (phase == 4 && (uint32_t)(now - started) >= 60000) phase = 0;');
  }
  p.code='#include "main.h"\n#include <stdio.h>\n// '+HAL_GUIDES[exampleId]+'\n'+p.code.replace('#include "main.h"\n','').replace('#include <stdio.h>\n','');
  return configureHalCircuit(p,exampleId);
}

// Example sources are composed from compact snippets; one statement per line makes them readable.
export function tidyExampleSource(p){
  p.code=expandC(p.code);
  // Helper functions, globals and #includes go into USER CODE sections (0 / 4, PV, Includes), so regenerating main.c
  // from the Pinout or an .ioc keeps them.
  try{const generated=expandC(generateHal(p.mcu));p.code=adoptOutsideCode(p.code,generated,generated).source;}catch{/* a configuration the generator cannot write: the example keeps its layout */}
  for(const file of p.firmware?.files||[])if(/\.(c|h)$/i.test(file.name))file.text=expandC(file.text);
  return p;
}
/** An example for a board, built from the real parts: written for the NUCLEO-F446RE and ported to the STM32F103RB for a NUCLEO-F103RB. */
export function halExampleFor(kind,boardId,keep=null){const p=physicalExample(halExample(kind),keep);return getBoard(boardId)?.mcuFamily===F1_FAMILY?portExampleToF1(p):p;}
// One-line guide of an example on a board: the code's first comment when it is a wiring line (not just the device
// name or a calculation note), else the guide table;
// with signals the F103 port moved (TIM2_CH1 PA5 → PA0) shown at their new pins.
export function halGuideFor(kind,boardId){
  const name=allHalExamples()[kind]??'',p=halExampleFor(kind,boardId),comment=p.code.match(/^\/\/ (.+)$/m)?.[1];
  const guide=comment&&comment!==name.replace(/^HAL · /,'')&&(comment.includes('→')||!allHalGuides()[kind])?comment:allHalGuides()[kind]??comment??'';
  if(getBoard(boardId)?.mcuFamily!==F1_FAMILY)return guide;
  const {moved}=portMcu(halExample(kind).mcu);return guide.replace(/\bP[A-H]\d+\b/g,pin=>moved[pin]??pin);
}
/** An example opened as a project prints on the UART (feature 44): USART2 on PA2 / PA3 (the ST-LINK virtual COM port)
 * is turned on when the example leaves it and both pins free, and the code for it is added to main.c — the handle,
 * MX_USART2_UART_Init with its two pins, the call before USER CODE 2, and _write / _read in place of the ITM
 * __io_putchar. The pieces come from the generator, but the example's code is not regenerated: several examples set
 * up a peripheral by hand beyond what the Pinout stores. An example that uses USART2 or one of the pins for something
 * else keeps its code (printf on SWV ITM port 0), and so do the recipes device Docs merge into a project (recipeFor):
 * their pins are the device's. */
export function consoleExample(p){
  if(p.firmware?.mode!=='hal'||!p.mcu||p.mcu.peripherals.USART2||p.mcu.pins.PA2||p.mcu.pins.PA3)return p;
  try{
    const mcu=validateMcu(consoleUart(structuredClone(p.mcu)));
    // What the generator writes for USART2 alone: its pins (in MX_GPIO_Init), its init and the stdio functions.
    const only=expandC(generateHal({...defaultMcu(mcu.family),timerClockHz:mcu.timerClockHz,pins:{PA2:mcu.pins.PA2,PA3:mcu.pins.PA3},peripherals:{USART2:mcu.peripherals.USART2},nvic:{}})),parts=cFunctions(only),part=name=>parts.find(f=>f.name===name);
    const gpio=part('MX_GPIO_Init').body.replace(/^\n+|\s+$/g,''),init=part('MX_USART2_UART_Init'),write=part('_write'),read=part('_read');
    // Feature 51: with per-peripheral files usart.c and gpio.c hold the init code (the generator writes them from
    // these settings) and main.c includes usart.h. The text changes are in Rust (couple.rs add_console).
    const coupled=!!mcu.coupleFiles,setup=coupled?null:init.text.replace(/\{\n/,()=>'{\n'+gpio+'\n').replace(/^static /,'');
    const code=rustCall('add_console',{code:p.code,setup,write:write.text,read:read.text});
    if(code===null)return p;
    // A gpio.c the example keeps with its own body does not have the console pins: they are set up at its end.
    const files=(p.firmware?.files||[]).map(f=>{
      if(!coupled||f.origin!=='gen'||f.name.split('/').at(-1)!=='gpio.c')return f;
      const marker=/^[ \t]*\/\* USER CODE BEGIN GPIO_Init 2 \*\//m.exec(f.text);if(!marker)throw new Error('gpio.c');
      return {...f,text:f.text.slice(0,marker.index)+'  {\n'+gpio+'\n  }\n'+f.text.slice(marker.index)};});
    const firmware={...p.firmware,files};
    compileHal(code,halFiles({...p,mcu,code,firmware}),mcu.family);
    p.code=code;p.mcu=mcu;p.firmware=firmware;
  }catch{/* an example this cannot be added to keeps its code */}
  return p;
}
/** Feature 51: an example opens with "주변장치별 .c/.h로 생성" on and its code already divided — the MX_*_Init functions and
 * handles the pairs of its Pinout settings define leave main.c for gpio.c, i2c.c … (Rust couple.rs). A pair whose init
 * the example wrote by hand is stored in the project with that body (an edited generated file). An example that cannot
 * be divided safely, or does not build divided, stays as one file with the option off. */
export function coupleExample(p){
  if(p.firmware?.mode!=='hal'||!p.mcu||p.mcu.coupleFiles)return p;
  try{
    const mcu={...p.mcu,coupleFiles:true},pairs=peripheralFiles(validateMcu(mcu)),out=rustCall('couple_example',{main:p.code,pairs});
    if(!out)return p;
    const stored=out.files.map(f=>({name:'Core/Src/'+f.name,text:f.text,origin:'gen',base:pairs.find(x=>x.name===f.name).text}));
    const next={...p,mcu,code:out.main,firmware:{...p.firmware,files:[...(p.firmware.files||[]),...stored]}};
    compileHal(next.code,halFiles(next),mcu.family);
    return next;
  }catch{return p;}
}
// Laying out a complete example is deterministic, so each one is planned once per session and board.
const arranged=new Map();
export function applyHalExample(project,kind,{console=true}={}){
  const boardId=projectBoard(project).id,key=boardId+':'+kind+(console?'':':plain');
  if(!arranged.has(key)){
    // Wiring and layout read the pin table of the board being edited. From an RA project that table is the FPB's, so the
    // example is laid out with its own board's table in its place (else its wires to the board were lost).
    const was=activeBoard(),swap=getBoard(was)?.vendor==='renesas';if(swap)setActiveBoard(boardId);
    try{const p=tidyExampleSource(halExampleFor(kind,boardId));const divided=coupleExample(p);arranged.set(key,arrangeExampleOnBreadboards(console?consoleExample(divided):divided));}
    finally{if(swap)setActiveBoard(was);}
  }
  return {...structuredClone(arranged.get(key)),name:project.name};
}
