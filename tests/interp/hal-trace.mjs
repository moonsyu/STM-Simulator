// Programs of the HAL's core (GPIO, EXTI, clocks, ADC, UART, I2C, SPI, NVIC calls, newlib's stdin and stdout) on the
// built-in interpreter and what a run of each looks like: what is printed and warned, the pins, the step count and the
// program's time every millisecond, what the buses report and send, the error it stops with. Recorded with the
// JavaScript adapter before its parts moved to Rust (tests/fixtures/moved-interp/hal-traces-*.json), compared by
// hal-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/hal-trace.mjs tests/fixtures/moved-interp/hal-traces-<version>.json
import fs from 'node:fs';
import {halProject,run,advance,pin} from './helpers.js';
import {boardPin} from '../../src/pins.js';
import {validateMcu,generateHal} from '../../src/mcu-config.js';
import {blankProject} from '../../src/project.js';

const P=(text,call)=>`  printf("${text} %ld\\n", (long)(${call}));\n`;
const f4=(init,{raw,...more}={})=>()=>{const p=halProject({loop:'    HAL_Delay(1);',...more,init});if(raw)p.code=raw(p.code);return p;};
/** The same for the F103RB. */
const f1=(init,{pins={},peripherals={},nvic={},dma,globals='',loop='    HAL_Delay(1);',extra='',wires=[],raw,clock}={})=>()=>{
 const p=blankProject('STM32F103RB');p.mcu=validateMcu({...p.mcu,family:'STM32F103RB',pins:{...p.mcu.pins,...pins},peripherals:{...p.mcu.peripherals,...peripherals},nvic:{...p.mcu.nvic,...nvic},...(dma?{dma}:{}),...(clock?{timerClockHz:clock}:{})});p.wires=wires;
 p.code=generateHal(p.mcu,{minimal:true}).replace('int main(void) {',()=>globals+'\nint main(void) {').replace('  /* USER CODE BEGIN 2 */',()=>'  /* USER CODE BEGIN 2 */\n'+init).replace('    /* USER CODE BEGIN 3 */',()=>'    /* USER CODE BEGIN 3 */\n'+loop)+'\n'+extra+'\n';
 if(raw)p.code=raw(p.code);return p;
};
const wire=(id,from,to)=>({id,from:boardPin(from),to:boardPin(to),color:'#23a68a'});
const UART={pins:{PA2:pin('USART2_TX'),PA3:pin('USART2_RX')},peripherals:{USART2:{enabled:true,baud:115200}},nvic:{USART2_IRQn:{enabled:true,priority:1}},globals:'uint8_t rx[8];\nuint8_t tx[8] = {97, 98, 99, 100, 101, 102, 103, 104};',
 extra:['Tx','Rx'].map(k=>`void HAL_UART_${k}CpltCallback(UART_HandleTypeDef *h) { (void)h; printf("${k} %u %u\\n", rx[0], rx[7]); }`).join('\n')+'\nvoid HAL_UART_ErrorCallback(UART_HandleTypeDef *h) { printf("err %lu\\n", HAL_UART_GetError(h)); }'};
const LOOPED={...UART,pins:{PB6:pin('USART1_TX'),PB7:pin('USART1_RX')},peripherals:{USART1:{enabled:true,baud:115200}},nvic:{USART1_IRQn:{enabled:true,priority:1}},wires:[wire('l','PB6','PB7')]};
const I2C={pins:{PB8:pin('I2C1_SCL'),PB9:pin('I2C1_SDA')},peripherals:{I2C1:{enabled:true,clock:100000}},globals:'uint8_t buf[8] = {1, 2, 3, 4, 5, 6, 7, 8};'},SPI={pins:{PA5:pin('SPI1_SCK'),PA6:pin('SPI1_MISO'),PA7:pin('SPI1_MOSI')},peripherals:{SPI1:{enabled:true,clock:1000000}},globals:'uint8_t buf[8] = {1, 2, 3, 4, 5, 6, 7, 8};\nuint8_t in[8];'};
const ADC=(more={})=>({pins:{PA0:pin('ADC1_IN0'),PA1:pin('ADC1_IN1')},peripherals:{ADC1:{enabled:true,...more}},nvic:{ADC_IRQn:{enabled:true,priority:2}},wires:[wire('a','PA0','3V3'),wire('b','PA1','GND')],globals:'ADC_ChannelConfTypeDef cc;\nvolatile uint32_t conv;\nuint16_t vals[6];',extra:'void HAL_ADC_ConvCpltCallback(ADC_HandleTypeDef *h) { conv++; vals[conv % 6] = HAL_ADC_GetValue(h); }\nvoid HAL_ADC_ConvHalfCpltCallback(ADC_HandleTypeDef *h) { (void)h; conv += 100; }'});
const OUT={pins:{PA5:pin('GPIO_Output'),PA6:pin('GPIO_Output',{initial:1}),PA7:pin('GPIO_Input',{pull:'PULLUP'}),PB0:pin('GPIO_EXTI',{pull:'PULLUP',edge:'FALLING'}),PC1:pin('Analog')},nvic:{EXTI0_IRQn:{enabled:true,priority:3}},globals:'uint8_t buffer[2];\nGPIO_InitTypeDef g;\nuint32_t gp, sp;',extra:'void HAL_GPIO_EXTI_Callback(uint16_t p) { printf("exti %u\\n", p); }'};
const ARM=(pinName,mode,pull='GPIO_NOPULL',port='GPIOA')=>`  g.Pin = ${pinName};\n  g.Mode = ${mode};\n  g.Pull = ${pull};\n  g.Speed = GPIO_SPEED_FREQ_LOW;\n  HAL_GPIO_Init(${port}, &g);\n`;
const IN=port=>name=>P(name,`HAL_GPIO_ReadPin(${port}, ${name})`);
/** [[id, () => project, ms, {ms: [text, uart]}]] */
export function halPrograms(){
 const list=[];const add=(id,make,ms=12,typed={})=>list.push([id,make,ms,typed]);const bad=(id,make)=>add('bad '+id,make,6);
 // ---- GPIO and EXTI
 const A=IN('GPIOA');
 add('outputs',f4('  HAL_GPIO_WritePin(GPIOA, GPIO_PIN_5, GPIO_PIN_SET);\n'+A('GPIO_PIN_5')+A('GPIO_PIN_6')+'  HAL_GPIO_TogglePin(GPIOA, GPIO_PIN_5 | GPIO_PIN_6);\n'+A('GPIO_PIN_5')+A('GPIO_PIN_6')+P('any','HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_5 | GPIO_PIN_6 | GPIO_PIN_7)'),{...OUT,loop:'    HAL_GPIO_TogglePin(GPIOA, GPIO_PIN_5);\n    HAL_Delay(2);'}));
 add('input and analog',f4(A('GPIO_PIN_7')+ARM('GPIO_PIN_7','GPIO_MODE_ANALOG')+A('GPIO_PIN_7')+ARM('GPIO_PIN_7','GPIO_MODE_OUTPUT_PP')+'  HAL_GPIO_DeInit(GPIOA, GPIO_PIN_7);\n'+A('GPIO_PIN_7'),OUT));
 add('open drain',f4(ARM('GPIO_PIN_5','GPIO_MODE_OUTPUT_OD','GPIO_PULLUP')+'  HAL_GPIO_WritePin(GPIOA, GPIO_PIN_5, GPIO_PIN_SET);\n'+A('GPIO_PIN_5')+'  HAL_GPIO_WritePin(GPIOA, GPIO_PIN_5, GPIO_PIN_RESET);\n'+A('GPIO_PIN_5'),OUT));
 add('software interrupt',f4('  HAL_GPIO_EXTI_GenerateSWIT(GPIO_PIN_0);\n  printf("after\\n");\n'+P('pending','__HAL_GPIO_EXTI_GET_IT(GPIO_PIN_0)'),OUT));
 add('own handler',f4('  HAL_GPIO_EXTI_GenerateSWIT(GPIO_PIN_0);\n',{...OUT,extra:OUT.extra+'\nvoid EXTI0_IRQHandler(void) { if (__HAL_GPIO_EXTI_GET_IT(GPIO_PIN_0)) { __HAL_GPIO_EXTI_CLEAR_IT(GPIO_PIN_0); printf("mine %d\\n", (int)__HAL_GPIO_EXTI_GET_FLAG(GPIO_PIN_0)); } HAL_GPIO_EXTI_IRQHandler(GPIO_PIN_0); }'}));
 add('edges from a wire',f4('  for (int i = 0; i < 3; i++) {\n    HAL_GPIO_WritePin(GPIOA, GPIO_PIN_6, GPIO_PIN_RESET);\n    HAL_Delay(1);\n    HAL_GPIO_WritePin(GPIOA, GPIO_PIN_6, GPIO_PIN_SET);\n    HAL_Delay(1);\n  }\n',{...OUT,wires:[wire('e','PA6','PB0')]}),16);
 for(const [id,init]of [['pin not in use',ARM('GPIO_PIN_9','GPIO_MODE_OUTPUT_PP')],['port','  HAL_GPIO_WritePin(buffer, GPIO_PIN_5, 1);\n'],['mask','  HAL_GPIO_WritePin(GPIOA, 0, 1);\n'],['write an input','  HAL_GPIO_WritePin(GPIOA, GPIO_PIN_7, 1);\n'],['state value','  HAL_GPIO_WritePin(GPIOA, GPIO_PIN_5, 2);\n'],['exti mask','  __HAL_GPIO_EXTI_GET_IT(0);\n'],['read a free pin','  HAL_GPIO_ReadPin(GPIOA, GPIO_PIN_10);\n']])bad(id,f4(init,OUT));
 bad('mode against the Pinout',f4('',{...OUT,raw:c=>c.replace('GPIO_MODE_IT_FALLING','GPIO_MODE_IT_RISING')}));bad('alternate function',f4('',{...UART,raw:c=>c.replace('GPIO_AF7_USART2','GPIO_AF8_UART4')}));
 // ---- the clocks and the small queries
 const QUERIES=['HAL_RCC_GetHCLKFreq()','HAL_RCC_GetSysClockFreq()','HAL_RCC_GetPCLK1Freq()','HAL_RCC_GetPCLK2Freq()','HAL_GetTickFreq()','HAL_GetUIDw0()','HAL_GetUIDw1()','HAL_GetUIDw2()','HAL_GetDEVID()','HAL_GetREVID()','HAL_GetHalVersion()','HAL_GetTick()'].map(q=>P(q.slice(4,-2),q)).join('');
 add('queries',f4(QUERIES));add('queries f103',f1(QUERIES));add('queries, own clock',f4(QUERIES,{clock:84000000}));
 add('library calls',f4('  srand(7);\n'+P('rand','rand()')+P('rand','rand()')+P('atoi','atoi(" -42x")')+P('atoi','atoi("x")')+P('len','strlen("abc")')+'  puts("line");\n  putchar(65); putchar(66); putchar(10);\n  ITM_SendChar(73); ITM_SendChar(10);\n  __NOP(); __DSB(); UNUSED(1); assert_param(1);\n  printf("no end"); printf(" of line\\n");\n'));
 add('priorities',f4('  HAL_NVIC_SetPriorityGrouping(NVIC_PRIORITYGROUP_2);\n'+P('grouping','HAL_NVIC_GetPriorityGrouping()')+'  HAL_NVIC_SetPriority(EXTI0_IRQn, 2, 1);\n  HAL_NVIC_GetPriority(EXTI0_IRQn, NVIC_PRIORITYGROUP_2, &gp, &sp);\n  printf("%lu %lu\\n", gp, sp);\n'+P('encode','NVIC_EncodePriority(NVIC_PRIORITYGROUP_2, 2, 1)')+'  NVIC_SetPriority(EXTI0_IRQn, 5);\n'+P('get','NVIC_GetPriority(EXTI0_IRQn)')+'  __set_BASEPRI(0x40);\n'+P('basepri','__get_BASEPRI()')+'  __set_BASEPRI_MAX(0x60);\n'+P('basepri','__get_BASEPRI()')+'  __set_BASEPRI(0);\n  __disable_irq();\n'+P('primask','__get_PRIMASK()')+'  __set_PRIMASK(0);\n'+P('primask','__get_PRIMASK()')+P('ipsr','__get_IPSR()'),OUT));
 add('pending by hand',f4('  HAL_NVIC_DisableIRQ(EXTI0_IRQn);\n  HAL_NVIC_SetPendingIRQ(EXTI0_IRQn);\n'+P('pending','HAL_NVIC_GetPendingIRQ(EXTI0_IRQn)')+'  HAL_NVIC_ClearPendingIRQ(EXTI0_IRQn);\n'+P('pending','HAL_NVIC_GetPendingIRQ(EXTI0_IRQn)')+'  HAL_NVIC_SetPendingIRQ(EXTI0_IRQn);\n  HAL_NVIC_EnableIRQ(EXTI0_IRQn);\n  HAL_Delay(1);\n'+P('pending','HAL_NVIC_GetPendingIRQ(EXTI0_IRQn)'),{...OUT,extra:OUT.extra+'\nvoid EXTI0_IRQHandler(void) { printf("handler %d %lu\\n", (int)HAL_NVIC_GetActive(EXTI0_IRQn), (unsigned long)__get_IPSR()); }'}));
 bad('priority value',f4('  HAL_NVIC_SetPriority(EXTI0_IRQn, 16, 0);\n',OUT));bad('line off in the Pinout',f4('  HAL_NVIC_EnableIRQ(EXTI1_IRQn);\n',OUT));bad('delay form',f4('  HAL_Delay(-1);\n'));bad('error handler',f4('  Error_Handler();\n',{raw:c=>c.replace(/void Error_Handler\(void\) \{[\s\S]*?\n\}/,'')}));bad('no such call',f4('  HAL_Something();\n'));
 // ---- the UART
 add('uart transmit',f4(P('tx','HAL_UART_Transmit(&huart2, tx, 8, 100)')+P('tx','HAL_UART_Transmit(&huart2, (uint8_t *)"hi\\r\\n", 4, 100)')+P('timeout','HAL_UART_Transmit(&huart2, tx, 8, 0)')+P('state','HAL_UART_GetState(&huart2)'),UART));
 add('uart loopback',f4(P('it','HAL_UART_Receive_IT(&huart1, rx, 8)')+P('busy','HAL_UART_Receive_IT(&huart1, rx, 8)')+P('tx','HAL_UART_Transmit(&huart1, tx, 8, 100)')+'  HAL_Delay(2);\n'+P('tx it','HAL_UART_Transmit_IT(&huart1, tx, 3)')+P('busy','HAL_UART_Transmit_IT(&huart1, tx, 3)')+P('rx','HAL_UART_Receive(&huart1, rx, 3, 50)')+'  printf("%u %u\\n", rx[0], rx[2]);\n',LOOPED));
 add('uart receive typed',f4(P('rx','HAL_UART_Receive(&huart2, rx, 3, 100)')+'  printf("%c%c%c\\n", rx[0], rx[1], rx[2]);\n'+P('rx','HAL_UART_Receive(&huart2, rx, 4, 3)'),UART),30,{4:['abc','USART2'],15:['d','USART2']});
 add('uart receive it typed',f4('  HAL_UART_Receive_IT(&huart2, rx, 2);\n',{...UART,extra:'void HAL_UART_RxCpltCallback(UART_HandleTypeDef *h) { printf("got %c%c\\n", rx[0], rx[1]); HAL_UART_Receive_IT(h, rx, 2); }'}),30,{4:['abcd','USART2'],15:['ef','USART2']});
 add('uart, line off',f4('  HAL_UART_Transmit_IT(&huart2, tx, 2);\n',{...UART,nvic:{}}));add('uart in a callback',f4('  HAL_GPIO_EXTI_GenerateSWIT(GPIO_PIN_0);\n',{...UART,pins:{...UART.pins,PB0:pin('GPIO_EXTI')},nvic:{...UART.nvic,EXTI0_IRQn:{enabled:true,priority:1}},extra:'void HAL_GPIO_EXTI_Callback(uint16_t p) { (void)p; HAL_UART_Transmit(&huart2, tx, 4, 100); }'}));
 bad('uart length',f4('  HAL_UART_Transmit(&huart2, tx, 0, 10);\n',UART));bad('uart buffer',f4('  HAL_UART_Transmit(&huart2, tx, 9, 10);\n',UART));bad('uart byte',f4('  HAL_UART_Transmit(&huart2, (uint8_t *)words, 2, 10);\n',{...UART,globals:UART.globals+'\nuint16_t words[2] = {300, 1};'}));bad('uart string',f4('  HAL_UART_Transmit(&huart2, (uint8_t *)"ab", 5, 10);\n',UART));
 bad('uart baud',f4('',{...UART,raw:c=>c.replace('BaudRate = 115200','BaudRate = 9600')}));bad('uart word length',f4('',{...UART,raw:c=>c.replace('UART_WORDLENGTH_8B','UART_WORDLENGTH_9B')}));bad('uart not initialized',f4('  HAL_UART_Transmit(&other, tx, 1, 1);\n',{...UART,globals:UART.globals+'\nUART_HandleTypeDef other;'}));add('wait in a callback',f4('  HAL_GPIO_EXTI_GenerateSWIT(GPIO_PIN_0);\n',{...OUT,extra:'void HAL_GPIO_EXTI_Callback(uint16_t p) { (void)p; HAL_Delay(1); }'}));
 // ---- stdin and stdout through the project's own hooks
 const WRITE='int _write(int file, char *p, int n) { (void)file; HAL_UART_Transmit(&huart2, (uint8_t *)p, n, 100); return n; }\n',READ='int _read(int file, char *p, int n) { (void)file; (void)n; HAL_UART_Receive(&huart2, (uint8_t *)p, 1, HAL_MAX_DELAY); return 1; }\n';
 add('printf through _write',f4('  printf("one\\ntwo ");\n  puts("three");\n  putchar(65);\n  fflush(stdout);\n  setvbuf(stdout, NULL, _IONBF, 0);\n  printf("now");\n',{...UART,globals:UART.globals+'\n'+WRITE}),20);add('printf through __io_putchar',f4('  printf("ab %d\\n", 5);\n',{...UART,globals:UART.globals+'\nint __io_putchar(int c) { HAL_UART_Transmit(&huart2, (uint8_t *)&c, 1, 10); return c; }\n'}),20);
 add('scanf',f4('  int a = 0, b = 0;\n  int n = scanf("%d %d", &a, &b);\n  int c = getchar();\n  printf("n=%d %d %d c=%d\\n", n, a, b, c);\n',{...UART,globals:UART.globals+'\n'+READ+WRITE}),40,{5:['12 34\r','USART2'],20:['Q','USART2']});bad('scanf without _read',f4('  int a;\n  scanf("%d", &a);\n',UART));
 // ---- I2C and SPI
 add('i2c, nobody there',f4(P('tx','HAL_I2C_Master_Transmit(&hi2c1, 0x50 << 1, buf, 2, 100)')+P('rx','HAL_I2C_Master_Receive(&hi2c1, 0x50 << 1, buf, 2, 100)')+P('mem','HAL_I2C_Mem_Read(&hi2c1, 0x50 << 1, 0, 1, buf, 2, 100)')+P('ready','HAL_I2C_IsDeviceReady(&hi2c1, 0x50 << 1, 2, 10)')+P('timeout','HAL_I2C_Master_Transmit(&hi2c1, 0x50 << 1, buf, 8, 0)'),I2C));
 for(const [id,call]of [['i2c address','HAL_I2C_Master_Transmit(&hi2c1, 5, buf, 1, 1)'],['i2c odd address','HAL_I2C_Master_Transmit(&hi2c1, 0xA1, buf, 1, 1)'],['i2c memory size','HAL_I2C_Mem_Read(&hi2c1, 0xA0, 0, 16, buf, 1, 1)'],['i2c length','HAL_I2C_Master_Transmit(&hi2c1, 0xA0, buf, 0, 1)'],['i2c slave without address','HAL_I2C_Slave_Receive_IT(&hi2c1, buf, 2)']])bad(id,f4(`  ${call};\n`,I2C));
 bad('i2c speed',f4('',{...I2C,raw:c=>c.replace('ClockSpeed = 100000','ClockSpeed = 400000')}));
 add('spi loopback',f4(P('both','HAL_SPI_TransmitReceive(&hspi1, buf, in, 8, 100)')+'  printf("%u %u\\n", in[0], in[7]);\n'+P('tx','HAL_SPI_Transmit(&hspi1, buf, 8, 100)')+P('rx','HAL_SPI_Receive(&hspi1, in, 2, 100)')+'  printf("%u\\n", in[0]);\n'+P('timeout','HAL_SPI_Transmit(&hspi1, buf, 8, 0)'),{...SPI,wires:[wire('m','PA6','PA7')]}));
 bad('spi length',f4('  HAL_SPI_Transmit(&hspi1, buf, 0, 1);\n',SPI));bad('spi buffer',f4('  HAL_SPI_Receive(&hspi1, in, 9, 1);\n',SPI));bad('spi it as a master',f4('  HAL_SPI_Transmit_IT(&hspi1, buf, 1);\n',SPI));bad('spi phase',f4('',{...SPI,raw:c=>c.replace('SPI_PHASE_1EDGE','SPI_PHASE_2EDGE')}));
 add('spi slave waits',f4(P('rx','HAL_SPI_Receive(&hspi1, in, 2, 5)'),{...SPI,raw:c=>c.replace('SPI_MODE_MASTER','SPI_MODE_SLAVE')}));
 // ---- the ADC
 const RANK=(ch,rank,time='ADC_SAMPLETIME_3CYCLES')=>`  cc.Channel = ${ch};\n  cc.Rank = ${rank};\n  cc.SamplingTime = ${time};\n  HAL_ADC_ConfigChannel(&hadc1, &cc);\n`,GET=P('poll','HAL_ADC_PollForConversion(&hadc1, 10)')+P('value','HAL_ADC_GetValue(&hadc1)');
 add('adc single',f4('  HAL_ADC_Start(&hadc1);\n'+GET+GET+RANK('ADC_CHANNEL_1',1)+'  HAL_ADC_Start(&hadc1);\n'+GET+'  HAL_ADC_Stop(&hadc1);\n'+GET+['ADC_CHANNEL_TEMPSENSOR','ADC_CHANNEL_VREFINT','ADC_CHANNEL_VBAT'].map(c=>RANK(c,1)+'  HAL_ADC_Start(&hadc1);\n'+P(c.slice(12),'HAL_ADC_GetValue(&hadc1)')).join('')+P('state','HAL_ADC_GetState(&hadc1)'),ADC()));
 add('adc continuous',f4('  HAL_ADC_Start(&hadc1);\n'+GET+GET,ADC({continuous:true})));add('adc it',f4('  HAL_ADC_Start_IT(&hadc1);\n  HAL_Delay(1);\n'+P('conv','conv')+'  HAL_ADC_Start_IT(&hadc1);\n  HAL_Delay(1);\n'+P('conv','conv')+P('v','vals[1]'),ADC()));
 add('adc it continuous',f4(RANK('ADC_CHANNEL_0',1,'ADC_SAMPLETIME_480CYCLES')+'  HAL_ADC_Start_IT(&hadc1);\n  HAL_Delay(2);\n  HAL_ADC_Stop_IT(&hadc1);\n'+P('conv','conv')+'  HAL_Delay(2);\n'+P('conv','conv'),ADC({continuous:true})));
 add('adc conversion time',f4(RANK('ADC_CHANNEL_0',1)+'  HAL_ADC_Start_IT(&hadc1);\n  HAL_Delay(9);\n  HAL_ADC_Stop_IT(&hadc1);\n'+P('conv','conv'),ADC({continuous:true})),14);add('f103 conversion time',f1('  HAL_ADC_Start_IT(&hadc1);\n  HAL_Delay(9);\n  HAL_ADC_Stop_IT(&hadc1);\n'+P('conv','conv'),{...ADC({continuous:true}),wires:[],nvic:{ADC1_2_IRQn:{enabled:true,priority:2}}}),14);
 add('adc it from a timer',f4('  HAL_ADC_Start_IT(&hadc1);\n  HAL_Delay(3);\n'+P('conv','conv')+'  HAL_TIM_Base_Start(&htim3);\n  HAL_Delay(6);\n'+P('conv','conv'),{...ADC({trigger:'T3_TRGO'}),peripherals:{ADC1:{enabled:true,trigger:'T3_TRGO'},TIM3:{enabled:true,prescaler:15999,period:0,trgo:'UPDATE'}}}),20);
 for(const mode of ['normal','circular'])add('adc dma '+mode,f4(P('dma','HAL_ADC_Start_DMA(&hadc1, (uint32_t *)vals, 6)')+P('again','HAL_ADC_Start_DMA(&hadc1, (uint32_t *)vals, 6)')+'  HAL_Delay(2);\n  HAL_ADC_Stop_DMA(&hadc1);\n  printf("%lu %u %u\\n", conv > 0, vals[0], vals[5]);\n',{...ADC({continuous:true}),dma:{ADC1:{mode}}}));
 for(const [id,init]of [['adc channel',RANK('ADC_CHANNEL_5',1)],['adc rank',RANK('ADC_CHANNEL_0',2)],['adc sampling',RANK('ADC_CHANNEL_0',1,'9')]])bad(id,f4(init,ADC()));
 bad('adc resolution',f4('',{...ADC(),raw:c=>c.replace('ADC_RESOLUTION_12B','1')}));
 // ---- the F103RB
 const F1ADC={pins:{PA0:pin('ADC1_IN0')},peripherals:{ADC1:{enabled:true}},wires:[wire('a','PA0','3V3')],globals:'ADC_ChannelConfTypeDef cc;'};
 add('f103 adc',f1(P('cal','HAL_ADCEx_Calibration_Start(&hadc1)')+'  HAL_ADC_Start(&hadc1);\n'+GET,F1ADC));add('f103 outputs',f1('  HAL_GPIO_WritePin(GPIOA, GPIO_PIN_5, GPIO_PIN_SET);\n',{pins:{PA5:pin('GPIO_Output'),PB0:pin('GPIO_Input',{pull:'PULLDOWN'})}}));
 add('f103 uart',f1(P('tx','HAL_UART_Transmit(&huart2, tx, 8, 100)'),UART));
 add('f103 remapped uart',f1(P('tx','HAL_UART_Transmit(&huart1, tx, 8, 100)'),LOOPED));bad('f103 remap missing',f1('',{...LOOPED,raw:c=>c.replace(/ *__HAL_AFIO_REMAP_USART1_ENABLE\(\);\n/g,'')}));bad('f103 afio clock',f1('  __HAL_AFIO_REMAP_USART1_ENABLE();\n',{raw:c=>c.replace(/ *__HAL_RCC_AFIO_CLK_ENABLE\(\);\n/g,'')}));
 for(const [id,call]of [['f103 overdrive','HAL_PWREx_EnableOverDrive()'],['f103 timer clock','__HAL_RCC_TIM8_CLK_ENABLE()'],['f103 i2c3','__HAL_RCC_I2C3_CLK_ENABLE()'],['f103 port h','__HAL_RCC_GPIOH_CLK_ENABLE()'],['f103 basic timer','__HAL_RCC_TIM6_CLK_ENABLE()']])bad(id,f1(`  ${call};\n`));
 bad('f103 jtag pin',f1('',{pins:{PB3:pin('GPIO_Output')},raw:c=>c.replace(/ *__HAL_AFIO_REMAP_SWJ_NOJTAG\(\);\n/g,'')}));
 return list;
}
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
export function halTrace(make,ms,typed){
 let r,error=null,hash=2166136261;const marks=[],events=[];
 try{r=run(make(),{trace:e=>events.push(`${Math.round(e.micros)} ${e.protocol} ${e.message}`)});for(let t=1;t<=ms;t++){if(typed[t])r.s.inject(...typed[t]);advance(r.s,t,1);hash=mix(hash,JSON.stringify(r.s.runtime.gpio)+'|'+r.s.runtime.steps+'|'+r.s.runtime.microTime+'|'+(r.s.buses.vcpOutput??''));if(t%3===0)marks.push([r.output.length,r.warnings.length,hash]);}}
 catch(e){error=String(e?.message??e);}
 return {error,output:r?.output??null,warnings:r?.warnings??null,marks,events,sent:r?.s.buses.vcpOutput??null};
}
if(process.argv[2]&&/hal-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms,typed]of halPrograms())traces[id]=halTrace(make,ms,typed);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript HAL adapter (src/hal.js, src/hal-dma.js of 1.63.72).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
