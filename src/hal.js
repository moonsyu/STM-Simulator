import {CatalogPeripherals,CATALOG_HAL_CONSTANTS} from './catalog-peripherals.js';
import {TIMER_IDS,CHANNEL_TIMER_IDS,timerAf,timerIrq,timerCcIrq,timerOfIrq} from './timer-config.js';
import {HalTimers} from './hal-timers.js';
import {validateMcu,configProblems,irqForPin,IRQ_NAMES} from './mcu-config.js';
import {BusDevices} from './buses.js';
import {SERIAL_IDS,isSerial,serialAf,serialFunction} from './serial-config.js';
import {formatPrintf,stringCall} from './hal-stdio.js';
import {Nvic,NVIC_CONSTANTS,IRQ_NUMBERS,SYSTICK} from './hal-nvic.js';
import {HalDma,DMA_CONSTANTS} from './hal-dma.js';
import {HalUsart,USART_CONSTANTS} from './hal-usart.js';
import {HalDcmi,DCMI_CONSTANTS} from './hal-dcmi.js';
import {HalStorage,STORAGE_CONSTANTS} from './hal-storage.js';
import {HalRtc,RTC_CONSTANTS,RTC_F1_CONSTANTS,RTC_F4_ONLY} from './hal-rtc.js';
import {HalDac,DAC_HAL_CONSTANTS} from './hal-dac.js';
import {HalCan,CAN_HAL_CONSTANTS} from './hal-can.js';
import {HalWdg,WDG_CONSTANTS,WDG_F4_ONLY,powerOnFlags} from './hal-wdg.js';
import {I2C_IDS,SPI_IDS,isI2c,isSpi,busAf} from './bus-config.js';
import {familyProfile,remapFor,irqNamesOf} from './mcu-family.js';
import {clockFrequencies} from './clock-tree.js';

/** HCLK of a validated MCU configuration: what SystemCoreClock and HAL_RCC_GetHCLKFreq give. */
export function coreClockHz(config){return config.clock?Math.round(clockFrequencies(config.family,config.clock).hclk):config.timerClockHz;}
export const HAL_CONSTANTS={...CATALOG_HAL_CONSTANTS,stdin:0,stdout:1,stderr:2,_IOFBF:0,_IOLBF:1,_IONBF:2,EOF:-1,PWR_MAINREGULATOR_ON:0,PWR_LOWPOWERREGULATOR_ON:1,PWR_SLEEPENTRY_WFI:1,PWR_SLEEPENTRY_WFE:2,HAL_OK:0,HAL_ERROR:1,HAL_BUSY:2,HAL_TIMEOUT:3,HAL_MAX_DELAY:4294967295,
  GPIO_PIN_RESET:0,GPIO_PIN_SET:1,GPIO_MODE_INPUT:0,GPIO_MODE_OUTPUT_PP:1,GPIO_MODE_OUTPUT_OD:17,GPIO_MODE_AF_PP:2,GPIO_MODE_AF_OD:18,GPIO_MODE_ANALOG:3,
  GPIO_MODE_IT_RISING:0x10110000,GPIO_MODE_IT_FALLING:0x10210000,GPIO_MODE_IT_RISING_FALLING:0x10310000,GPIO_NOPULL:0,GPIO_PULLUP:1,GPIO_PULLDOWN:2,
  GPIO_SPEED_FREQ_LOW:0,GPIO_SPEED_FREQ_MEDIUM:1,GPIO_SPEED_FREQ_HIGH:2,GPIO_SPEED_FREQ_VERY_HIGH:3,
  ENABLE:1,DISABLE:0,RESET:0,SET:1,UART_WORDLENGTH_8B:0,UART_WORDLENGTH_9B:4096,UART_STOPBITS_1:0,UART_STOPBITS_2:8192,UART_PARITY_NONE:0,UART_PARITY_EVEN:1024,UART_PARITY_ODD:1536,UART_MODE_TX_RX:12,UART_MODE_RX:4,UART_MODE_TX:8,UART_HWCONTROL_NONE:0,UART_OVERSAMPLING_16:0,
  I2C_ADDRESSINGMODE_7BIT:16384,I2C_ADDRESSINGMODE_10BIT:49152,I2C_DUTYCYCLE_2:0,I2C_DUTYCYCLE_16_9:16384,I2C_DUALADDRESS_DISABLE:0,I2C_GENERALCALL_DISABLE:0,I2C_NOSTRETCH_DISABLE:0,I2C_NOSTRETCH_ENABLE:128,I2C_MEMADD_SIZE_8BIT:1,I2C_MEMADD_SIZE_16BIT:16,
  SPI_MODE_MASTER:260,SPI_MODE_SLAVE:0,SPI_DIRECTION_2LINES:0,SPI_DATASIZE_8BIT:0,SPI_DATASIZE_16BIT:2048,SPI_POLARITY_LOW:0,SPI_POLARITY_HIGH:2,SPI_PHASE_1EDGE:0,SPI_PHASE_2EDGE:1,SPI_NSS_SOFT:512,SPI_FIRSTBIT_MSB:0,SPI_FIRSTBIT_LSB:128,SPI_TIMODE_DISABLE:0,SPI_CRCCALCULATION_DISABLE:0,
  ADC_RESOLUTION_12B:0,ADC_DATAALIGN_RIGHT:0,ADC_SCAN_DISABLE:0,ADC_SOFTWARE_START:0,ADC_EXTERNALTRIGCONVEDGE_NONE:0,ADC_EXTERNALTRIGCONVEDGE_RISING:0x10000000,ADC_EXTERNALTRIGCONV_T2_TRGO:0x06000000,ADC_EXTERNALTRIGCONV_T3_TRGO:0x08000000,ADC_EXTERNALTRIGCONV_T8_TRGO:0x0E000000,ADC_EOC_SINGLE_CONV:1,ADC_CLOCK_SYNC_PCLK_DIV4:65536,ADC_SAMPLETIME_3CYCLES:0,ADC_SAMPLETIME_480CYCLES:7,
  TIM_FLAG_UPDATE:1,TIM_IT_UPDATE:1,TIM_FLAG_CC1:2,TIM_FLAG_CC2:4,TIM_FLAG_CC3:8,TIM_FLAG_CC4:16,TIM_IT_CC1:2,TIM_IT_CC2:4,TIM_IT_CC3:8,TIM_IT_CC4:16,
  TIM_COUNTERMODE_UP:0,TIM_COUNTERMODE_DOWN:16,TIM_COUNTERMODE_CENTERALIGNED1:32,TIM_COUNTERMODE_CENTERALIGNED2:64,TIM_COUNTERMODE_CENTERALIGNED3:96,TIM_OCMODE_TIMING:0,TIM_OCMODE_ACTIVE:16,TIM_OCMODE_INACTIVE:32,TIM_OCMODE_TOGGLE:48,TIM_OCMODE_FORCED_INACTIVE:64,TIM_OCMODE_FORCED_ACTIVE:80,TIM_CLOCKDIVISION_DIV1:0,TIM_AUTORELOAD_PRELOAD_DISABLE:0,TIM_CLOCKSOURCE_INTERNAL:0,TIM_TRGO_RESET:0,TIM_TRGO_ENABLE:16,TIM_TRGO_UPDATE:32,TIM_MASTERSLAVEMODE_DISABLE:0,TIM_MASTERSLAVEMODE_ENABLE:128,TIM_OCMODE_PWM1:96,TIM_OCMODE_PWM2:112,TIM_OCPOLARITY_LOW:2,TIM_OCPOLARITY_HIGH:0,TIM_OCFAST_DISABLE:0,TIM_OPMODE_SINGLE:8,TIM_OPMODE_REPETITIVE:0,TIM_OCNPOLARITY_HIGH:0,TIM_OCNPOLARITY_LOW:8,TIM_OCIDLESTATE_RESET:0,TIM_OCIDLESTATE_SET:256,TIM_OCNIDLESTATE_RESET:0,TIM_OCNIDLESTATE_SET:512,TIM_OSSR_DISABLE:0,TIM_OSSR_ENABLE:2048,TIM_OSSI_DISABLE:0,TIM_OSSI_ENABLE:1024,TIM_LOCKLEVEL_OFF:0,TIM_BREAK_DISABLE:0,TIM_BREAK_ENABLE:4096,TIM_BREAKPOLARITY_LOW:0,TIM_BREAKPOLARITY_HIGH:8192,TIM_AUTOMATICOUTPUT_DISABLE:0,TIM_AUTOMATICOUTPUT_ENABLE:16384,TIM_CHANNEL_ALL:60,TIM_ICPOLARITY_RISING:0,TIM_ICPOLARITY_FALLING:2,TIM_ICPOLARITY_BOTHEDGE:10,TIM_ICSELECTION_DIRECTTI:1,TIM_ICSELECTION_INDIRECTTI:2,TIM_ICPSC_DIV1:0,TIM_ICPSC_DIV2:4,TIM_ICPSC_DIV4:8,TIM_ICPSC_DIV8:12,TIM_ENCODERMODE_TI1:1,TIM_ENCODERMODE_TI2:2,TIM_ENCODERMODE_TI12:3,HAL_TIM_ACTIVE_CHANNEL_1:1,HAL_TIM_ACTIVE_CHANNEL_2:2,HAL_TIM_ACTIVE_CHANNEL_3:4,HAL_TIM_ACTIVE_CHANNEL_4:8,HAL_TIM_ACTIVE_CHANNEL_CLEARED:0,
  RCC_OSCILLATORTYPE_HSI:2,RCC_OSCILLATORTYPE_HSE:1,RCC_OSCILLATORTYPE_LSE:4,RCC_OSCILLATORTYPE_LSI:8,RCC_HSI_ON:1,RCC_HSE_ON:1,RCC_HSE_BYPASS:5,RCC_LSE_ON:1,RCC_LSI_ON:1,RCC_HSICALIBRATION_DEFAULT:16,RCC_PLL_NONE:0,RCC_PLL_OFF:1,RCC_PLL_ON:2,RCC_PLLSOURCE_HSI:0,RCC_PLLSOURCE_HSE:1,RCC_PLLP_DIV2:2,RCC_PLLP_DIV4:4,RCC_PLLP_DIV6:6,RCC_PLLP_DIV8:8,
  RCC_CLOCKTYPE_HCLK:2,RCC_CLOCKTYPE_SYSCLK:1,RCC_CLOCKTYPE_PCLK1:4,RCC_CLOCKTYPE_PCLK2:8,RCC_SYSCLKSOURCE_PLLCLK:2,RCC_SYSCLKSOURCE_HSI:0,RCC_SYSCLK_DIV1:1,RCC_HCLK_DIV1:1,RCC_HCLK_DIV2:2,RCC_HCLK_DIV4:4,PWR_REGULATOR_VOLTAGE_SCALE1:1,PWR_REGULATOR_VOLTAGE_SCALE2:2,PWR_REGULATOR_VOLTAGE_SCALE3:3,
  FLASH_LATENCY_0:0,FLASH_LATENCY_1:1,FLASH_LATENCY_2:2,FLASH_LATENCY_3:3,FLASH_LATENCY_4:4,FLASH_LATENCY_5:5,...NVIC_CONSTANTS,
  HAL_UART_STATE_RESET:0,HAL_UART_STATE_READY:0x20,HAL_UART_STATE_BUSY:0x24,HAL_UART_STATE_BUSY_TX:0x21,HAL_UART_STATE_BUSY_RX:0x22,HAL_UART_STATE_BUSY_TX_RX:0x23,
  HAL_UART_ERROR_NONE:0,HAL_UART_ERROR_PE:1,HAL_UART_ERROR_NE:2,HAL_UART_ERROR_FE:4,HAL_UART_ERROR_ORE:8,HAL_UART_ERROR_DMA:16
};
Object.assign(HAL_CONSTANTS,DMA_CONSTANTS,USART_CONSTANTS,DCMI_CONSTANTS,STORAGE_CONSTANTS,RTC_CONSTANTS,DAC_HAL_CONSTANTS,WDG_CONSTANTS,CAN_HAL_CONSTANTS);
for(const port of ['A','B','C','D','H'])HAL_CONSTANTS['GPIO'+port]='GPIO'+port;
for(let i=0;i<16;i++)HAL_CONSTANTS['GPIO_PIN_'+i]=1<<i;
HAL_CONSTANTS.GPIO_PIN_All=65535;
for(let i=0;i<16;i++)HAL_CONSTANTS['ADC_CHANNEL_'+i]=i;
for(let i=1;i<=4;i++)HAL_CONSTANTS['TIM_CHANNEL_'+i]=(i-1)*4;
for(const n of [2,4,8,16,32,64,128,256])HAL_CONSTANTS['SPI_BAUDRATEPRESCALER_'+n]=Math.log2(n)-1;
for(const id of [...SERIAL_IDS,...I2C_IDS,...SPI_IDS,'ADC1',...TIMER_IDS,...IRQ_NAMES])HAL_CONSTANTS[id]=id;
for(const id of CHANNEL_TIMER_IDS)HAL_CONSTANTS[`GPIO_AF${timerAf(id)}_${id}`]=timerAf(id);
for(const id of SERIAL_IDS)HAL_CONSTANTS[`GPIO_AF${serialAf(id)}_${id}`]=serialAf(id);
for(const [name,n]of [['GPIO_AF12_SDIO',12],['GPIO_AF13_DCMI',13],['GPIO_AF4_I2C1',4],['GPIO_AF5_SPI1',5],['GPIO_AF4_I2C2',4],['GPIO_AF4_I2C3',4],['GPIO_AF5_SPI2',5],['GPIO_AF7_SPI2',7],['GPIO_AF6_SPI3',6],['GPIO_AF5_SPI3',5],['GPIO_AF7_SPI3',7],['GPIO_AF1_TIM2',1]])HAL_CONSTANTS[name]=n;
// STM32F1 HAL names (stm32f1xx_hal_*.h). F4-only names are dropped so F1 code cannot use them by mistake.
const F4_ONLY=/^(GPIO_AF\d+_|GPIO_SPEED_FREQ_VERY_HIGH$|GPIOH$|DMA2|DMA\d_Stream|DMA_CHANNEL_|DMA_FIFO|DMA_[MP]BURST|DMA_PFCTRL$|DMA_IT_(DME|FE)$|HAL_DMA_XFER_M1|SDIO|DCMI|HAL_SD_|SD_|RCC_PLLP_|PWR_REGULATOR|ADC_CLOCK_SYNC|ADC_RESOLUTION|ADC_EOC_|ADC_EXTERNALTRIGCONVEDGE|ADC_SAMPLETIME_\d+CYCLES$|ADC_CHANNEL_(18|VBAT)$|ADC_IRQn$|UART[45]|USART6|TIM5|I2S|PLLI2S|DAC|HAL_DAC_|I2C3|SPI3|TIM8|CAN2|ADC_EXTERNALTRIGCONV_T[28]_TRGO$)/;
const F1_CONSTANTS={GPIO_SPEED_FREQ_LOW:2,GPIO_SPEED_FREQ_MEDIUM:1,GPIO_SPEED_FREQ_HIGH:3,GPIO_MODE_AF_INPUT:0,
  RCC_PLLSOURCE_HSI_DIV2:0,RCC_PLLSOURCE_HSE:0x10000,RCC_HSE_PREDIV_DIV1:0,RCC_HSE_PREDIV_DIV2:0x20000,RCC_PERIPHCLK_RTC:1,RCC_PERIPHCLK_ADC:2,RCC_PERIPHCLK_USB:0x10,
  RCC_ADCPCLK2_DIV2:0,RCC_ADCPCLK2_DIV4:0x4000,RCC_ADCPCLK2_DIV6:0x8000,RCC_ADCPCLK2_DIV8:0xC000,
  ADC_SCAN_DISABLE:0,ADC_SCAN_ENABLE:0x100,ADC_EXTERNALTRIGCONV_T3_TRGO:0x80000,ADC_SOFTWARE_START:0xE0000,ADC_DATAALIGN_LEFT:0x800,ADC_CHANNEL_TEMPSENSOR:16,ADC_CHANNEL_VREFINT:17,
  ...Object.fromEntries(['1CYCLE_5','7CYCLES_5','13CYCLES_5','28CYCLES_5','41CYCLES_5','55CYCLES_5','71CYCLES_5','239CYCLES_5'].map((n,i)=>['ADC_SAMPLETIME_'+n,i])),
  ...Object.fromEntries(Array.from({length:16},(_,i)=>['ADC_REGULAR_RANK_'+(i+1),i+1])),
  ...Object.fromEntries(Array.from({length:15},(_,i)=>['RCC_PLL_MUL'+(i+2),i<<18])),...RTC_F1_CONSTANTS};
for(const name of [...familyProfile('STM32F103RB').dmaUnits,...irqNamesOf('STM32F103RB'),'AFIO'])F1_CONSTANTS[name]=name;
const constantsByFamily=new Map();
/** Constants the C source of a project may use (its family's HAL names). */
export function halConstantsFor(family){
  if(familyProfile(family).pinMux!=='remap')return HAL_CONSTANTS;
  if(!constantsByFamily.has(family))constantsByFamily.set(family,{...Object.fromEntries(Object.entries(HAL_CONSTANTS).filter(([k])=>!F4_ONLY.test(k)&&!RTC_F4_ONLY.test(k)&&!WDG_F4_ONLY.test(k))),...F1_CONSTANTS});
  return constantsByFamily.get(family);
}

const int=(value,min,max,label)=>{if(!Number.isInteger(value)||value<min||value>max)throw new Error(`${label}: ${min}~${max} 범위의 정수가 필요합니다.`);return value;};
// IRQs that existed before the Pinout NVIC table grew; they still require the Pinout NVIC switch.
const PINOUT_IRQS=new Set(['EXTI0_IRQn','EXTI1_IRQn','EXTI2_IRQn','EXTI3_IRQn','EXTI4_IRQn','EXTI9_5_IRQn','EXTI15_10_IRQn',...SERIAL_IDS.map(id=>id+'_IRQn'),...TIMER_IDS.flatMap(id=>[timerIrq(id),timerIrq(id,true),timerCcIrq(id)])]);
const isIterator=v=>v&&typeof v.next==='function'&&typeof v[Symbol.iterator]==='function';
export class HalAdapter {
  constructor(config,buses,{session}={}){this.config=validateMcu(config);/* Clock Configuration: bus clocks from the tree (null: the single APB1 timer clock). */this.clocks=this.config.clock?clockFrequencies(this.config.family,this.config.clock):null;this.family=familyProfile(this.config.family);this.f1=this.family.pinMux==='remap';this.remaps=new Set();this.afio=false;this.adcIrq=this.f1?'ADC1_2_IRQn':'ADC_IRQn';this.slave={i2cRx:null,i2cTx:null,spiJob:null,i2cOn:false,i2cHeld:[],spiHeld:[]};const errors=configProblems(this.config);if(errors.length)throw new Error(errors.join('\n'));this.buses=buses;this.nvic=new Map();this.pending=[];this.extiPending=0;this.serials=new Map();this.handles=new Map();this.timerModel=new HalTimers(this);this.adc=new Map();this.latches=new Map();this.priorities=new Map();this.initializedGpio=new Set();this.catalog=new CatalogPeripherals(this);this.nvicModel=new Nvic(this);this.subPriorities=new Map();this.noticeIrq=new Set();this.session=session;this.dma=new HalDma(this);this.usart=new HalUsart(this);this.camera=new HalDcmi(this);this.storage=new HalStorage(this);this.rtc=new HalRtc(this);this.dac=new HalDac(this);this.wdg=new HalWdg(this);this.can=new HalCan(this);this.extensions=[this.dma,this.usart,this.camera,this.storage,this.rtc,this.dac,this.wdg,this.can];/* RCC_CSR reset flags (power-on until a reset passes them on: inheritReset). */this.resetFlags=powerOnFlags(this.f1);this.resetCause=null;this.busState=new Map();this.activeBus={I2C:null,SPI:null};}
  // After a reset the new HAL keeps the flags not cleared yet, plus PIN and the reset's own cause (software unless a watchdog).
  inheritReset(old){this.resetFlags=new Set([...old.resetFlags,26,old.resetCause??28]);}
  get active(){return this.nvicModel.active;}
  // The virtual CAN node of the serial monitor (hal-can.js; feature 65): what it heard, and a line typed for it.
  canOutput(){return this.can.output;}
  canSend(text,r){return this.can.send(text,r);}
  uart(id){
    if(!isSerial(id))throw new Error(`지원하지 않는 UART 인스턴스: ${id}`);
    if(!this.serials.has(id)){const bus=id==='USART2'?this.buses:new BusDevices(this.buses.project,this.buses.getResult,this.buses.trace);bus.uart.instance=id;bus.received=this.buses.received;bus.signals=this.buses.signals;bus.noise=this.buses.noise;if(bus!==this.buses){bus.peers=(...a)=>this.buses.peers?.(...a);bus.wireless=this.buses.wireless;}this.serials.set(id,{bus,rx:null,tx:null});}
    return this.serials.get(id);
  }
  uartWrite(channel,bytes,r){const before=channel.bus.uart.queue.length;channel.bus.call('Serial1.write',[r.array(bytes),bytes.length],r);r.api.uart?.({instance:channel.bus.uart.instance,direction:'TX',bytes,micros:r.microTime});for(const byte of channel.bus.uart.queue.slice(before))r.event(byte.at/1000,()=>{});}
  // Reads one received byte through the RX wire model: channel.rxError holds FE/PE/NE of that frame.
  uartRead(channel,r){
    const u=channel.bus.uart,item=u.queue.find(x=>x.at<=r.microTime+1e-6),raw=channel.bus.call('Serial1.read',[],r);channel.rxError=0;if(raw<0)return raw;
    const f=channel.bus.uartRx(raw,item.at-1e7/u.baud),value=f.value;channel.rxError=(f.pe?1:0)|(f.ne?2:0)|(f.fe?4:0);
    r.api.uart?.({instance:u.instance,direction:'RX',bytes:[value],micros:r.microTime,...(channel.rxError?{error:channel.rxError}:{})});return value;
  }
  // UART error interrupt: ErrorCode is accumulated and HAL_UART_ErrorCallback runs from the USART IRQ.
  uartError(r,id,handle,code){const h=r.get(r.pointerCell(handle));if(h?.fields?.ErrorCode)h.fields.ErrorCode.value|=code;const hal=this;this.queue(id+'_IRQn',function*(){yield* hal.userCall(r,'HAL_UART_ErrorCallback',[handle]);if(h?.fields?.ErrorCode)h.fields.ErrorCode.value=0;},id+':error');}
  field(object,key){if(object?.kind!=='struct'||!Object.hasOwn(object.fields,key))throw new Error(`HAL 구조체 필드 오류: ${key}`);return object.fields[key].value;}
  handle(ptr,r,type){const h=r.get(r.pointerCell(ptr));if(h?.type!==type+'_HandleTypeDef')throw new Error(`${type} 핸들 포인터가 필요합니다.`);const id=this.field(h,'Instance');if(!this.config.peripherals[id]?.enabled)throw new Error(`${id}: Pinout & Configuration에서 주변장치를 활성화하세요.`);return {h,id,init:this.field(h,'Init')};}
  requireHandle(ptr,r,type){const x=this.handle(ptr,r,type);if(this.handles.get(x.id)!==x.h)throw new Error(`${x.id}: HAL 초기화가 필요합니다.`);if(type==='I2C'||type==='SPI')this.selectBus(type,x.id,r);return x;}
  // The circuit has one I2C and one SPI engine: a transfer on another instance (hi2c2 after hi2c1) moves it to that
  // instance's pins and speed first. Transfers are sequential, so each instance sees only its own devices.
  selectBus(type,id,r){
    const s=this.busState.get(id);if(!s||this.activeBus[type]===id)return;this.activeBus[type]=id;
    if(type==='I2C'){this.buses.i2cId=id;this.buses.call('Wire.begin',[this.pinFor(id+'_SDA'),this.pinFor(id+'_SCL')],r);this.buses.call('Wire.setClock',[s.clock],r);return;}
    this.buses.spiId=id;this.buses.call('SPI.setPins',[this.pinFor(id+'_MOSI'),this.config.peripherals[id]?.direction==='TX_ONLY'?null:this.pinFor(id+'_MISO'),this.pinFor(id+'_SCK')],r);this.spiSlaveMode=s.slave;
    // A slave leaves SCK and MOSI to the master; it drives only MISO.
    if(s.slave)this.buses.beginPins(r,[this.buses.spi.miso],[this.buses.spi.mosi,this.buses.spi.sck]);
    else{this.buses.call('SPI.begin',[],r);this.buses.call('SPI.setClock',[s.clock],r);}
  }
  pinFor(fn){const pin=Object.keys(this.config.pins).find(p=>this.config.pins[p].function===fn);if(!pin)throw new Error(`${fn}: 핀을 지정하세요.`);return pin;}
  pins(port,mask){if(!this.family.ports.some(p=>'GPIO'+p===port))throw new Error(`GPIO 포트를 확인하세요 (${this.family.ports.map(p=>'GPIO'+p).join(', ')}).`);int(mask,1,65535,'GPIO 핀 마스크');return Array.from({length:16},(_,i)=>i).filter(i=>mask&(1<<i)).map(i=>'P'+port.at(-1)+i);}
  configured(pin){const p=this.config.pins[pin];if(!p||['Reset','Reserved'].includes(p.function))throw new Error(`${pin}: Pinout에서 핀을 활성화하세요.`);return p;}
  callback(r,name,args=[]){if(r.program.functions[name])r.runCallback({name,args});}
  // User callback as a nested call of the current (ISR) context, so it may loop, delay or be preempted.
  *userCall(r,name,args=[]){if(r.program.functions[name])return yield* r.invoke(name,args);return 0;}
  queue(irq,callback,key=irq){
    if(this.pending.some(j=>j.key===key))return;this.pending.push({irq,callback,key});if(this.pending.length>256)throw new Error('HAL 인터럽트 대기열 한도를 넘었습니다.');
    if(!this.nvic.has(irq)&&!this.warnedIrq?.has(irq)&&this.noticeIrq?.has(irq)){(this.warnedIrq??=new Set()).add(irq);this.runtime?.warn(`[NVIC] ${irq}가 활성화되지 않아 ${key} 완료 콜백이 대기 중입니다. NVIC에서 ${irq}를 켜세요.`);}
  }
  *runJob(r,job){const it=job.callback?.();if(isIterator(it))yield* it;}
  // Called from HAL_xxx_IRQHandler inside a user IRQ handler: run that IRQ's pending jobs.
  *drain(r,irq,match=()=>true){for(let n=0;n<64;n++){const job=this.pending.find(j=>j.irq===irq&&match(j));if(!job)return 0;this.pending.splice(this.pending.indexOf(job),1);yield* this.runJob(r,job);}return 0;}
  dispatch(r,irq,jobs){
    const hal=this,handler=irq.replace(/_IRQn$/,'_IRQHandler'),nvic=this.nvicModel;nvic.active.push(irq);nvic.updateTick(r);
    const body=(function*(){
      if(r.program.functions[handler]){yield* r.invoke(handler,[]);for(const j of jobs){const i=hal.pending.indexOf(j);if(i>=0)hal.pending.splice(i,1);}}
      else for(const j of jobs){const i=hal.pending.indexOf(j);if(i<0)continue;hal.pending.splice(i,1);yield* hal.runJob(r,j);}
    })();
    return r.enterIsr(body,{irq,name:handler,exit:()=>{const k=nvic.active.lastIndexOf(irq);if(k>=0)nvic.active.splice(k,1);nvic.updateTick(r);}});
  }
  preempt(r){if(!this.pending.length||r.atomic)return false;const nvic=this.nvicModel,exec=nvic.exec(r);return this.pending.some(j=>this.nvic.has(j.irq)&&!nvic.active.includes(j.irq)&&nvic.group(j.irq)<exec);}
  poll(r){
    this.timerModel.observe(r);
    for(const [id,channel]of this.serials){
      // Overrun (with the wire error model enabled): bytes arriving while nobody reads RDR are lost;
      // the next IT/DMA reception reports HAL_UART_ERROR_ORE and is aborted like the real HAL.
      if(this.buses.noise?.cfg.enabled&&channel.bus.uart.ready){
        const u=channel.bus.uart,avail=u.queue.filter(x=>x.at<=r.microTime+1e-6);
        if(!channel.rx&&!channel.rxDma&&avail.length>=2){u.queue=u.queue.filter(x=>x===avail[0]||!avail.includes(x));channel.ore=true;}
        const job=channel.rx??channel.rxDma;if(job&&channel.ore){channel.ore=false;if(channel.rxDma)this.dma.stop(channel.rxDma.link.st);channel.rx=null;channel.rxDma=null;const h=r.get(r.pointerCell(job.handle));if(h.fields.RxState)h.fields.RxState.value=0x20;this.uartError(r,id,job.handle,8);continue;}
      }
      if(channel.tx&&channel.tx.at<=r.microTime+1e-6){const job=channel.tx;channel.tx=null;this.queue(id+'_IRQn',()=>this.userCall(r,'HAL_UART_TxCpltCallback',[job.handle]),id+':tx');}
      if(channel.rx){const job=channel.rx;while(job.index<job.count&&channel.bus.call('Serial1.available',[],r)>0){r.set(r.pointerCell(job.buffer,job.index++),this.uartRead(channel,r));if(channel.rxError)this.uartError(r,id,job.handle,channel.rxError);}
        if(job.index===job.count){channel.rx=null;this.queue(id+'_IRQn',()=>this.userCall(r,'HAL_UART_RxCpltCallback',[job.handle]),id+':rx');}}
    }
    for(const ext of this.extensions)ext.poll?.(r);
    this.nvicModel.updateTick(r);
    if(r.atomic)return;
    // Highest priority first (encoded priority, then IRQ number). Only jobs pending at entry form
    // this batch; a job queued by a callback waits for the next poll. Each dispatch may nest.
    const batch=new Set(this.pending),nvic=this.nvicModel;
    while(true){
      const exec=nvic.exec(r);let next;
      for(const job of this.pending)if(batch.has(job)&&this.nvic.has(job.irq)&&!nvic.active.includes(job.irq)&&nvic.group(job.irq)<exec&&(!next||nvic.order(job.irq,next.irq)<0))next=job;
      if(!next)break;
      const jobs=this.pending.filter(j=>j.irq===next.irq&&batch.has(j));jobs.forEach(j=>batch.delete(j));
      if(this.dispatch(r,next.irq,jobs)==='paused')break;
    }
  }
  // ADC conversion time: (sampling + 12) ADC clocks, ADCCLK = PCLK2 / prescaler (PCLK2 = configured clock).
  // F1: sample time + 12.5 cycles at PCLK2 / ADC prescaler (PCLK2 = SYSCLK = timer clock here).
  adcConversionUs(sampling){if(this.f1)return ([1.5,7.5,13.5,28.5,41.5,55.5,71.5,239.5][sampling??0]+12.5)*(this.adcDiv??2)*1e6/(this.clocks?.pclk2??this.config.timerClockHz);const s=this.adc.get('ADC1'),cycles=[3,15,28,56,84,112,144,480][sampling??0]+12;return cycles*(s?.prescaler??4)*1e6/this.config.timerClockHz;}
  // Internal channels: 16 temperature sensor (25 °C), 17 VREFINT (1.21 V), 18 VBAT/4 (3.0 V).
  adcRead(channel,r){if(channel===16)return Math.round(.76/3.3*4095);if(channel===17)return Math.round(1.21/3.3*4095);if(channel===18)return Math.round(.75/3.3*4095);return r.call('analogRead',[this.pinFor('ADC1_IN'+channel)]);}
  declareGlobals(r){for(const ext of this.extensions)ext.declareGlobals?.(r);}
  update(result,micros){for(const ext of this.extensions)ext.update?.(result,micros);}
  *pollCounter(name,args,r){yield .002;r.steps=0;return this.call(name,args,r);}
  invoke(name,args,r){
    this.runtime=r;
    // <stdio.h> through the project's own newlib hooks, as on the board (feature 44).
    if((name==='printf'||name==='puts'||name==='putchar')&&!this.inStdio&&this.stdoutHook(r))return this.stdout(name,args,r);
    if(name==='fflush')return this.stdout(name,args,r);
    if(name==='setvbuf'){this.unbuffered=args[2]===2;return (function*(){return 0;})();}
    if(name==='scanf'||name==='getchar')return this.stdin(name,args,r);
    if(name==='HAL_I2S_Transmit')return this.catalog.transmit(args,r);
    if(name==='HAL_GPIO_EXTI_IRQHandler')return this.extiHandler(r,args[0]);
    if(name==='HAL_UART_IRQHandler'){const {id}=this.requireHandle(args[0],r,'UART');return this.drain(r,id+'_IRQn');}
    // An advanced timer serves its update and capture/compare vectors with the same call: the running handler's own line.
    if(name==='HAL_TIM_IRQHandler'){const {id}=this.requireHandle(args[0],r,'TIM'),now=this.nvicModel.active.at(-1);return this.drain(r,timerOfIrq(now)===id?now:timerIrq(id,this.f1));}
    if(name==='NVIC_SystemReset'||name==='HAL_NVIC_SystemReset')return (function*(){r.warn('[NVIC] 시스템 리셋: 프로그램을 처음부터 다시 실행합니다.');yield {kind:'reset'};})();
    for(const ext of this.extensions){const it=ext.invoke?.(name,args,r);if(it)return it;}
    if(name==='__HAL_TIM_GET_COUNTER'&&this.buses.project.components.some(p=>p.type==='catalog_singlewire'))return this.pollCounter(name,args,r);
    // __WFI / Sleep mode: the core stops until an interrupt; SysTick wakes it within a millisecond.
    if(name==='__WFI'||name==='__WFE'||name==='HAL_PWR_EnterSLEEPMode')return this.blocking('HAL_Delay',[1],r);
    if(name==='HAL_Delay'||name==='HAL_UART_Transmit'||name==='HAL_UART_Receive'||name==='HAL_I2C_Slave_Receive'||name==='HAL_I2C_Slave_Transmit'||this.spiSlaveMode&&['HAL_SPI_Transmit','HAL_SPI_Receive','HAL_SPI_TransmitReceive'].includes(name))return this.blocking(name,args,r);
    return null;
  }
  // ---- this board as the I2C / SPI slave of another STM32 board (stm32-boards.js connects the buses).
  armSlave(name,[ptr,first,second,third],r,interrupt){
    const i2c=name.includes('I2C'),both=name.startsWith('HAL_SPI_TransmitReceive'),{id:busId}=this.requireHandle(ptr,r,i2c?'I2C':'SPI');
    if(i2c&&busId!=='I2C1')throw new Error(`${busId}: 내장 해석기의 I2C 슬레이브는 I2C1만 지원합니다. ARM GCC 시뮬레이터로 실행하세요.`);
    if(i2c&&!this.i2cOwn)throw new Error('I2C1: 슬레이브로 쓰려면 hi2c1.Init.OwnAddress1에 주소(7비트 주소 << 1)를 넣으세요.');
    if(!i2c&&!this.spiSlaveMode)throw new Error(`${name}: 이 시뮬레이터의 SPI 인터럽트 전송은 슬레이브(SPI_MODE_SLAVE)에서만 지원합니다.`);
    const receive=name.includes('Receive'),transmit=name.includes('Transmit'),count=int(both?third:second,1,256,'전송 길이'),rx=both?second:receive?first:null;
    const job={handle:ptr,count,index:0,rx,tx:transmit?this.bytes(first,count,r):null,interrupt,done:false,irq:i2c?'I2C1_EV_IRQn':busId+'_IRQn',callback:i2c?(receive?'HAL_I2C_SlaveRxCpltCallback':'HAL_I2C_SlaveTxCpltCallback'):both?'HAL_SPI_TxRxCpltCallback':receive?'HAL_SPI_RxCpltCallback':'HAL_SPI_TxCpltCallback'};
    if(rx!=null)r.pointerCell(rx,count-1);
    const slot=i2c?(receive?'i2cRx':'i2cTx'):'spiJob';if(this.slave[slot])return null;job.slot=slot;this.slave[slot]=job;if(interrupt)this.noticeIrq.add(job.irq);
    if(i2c)this.slave.i2cOn=true;
    // What arrived between two calls: the bus waited (I2C clock stretching) or the shift register took it (SPI).
    const held=this.slave[i2c?'i2cHeld':'spiHeld'];
    if(rx!=null)while(held.length&&!job.done){const value=held.shift();r.set(r.pointerCell(rx,job.index),value);if(++job.index===count)this.finishSlave(job,r);}
    return job;
  }
  dropSlave(job){if(this.slave[job.slot]===job)this.slave[job.slot]=null;}
  finishSlave(job,r){
    job.done=true;this.dropSlave(job);if(!job.interrupt)return;
    this.queue(job.irq,()=>this.userCall(r,job.callback,[job.handle]),`${job.irq}:${job.slot}`);r.event(r.microTime/1000,()=>{});
  }
  i2cSlaveInfo(){return this.i2cOwn&&this.handles.has('I2C1')?{address:this.i2cOwn,sda:this.pinFor('I2C1_SDA'),scl:this.pinFor('I2C1_SCL')}:null;}
  // false is a NACK: the program has not listened yet, or the master sent more than was asked for.
  i2cSlaveReceive(bytes,r){
    const job=this.slave.i2cRx;if(!job){if(!this.slave.i2cOn||this.slave.i2cTx||this.slave.i2cHeld.length+bytes.length>256)return false;this.slave.i2cHeld.push(...bytes);return true;}
    for(const value of bytes){if(job.index>=job.count)return false;r.set(r.pointerCell(job.rx,job.index++),value);}
    if(job.index===job.count)this.finishSlave(job,r);return true;
  }
  i2cSlaveRequest(count,r){
    const job=this.slave.i2cTx,out=[];while(out.length<count)out.push(job&&job.index<job.count?job.tx[job.index++]:0xff);
    if(job&&job.index===job.count)this.finishSlave(job,r);return out;
  }
  spiSlaveInfo(){const s=this.buses.spi;return this.spiSlaveMode?{mosi:s.mosi,miso:s.miso,sck:s.sck}:null;}
  spiSlaveExchange(value,r){
    const job=this.slave.spiJob;if(!job){if(this.slave.spiHeld.length<256)this.slave.spiHeld.push(value);return 0xff;}
    const out=job.tx?job.tx[job.index]:0xff;if(job.rx!=null)r.set(r.pointerCell(job.rx,job.index),value);
    if(++job.index===job.count)this.finishSlave(job,r);return out;
  }
  // printf / puts / putchar go to the project's _write (or __io_putchar) when it has one: newlib calls it with the
  // text, and the lecture's _write sends it with HAL_UART_Transmit. The generated __io_putchar that only calls
  // ITM_SendChar keeps the direct path to the console (the same text, without a call per character).
  stdoutHook(r){
    const f=r.program.functions;if(f._write)return true;if(!f.__io_putchar)return false;
    this.itmPutchar??=JSON.stringify(f.__io_putchar).includes('ITM_SendChar');return !this.itmPutchar;
  }
  // stdout is line buffered, as newlib's is: the text goes out at a line end, when 1024 characters have gathered, on
  // fflush(stdout), with setvbuf(stdout, NULL, _IONBF, 0) at once, and before input is read.
  *stdout(name,args,r){
    const a=args[0];let text='',result=0;
    if(name==='printf'){text=formatPrintf(args,r);result=text.length;}
    else if(name==='puts'){if(args.length!==1)throw new Error('puts는 문자열 하나가 필요합니다.');text=r.format([a])+'\n';result=text.length;}
    else if(name==='putchar'){if(typeof a!=='number')throw new Error('putchar: 문자 값이 필요합니다.');text=String.fromCharCode(a&255);result=a&255;}
    this.stdoutText=(this.stdoutText||'')+text;
    const all=this.stdoutText.length,cut=name==='fflush'||this.unbuffered||all>=1024?all:this.stdoutText.lastIndexOf('\n')+1;
    yield* this.flushStdout(r,cut);
    return result;
  }
  *flushStdout(r,cut=(this.stdoutText||'').length){
    const text=(this.stdoutText||'').slice(0,cut);this.stdoutText=(this.stdoutText||'').slice(cut);
    if(!text||!this.stdoutHook(r))return;
    const bytes=[...new TextEncoder().encode(text)];this.inStdio=true;
    try{
      if(r.program.functions._write)for(let i=0;i<bytes.length;i+=128){const part=bytes.slice(i,i+128);yield* r.invoke('_write',[1,r.pointer(r.array(part)),part.length]);}
      else for(const byte of bytes)yield* r.invoke('__io_putchar',[byte]);
    }finally{this.inStdio=false;}
  }
  // One character of input from the project's _read (newlib asks for a buffer; the lecture's _read fills one
  // character with HAL_UART_Receive and echoes it) or __io_getchar. -1 when it gives nothing.
  *stdinChar(r){
    const f=r.program.functions;
    if(f._read){const buffer=r.pointer(r.array([0])),n=yield* r.invoke('_read',[0,buffer,1]);return typeof n==='number'&&n>0?r.get(r.pointerCell(buffer,0))&255:-1;}
    const c=yield* r.invoke('__io_getchar',[]);return typeof c==='number'&&c>=0?c&255:-1;
  }
  // scanf reads one line (up to Enter) and takes the values from it as sscanf does; getchar gives the next character.
  *stdin(name,args,r){
    const f=r.program.functions;
    if(!f._read&&!f.__io_getchar)throw new Error(`${name}: 입력을 받는 _read(또는 __io_getchar)가 프로젝트에 없습니다. USER CODE 0에 _read를 넣어 HAL_UART_Receive로 한 글자를 받게 하세요.`);
    if(r.atomic)throw new Error(`${name}: 인터럽트 콜백에서는 입력을 기다릴 수 없습니다.`);
    yield* this.flushStdout(r);
    if(name==='getchar'){if(this.stdinText){const c=this.stdinText.charCodeAt(0);this.stdinText=this.stdinText.slice(1);return c;}return yield* this.stdinChar(r);}
    let line=this.stdinText||'';this.stdinText='';
    while(!/[\r\n]/.test(line.replace(/^[\r\n ]+/,''))&&line.length<256){const c=yield* this.stdinChar(r);if(c<0)break;line+=String.fromCharCode(c);}
    line=line.replace(/^[\r\n ]+/,'');if(!line)return -1;
    return stringCall('sscanf',[line,...args],r);
  }
  *blocking(name,args,r){
    // In an interrupt callback only a transmit is possible (HAL polls the data register; no time passes here).
    if(r.atomic&&name!=='HAL_UART_Transmit')throw new Error(`${name}: 인터럽트 콜백에서 대기할 수 없습니다.`);
    if(name==='HAL_Delay'){if(args.length!==1)throw new Error('HAL_Delay(ms) 형식을 확인하세요.');int(args[0],0,3600000,'HAL_Delay');yield* this.delay(r,args[0]);return 0;}
    if(/I2C_Slave|HAL_SPI_/.test(name)){
      const both=name==='HAL_SPI_TransmitReceive',timeout=int(args[both?4:3],0,4294967295,'대기 시간'),job=this.armSlave(name,args,r,false),start=r.microTime/1000;
      if(!job)return 2;
      while(!job.done){const remaining=timeout-(r.microTime/1000-start);if(remaining<=1e-9){this.dropSlave(job);return 3;}yield Math.min(1,remaining);}
      return 0;
    }
    const [ptr,buffer,count,timeout]=args,{id}=this.requireHandle(ptr,r,'UART'),channel=this.uart(id);int(count,1,256,'UART 길이');int(timeout,0,4294967295,'UART timeout');const start=r.microTime/1000;
    if(name==='HAL_UART_Transmit'){
      if(channel.tx)return 2;const bytes=this.bytes(buffer,count,r),duration=count*10000/channel.bus.uart.baud;
      if(duration>timeout){if(timeout&&!r.atomic)yield timeout;return 3;}
      this.uartWrite(channel,bytes,r);if(!r.atomic)yield duration;return 0;
    }
    if(channel.rx)return 2;r.pointerCell(buffer,count-1);let index=0;
    while(index<count){while(index<count&&channel.bus.call('Serial1.available',[],r)>0)r.set(r.pointerCell(buffer,index++),this.uartRead(channel,r));if(index===count)return 0;const remaining=timeout-(r.microTime/1000-start);if(remaining<=1e-9)return 3;yield Math.min(1,remaining);}
    return 0;
  }
  // HAL_Delay polls HAL_GetTick(); when SysTick cannot preempt the current priority the tick never
  // advances and the real MCU hangs here. Emulate the hang (higher priority IRQs still run) and warn.
  *delay(r,ms){
    const nvic=this.nvicModel;nvic.updateTick(r);
    if(nvic.tickBlocked(r)){
      const irq=nvic.activeName(),tick=nvic.groupOfValue(nvic.tickEncoded);
      r.warn(irq?`[경고] ${irq}(선점 우선순위 ${nvic.group(irq)}) 안에서 HAL_Delay()를 호출했습니다. SysTick(우선순위 ${tick})이 이 인터럽트를 선점할 수 없어 HAL_GetTick()이 멈추고 실제 보드에서는 여기서 영원히 대기합니다. SysTick 우선순위를 더 높이거나(숫자를 작게) 콜백에서 지연을 제거하세요.`:`[경고] 인터럽트가 차단된 상태(__disable_irq/BASEPRI)에서 HAL_Delay()를 호출해 SysTick이 멈췄습니다. 실제 보드에서는 여기서 영원히 대기합니다.`);
      this.hung={irq:irq??null,at:r.microTime};while(true)yield Infinity;
    }
    yield Math.max(.001,ms);
  }
  *extiHandler(r,mask){
    int(mask,1,65535,'EXTI 마스크');
    for(const j of [...this.pending])if(j.exti&&(j.exti&mask))this.pending.splice(this.pending.indexOf(j),1);
    if(this.extiPending&mask){this.extiPending&=~mask;yield* this.userCall(r,'HAL_GPIO_EXTI_Callback',[mask]);}return 0;
  }
  bytes(buffer,count,r){int(count,1,256,'전송 길이');if(typeof buffer==='string'){if(count>buffer.length+1)throw new Error('문자열 범위를 벗어난 전송');return Array.from({length:count},(_,i)=>buffer.charCodeAt(i)||0);}return Array.from({length:count},(_,i)=>int(r.get(r.pointerCell(buffer,i)),0,255,'전송 바이트'));}
  // STM32F1 specifics: AFIO clock and remaps, JTAG release, ADC clock prescaler and calibration.
  callF1(name,[a],r){
    if(name==='__HAL_RCC_AFIO_CLK_ENABLE'){this.afio=true;return 0;}
    if(/^__HAL_AFIO_REMAP_\w+$/.test(name)){if(!this.afio)throw new Error(`${name}: 먼저 __HAL_RCC_AFIO_CLK_ENABLE()로 AFIO 클록을 켜세요.`);this.remaps.add(name);return 0;}
    if(name==='HAL_RCCEx_PeriphCLKConfig'){const cfg=r.get(r.pointerCell(a));if(this.field(cfg,'PeriphClockSelection')&2)this.adcDiv=[2,4,6,8][(this.field(cfg,'AdcClockSelection')>>14)&3];return 0;}
    if(name==='HAL_ADCEx_Calibration_Start'){const {id}=this.requireHandle(a,r,'ADC');this.adc.get(id).calibrated=true;return 0;}
    if(name==='HAL_RCC_GetPCLK1Freq')return this.clocks?Math.round(this.clocks.pclk1):this.config.timerClockHz>36000000?this.config.timerClockHz/2:this.config.timerClockHz;
    if(['HAL_PWREx_EnableOverDrive','__HAL_PWR_VOLTAGESCALING_CONFIG','HAL_PWREx_ControlVoltageScaling','__HAL_RCC_SYSCFG_CLK_ENABLE'].includes(name))throw new Error(`${name}: STM32F103에는 없는 기능입니다.`);
    return undefined;
  }
  // F1 pins: JTAG pins need SWJ_NOJTAG, remapped signals need their __HAL_AFIO_REMAP_* first, EXTI on B..D needs the AFIO clock.
  checkF1Pin(pin,p){
    if(['PD0','PD1'].includes(pin)&&!this.remaps.has('__HAL_AFIO_REMAP_PD01_ENABLE'))throw new Error(`${pin}: 리셋 후 OSC_IN/OSC_OUT 핀입니다. __HAL_AFIO_REMAP_PD01_ENABLE()을 먼저 호출하세요.`);
    if(this.family.jtagPins.includes(pin)&&!this.remaps.has('__HAL_AFIO_REMAP_SWJ_NOJTAG')&&!this.remaps.has('__HAL_AFIO_REMAP_SWJ_DISABLE'))throw new Error(`${pin}: 리셋 후 JTAG 핀입니다. __HAL_AFIO_REMAP_SWJ_NOJTAG()를 먼저 호출하세요 (SWD는 유지).`);
    const id=p.function.split('_')[0],options=this.family.remaps[id];
    if(options){
      const assigned=Object.fromEntries(Object.entries(this.config.pins).filter(([,q])=>q.function.startsWith(id+'_')).map(([name,q])=>[q.function.slice(id.length+1),name])),option=remapFor(this.family.id,id,assigned);
      if(option?.macro&&!this.remaps.has(option.macro))throw new Error(`${pin}: ${id} 신호가 리맵 핀에 있습니다. ${option.macro}()를 먼저 호출하세요.`);
      const wrong=options.find(o=>o.macro&&o!==option&&this.remaps.has(o.macro));if(wrong)throw new Error(`${pin}: ${wrong.macro}()가 ${id}를 다른 핀으로 옮겼습니다. Pinout의 핀 묶음과 맞추세요.`);
    }
    if(p.function==='GPIO_EXTI'&&pin[1]!=='A'&&!this.afio)throw new Error(`${pin}: EXTI를 포트 ${pin[1]}에 연결하려면 __HAL_RCC_AFIO_CLK_ENABLE()가 필요합니다.`);
  }
  call(name,args,r){
    // UNUSED(x) (stm32*xx_hal_def.h) only silences a compiler warning.
    if(name==='UNUSED')return 0;
    const [a,b,c,d,e,f,g]=args;this.runtime=r;if(this.f1){const out=this.callF1(name,args,r);if(out!==undefined)return out;}const catalogResult=this.catalog.call(name,args,r);if(catalogResult!==undefined)return catalogResult;
    for(const ext of this.extensions){const out=ext.call?.(name,args,r);if(out!==undefined)return out;}
    if(name==='HAL_Init'){this.nvicModel.setGrouping(3);this.nvicModel.setPriority(SYSTICK,15,0);this.callback(r,'HAL_MspInit');return 0;}
    if(name==='HAL_GetTick')return this.nvicModel.now(r);
    if(name==='HAL_IncTick'||name==='HAL_SYSTICK_IRQHandler'||name==='HAL_SuspendTick'||name==='HAL_ResumeTick'||name==='__NOP'||name==='__DSB'||name==='__ISB'||name==='__DMB')return 0;
    if(name==='HAL_InitTick'){int(a,0,15,'TICK_INT_PRIORITY');this.nvicModel.setPriority(SYSTICK,a,0);this.nvicModel.updateTick(r);return 0;}
    if(name==='__disable_irq'){r.interruptsEnabled=false;this.nvicModel.updateTick(r);return 0;}if(name==='__enable_irq'){r.interruptsEnabled=true;this.nvicModel.updateTick(r);return 0;}
    if(name==='__set_PRIMASK'){r.interruptsEnabled=!(a&1);this.nvicModel.updateTick(r);return 0;}if(name==='__get_PRIMASK')return r.interruptsEnabled?0:1;
    if(name==='__set_BASEPRI'||name==='__set_BASEPRI_MAX'){int(a,0,255,'BASEPRI');const v=a&0xf0;if(name==='__set_BASEPRI'||v&&(!this.nvicModel.basepri||v<this.nvicModel.basepri))this.nvicModel.basepri=v;this.nvicModel.updateTick(r);return 0;}
    if(name==='__get_BASEPRI')return this.nvicModel.basepri;if(name==='__get_IPSR')return this.nvicModel.ipsr();
    if(name==='HAL_NVIC_SetPriorityGrouping'||name==='NVIC_SetPriorityGrouping'){this.nvicModel.setGrouping(a);return 0;}
    if(name==='HAL_NVIC_GetPriorityGrouping'||name==='NVIC_GetPriorityGrouping')return Object.entries({7:0,6:1,5:2,4:3,3:4}).find(([,b])=>b===this.nvicModel.preemptBits)[0]*1;
    if(name==='HAL_NVIC_GetPriority'){const v=this.nvicModel.encodedOf(a),bits=this.nvicModel.preemptBits;r.set(r.pointerCell(c),v>>(4-bits));r.set(r.pointerCell(d),v&((1<<(4-bits))-1));return 0;}
    if(name==='NVIC_EncodePriority'){const bits={7:0,6:1,5:2,4:3,3:4}[a];if(bits===undefined)throw new Error('NVIC 그룹 값을 확인하세요.');return ((b&((1<<bits)-1))<<(4-bits))|(c&((1<<(4-bits))-1));}
    if(name==='NVIC_SetPriority'){int(b,0,15,'NVIC priority');if(a===SYSTICK)this.nvicModel.tickEncoded=b;else{if(!this.nvicModel.isIrq(a))throw new Error(`미지원 IRQ: ${a}`);this.nvicModel.encoded.set(a,b);}this.nvicModel.updateTick(r);return 0;}
    if(name==='NVIC_GetPriority')return this.nvicModel.encodedOf(a);
    if(name==='HAL_NVIC_SetPendingIRQ'||name==='NVIC_SetPendingIRQ'){if(!this.nvicModel.isIrq(a))throw new Error(`미지원 IRQ: ${a}`);this.queue(a,null,a+':sw');return 0;}
    if(name==='HAL_NVIC_GetPendingIRQ'||name==='NVIC_GetPendingIRQ')return Number(this.pending.some(j=>j.irq===a));
    if(name==='HAL_NVIC_ClearPendingIRQ'||name==='NVIC_ClearPendingIRQ'){this.pending=this.pending.filter(j=>!(j.irq===a&&j.key===a+':sw'));return 0;}
    if(name==='HAL_NVIC_GetActive'||name==='NVIC_GetActive')return Number(this.nvicModel.active.includes(a));
    if(name==='NVIC_EnableIRQ')return this.call('HAL_NVIC_EnableIRQ',[a],r);if(name==='NVIC_DisableIRQ')return this.call('HAL_NVIC_DisableIRQ',[a],r);
    if(name==='Error_Handler')throw new Error('Error_Handler(): HAL 초기화 또는 사용자 코드 오류');
    if(/^__HAL_RCC_(GPIO[ABCDH]|SYSCFG|PWR|USART[1236]|UART[45]|I2C[123]|SPI[123]|ADC1|TIM[1-8]|SDIO|DCMI|DAC|DMA[12])_CLK_ENABLE$/.test(name)){if(this.f1&&/TIM[58]/.test(name))throw new Error(`STM32F103RB에는 ${name.slice(10,14)}가 없습니다(TIM1~TIM4만 있습니다).`);if(this.f1&&/(I2C|SPI)3/.test(name))throw new Error(`STM32F103RB에는 ${name.slice(10,14)}가 없습니다(I2C1·I2C2, SPI1·SPI2만 있습니다).`);if(this.f1&&name==='__HAL_RCC_GPIOH_CLK_ENABLE')throw new Error('STM32F103RB에는 GPIOH가 없습니다.');if(this.f1&&/TIM[67]/.test(name))throw new Error(`STM32F103RB에는 ${name.slice(10,14)}이 없습니다(기본 타이머 TIM6/TIM7은 STM32F446RE에 있습니다).`);return 0;}
    if(['HAL_RCC_OscConfig','HAL_RCC_ClockConfig','HAL_PWREx_ControlVoltageScaling','HAL_PWREx_EnableOverDrive','__HAL_PWR_VOLTAGESCALING_CONFIG'].includes(name))return 0;
    if(name==='HAL_NVIC_SetPriority'){if(a!==SYSTICK&&!this.nvicModel.isIrq(a))throw new Error(`미지원 IRQ: ${a}`);int(b,0,15,'IRQ priority');this.nvicModel.setPriority(a,b,c??0);if(a===SYSTICK){this.nvicModel.updateTick(r);return 0;}this.priorities.set(a,b);this.subPriorities.set(a,c??0);if(this.nvic.has(a))this.nvic.set(a,b);return 0;}
    if(name==='HAL_NVIC_EnableIRQ'){if(!this.nvicModel.isIrq(a)||PINOUT_IRQS.has(a)&&!this.config.nvic[a]?.enabled)throw new Error(`${a}: NVIC 설정에서 인터럽트를 활성화하세요.`);this.nvic.set(a,this.priorities.get(a)??this.config.nvic[a]?.priority??0);return 0;}
    if(name==='HAL_NVIC_DisableIRQ'){this.nvic.delete(a);return 0;}
    if(name==='HAL_GPIO_Init'){
      const init=r.get(r.pointerCell(b)),mask=this.field(init,'Pin'),mode=this.field(init,'Mode'),pull=this.field(init,'Pull');
      for(const pin of this.pins(a,mask)){
        if(this.catalog.configurePin(pin,mode,this.f1?0:this.field(init,'Alternate'),r))continue;
        // F1 peripheral inputs (UART RX, SPI MISO, timer capture/encoder channels) use GPIO_MODE_INPUT.
        // F1 alternate-function inputs (USART RX, SPI MISO, capture channels) are GPIO_MODE_INPUT as CubeMX writes them by
        // default — or GPIO_MODE_AF_PP when the .ioc says so: the NUCLEO-F103RB board template sets PA2 and PA3 together
        // (GPIO_InitStruct.Pin = USART_TX_Pin|USART_RX_Pin; Mode = GPIO_MODE_AF_PP), and that code must run as it is.
        // A camera line of the DCMI: a Reserved pin that keeps its signal (DCMI_D0 …). The generated MX_GPIO_Init sets its
        // alternate function; the camera model hands its frame to the DCMI without the lines, so nothing else happens.
        const dvp=this.config.pins[pin];
        if(dvp?.function==='Reserved'&&/^DCMI_/.test(dvp.signal??'')){if(mode!==2||this.field(init,'Alternate')!==13)throw new Error(`${pin}: DCMI 핀은 GPIO_MODE_AF_PP와 GPIO_AF13_DCMI로 설정하세요.`);this.initializedGpio.add(pin);continue;}
        const p=this.configured(pin),afInput=this.f1&&(/_RX$|^SPI[123]_MISO$/.test(p.function)||/^TIM\d_CH\d$/.test(p.function)&&['capture','encoder'].includes(this.config.peripherals[p.function.split('_')[0]]?.mode)),expected=p.function==='GPIO_Output'?(p.outputType==='OD'?17:1):p.function==='GPIO_Input'||afInput?0:p.function==='GPIO_EXTI'?HAL_CONSTANTS['GPIO_MODE_IT_'+(p.edge==='CHANGE'?'RISING_FALLING':p.edge)]:p.function==='Analog'||p.function.startsWith('ADC1_')||p.function.startsWith('DAC_')?3:/^I2C[123]_/.test(p.function)?18:2;
        const dynamic=this.initializedGpio.has(pin)&&(['GPIO_Output','GPIO_Input'].includes(p.function)&&[0,1,17,3].includes(mode)||(p.function==='Analog'||p.function.startsWith('ADC1_'))&&[0,3].includes(mode));
        if(!dynamic&&(mode!==expected&&!(expected===1&&mode===17)&&!(afInput&&mode===2)||pull!==['NOPULL','PULLUP','PULLDOWN'].indexOf(p.pull)))throw new Error(`${pin}: HAL_GPIO_Init 모드/풀 설정과 Pinout이 다릅니다.`);
        if(this.f1)this.checkF1Pin(pin,p);
        if([2,18].includes(mode)&&!this.f1){const serial=serialFunction(p.function)||/^(USART\d)_CK$/.exec(p.function)?.[1],af=serial?serialAf(serial):busAf(p.function,pin)??(p.function.startsWith('SDIO_')?12:timerAf(p.function.split('_')[0]));if(this.field(init,'Alternate')!==af)throw new Error(`${pin}: GPIO Alternate(AF) 설정을 확인하세요.`);}
        this.initializedGpio.add(pin);
        if(mode===1||mode===17){r.call('pinMode',[pin,'OUTPUT']);r.gpio[pin].openDrain=mode===17;r.gpio[pin].pull=pull;r.call('digitalWrite',[pin,this.latches.get(pin)??p.initial]);}
        // RM0390 7.3.12: analog mode disables both weak pulls and the digital input.
        else if(mode===3)r.setPinMode(pin,'ANALOG');
        else r.call('pinMode',[pin,pull===1?'INPUT_PULLUP':pull===2?'INPUT_PULLDOWN':'INPUT']);
        if(p.function==='GPIO_EXTI')r.interrupts.set(pin,{mode:p.edge,previous:Number(!!r.api.read(pin)),pending:false,callback:{host:()=>{const mask=1<<Number(pin.slice(2));this.extiPending|=mask;this.queue(irqForPin(pin),()=>this.extiHandler(r,mask),pin);this.pending.at(-1).key===pin&&(this.pending.at(-1).exti=mask);}}});
      }return 0;
    }
    if(['HAL_GPIO_WritePin','HAL_GPIO_TogglePin','HAL_GPIO_ReadPin','HAL_GPIO_DeInit'].includes(name)){
      const pins=this.pins(a,b);if(name==='HAL_GPIO_ReadPin'){for(const pin of pins)this.configured(pin);return Number(pins.some(pin=>r.call('digitalRead',[pin])));}
      for(const pin of pins){const p=this.configured(pin);if(name==='HAL_GPIO_DeInit'){r.call('pinMode',[pin,'INPUT']);r.interrupts.delete(pin);continue;}if(p.function!=='GPIO_Output')throw new Error(`${pin}: GPIO_Output으로 설정하세요.`);const value=name==='HAL_GPIO_TogglePin'?Number(!(r.gpio[pin]?.value)):int(c,0,1,'GPIO 상태');this.latches.set(pin,value);if(r.gpio[pin]?.mode==='OUTPUT')r.call('digitalWrite',[pin,value]);}
      return 0;
    }
    if(name==='HAL_GPIO_EXTI_IRQHandler'){int(a,1,65535,'EXTI 마스크');if(this.extiPending&a){this.extiPending&=~a;this.callback(r,'HAL_GPIO_EXTI_Callback',[a]);}return 0;}
    // The pending bits a hand-written EXTI handler reads and clears itself instead of calling HAL_GPIO_EXTI_IRQHandler.
    if(name==='__HAL_GPIO_EXTI_GET_IT'||name==='__HAL_GPIO_EXTI_GET_FLAG'){int(a,1,65535,'EXTI 마스크');return this.extiPending&a;}
    if(name==='__HAL_GPIO_EXTI_CLEAR_IT'||name==='__HAL_GPIO_EXTI_CLEAR_FLAG'){int(a,1,65535,'EXTI 마스크');this.extiPending&=~a;return 0;}
    if(name==='HAL_GPIO_EXTI_GenerateSWIT'){int(a,1,65535,'EXTI 마스크');for(let i=0;i<16;i++)if(a&(1<<i)){const pin=Object.keys(this.config.pins).find(p=>Number(p.slice(2))===i&&this.config.pins[p].function==='GPIO_EXTI');if(pin){this.extiPending|=1<<i;this.queue(irqForPin(pin),()=>this.extiHandler(r,1<<i),pin);this.pending.at(-1).exti=1<<i;}}return 0;}
    if(['HAL_UART_Init','HAL_I2C_Init','HAL_SPI_Init','HAL_ADC_Init','HAL_TIM_Base_Init','HAL_TIM_PWM_Init','HAL_TIM_OC_Init','HAL_TIM_IC_Init','HAL_TIM_Encoder_Init'].includes(name)){
      const type=name.split('_')[1],{h,id,init}=this.handle(a,r,type),get=k=>this.field(init,k);this.callback(r,`HAL_${type}${type==='TIM'?'_'+name.split('_')[2]:''}_MspInit`,[a]);
      if(type==='UART'){
        if(this.config.peripherals[id]?.mode==='synchronous')throw new Error(`${id}: Pinout에서 동기(Synchronous) 모드입니다. HAL_USART_Init을 사용하세요.`);
        if(!isSerial(id)||get('WordLength')!==0||get('StopBits')!==0||get('Parity')!==0||get('HwFlowCtl')!==0||get('Mode')!==12||get('OverSampling')!==0)throw new Error(`${id}: 내장 해석기는 비동기 8N1, TX/RX, 흐름제어 없음, oversampling 16만 지원합니다. 다른 설정(9비트·패리티·정지 비트 2·한 방향·oversampling 8)은 ARM GCC 시뮬레이터로 실행하세요.`);
        if(get('BaudRate')!==this.config.peripherals[id].baud)throw new Error(`${id}: 소스와 Pinout의 baud rate가 다릅니다.`);
        const {bus}=this.uart(id);bus.call('Serial1.setPins',[this.pinFor(id+'_RX'),this.pinFor(id+'_TX')],r);bus.call('Serial1.begin',[get('BaudRate')],r);
      }
      if(type==='I2C'){
        if(!isI2c(id)||get('AddressingMode')!==16384||get('ClockSpeed')!==this.config.peripherals[id].clock||get('DualAddressMode')||get('GeneralCallMode'))throw new Error(`${id}: 7비트 주소와 Pinout의 속도를 사용하세요.`);
        if(id==='I2C1')this.i2cOwn=(get('OwnAddress1')||0)>>1;
        this.busState.set(id,{clock:get('ClockSpeed')});this.activeBus.I2C=null;this.selectBus('I2C',id,r);
      }
      if(type==='SPI'){
        if(![260,0].includes(get('Mode'))||get('Direction')!==0||get('DataSize')!==0||get('CLKPolarity')||get('CLKPhase')||get('FirstBit')||get('NSS')!==512||get('CRCCalculation')||get('TIMode'))throw new Error(id+': 내장 해석기는 master 또는 slave, 8비트, mode 0, MSB first, software NSS만 지원합니다. 다른 설정(CPOL·CPHA·16비트·LSB first)은 ARM GCC 시뮬레이터로 실행하세요.');
        if(!isSpi(id))throw new Error(`${id}: SPI 인스턴스가 아닙니다.`);
        this.busState.set(id,{clock:this.config.peripherals[id].clock,slave:get('Mode')===0});this.activeBus.SPI=null;this.selectBus('SPI',id,r);
      }
      if(type==='ADC'&&this.f1){const nbr=get('NbrOfConversion')||1,adcHz=(this.clocks?.pclk2??this.config.timerClockHz)/(this.adcDiv??2);if(get('DataAlign')||![0xE0000,0x80000].includes(get('ExternalTrigConv'))||!Number.isInteger(nbr)||nbr<1||nbr>16||nbr>1&&get('ScanConvMode')!==0x100)throw new Error('ADC1: 오른쪽 정렬, 소프트웨어 시작(ADC_SOFTWARE_START) 또는 TIM3 TRGO 트리거, 스캔 시 ADC_SCAN_ENABLE과 NbrOfConversion 1~16을 지원합니다.');if(adcHz>14000000)throw new Error(`ADC1: ADC 클록 ${adcHz/1e6} MHz가 14 MHz를 넘습니다. HAL_RCCEx_PeriphCLKConfig로 RCC_ADCPCLK2_DIV6 등을 설정하세요.`);this.adc.set(id,{active:false,channel:null,value:0,ranks:[],nbr,trigger:get('ExternalTrigConv')===0x80000?'T3_TRGO':null,scan:get('ScanConvMode')===0x100,continuous:!!get('ContinuousConvMode'),prescaler:this.adcDiv??2});}
      if(type==='ADC'&&!this.f1){const nbr=get('NbrOfConversion')||1;if(get('Resolution')||get('DataAlign')||![0,0x10000000].includes(get('ExternalTrigConvEdge'))||get('ExternalTrigConvEdge')&&!({0x06000000:1,0x08000000:1,0x0E000000:1})[get('ExternalTrigConv')]||!Number.isInteger(nbr)||nbr<1||nbr>16||nbr>1&&!get('ScanConvMode'))throw new Error('ADC1: 12비트, 오른쪽 정렬, 소프트웨어 시작 또는 TIM2/TIM3/TIM8 TRGO 상승 엣지 트리거, 스캔 시 NbrOfConversion 1~16을 지원합니다.');if(![0,0x10000,0x20000,0x30000].includes(get('ClockPrescaler')))throw new Error('ADC1: ClockPrescaler를 확인하세요.');this.adc.set(id,{active:false,channel:null,value:0,ranks:[],nbr,trigger:get('ExternalTrigConvEdge')?({0x06000000:'T2_TRGO',0x08000000:'T3_TRGO',0x0E000000:'T8_TRGO'})[get('ExternalTrigConv')]:null,scan:!!get('ScanConvMode'),continuous:!!get('ContinuousConvMode'),prescaler:[2,4,6,8][get('ClockPrescaler')/0x10000]});}
      if(type==='TIM')this.timerModel.init(a,r,name.split('_')[2],b);
      this.handles.set(id,h);return 0;
    }
    if(['HAL_I2C_Slave_Receive_IT','HAL_I2C_Slave_Transmit_IT','HAL_SPI_Receive_IT','HAL_SPI_Transmit_IT','HAL_SPI_TransmitReceive_IT'].includes(name))return this.armSlave(name,args,r,true)?0:2;
    if(name==='HAL_UART_Receive_IT'){
      const channel=this.uart(this.requireHandle(a,r,'UART').id);if(channel.rx||channel.rxDma)return 2;int(c,1,256,'UART 수신 길이');r.pointerCell(b,c-1);channel.rx={handle:a,buffer:b,count:c,index:0};return 0;
    }
    if(name==='HAL_UART_Transmit_IT'){
      const channel=this.uart(this.requireHandle(a,r,'UART').id);if(channel.tx||channel.txDma)return 2;const bytes=this.bytes(b,c,r),duration=c*10000/channel.bus.uart.baud;this.uartWrite(channel,bytes,r);channel.tx={handle:a,at:r.microTime+duration*1000};r.event(r.microTime/1000+duration,()=>{});return 0;
    }
    if(name==='HAL_ADC_ConfigChannel'){const {id}=this.requireHandle(a,r,'ADC'),s=this.adc.get(id),cfg=r.get(r.pointerCell(b)),channel=int(this.field(cfg,'Channel'),0,this.f1?17:18,'ADC 채널'),rank=this.field(cfg,'Rank');if(!Number.isInteger(rank)||rank<1||rank>s.nbr)throw new Error(`ADC Rank는 1~${s.nbr}(NbrOfConversion)입니다.`);if(channel<16)this.pinFor('ADC1_IN'+channel);s.ranks[rank-1]={channel,sampling:int(this.field(cfg,'SamplingTime'),0,7,'ADC SamplingTime')};if(rank===1)s.channel=channel;return 0;}
    if(name==='HAL_ADC_Start_IT'||name==='HAL_ADC_Stop_IT'){
      const {id}=this.requireHandle(a,r,'ADC'),s=this.adc.get(id);if(s.channel===null)throw new Error('ADC 채널 설정이 필요합니다.');s.generation=(s.generation||0)+1;if(name.endsWith('Stop_IT')){s.active=false;return 0;}
      const gen=s.generation,hal=this;s.active=true;this.noticeIrq.add(this.adcIrq);let k=0;
      // External trigger (a timer's TRGO on its update event): each trigger converts the regular group once, one
      // HAL_ADC_ConvCpltCallback per conversion. The ADC waits until that timer counts with TRGO = Update Event.
      if(s.trigger){
        const tid='TIM'+s.trigger[1],tm=this.timerModel,seq=at=>{for(let i=0,t=at;i<(s.scan?s.nbr:1);i++){const x=s.ranks[i]??{channel:s.channel,sampling:0};t+=this.adcConversionUs(x.sampling);r.event(t/1000,()=>{if(s.generation!==gen||!s.active)return;s.value=this.adcRead(x.channel,r);this.queue(this.adcIrq,function*(){yield* hal.userCall(r,'HAL_ADC_ConvCpltCallback',[a]);},id+':eoc');});}};
        const tick=()=>{if(s.generation!==gen||!s.active)return;const ts=tm.states.get(tid);
          if(!ts?.active){r.event(r.microTime/1000+1,tick);return;}
          if(ts.trgo!==32)throw new Error(`ADC1 External Trigger ${s.trigger}: ${tid}의 TRGO를 Update Event로 설정하세요(Pinout ${tid} Trigger Event Selection).`);
          const us=1e6*tm.period(ts)*((ts.repetition??0)+1)/tm.hz(ts);if(us<100)throw new Error(`ADC1: 내장 해석기는 트리거 변환을 10 kHz까지 따라갑니다(현재 ${tid} ${Math.round(1e6/us)} Hz). Prescaler/Period를 키우거나 ARM GCC 시뮬레이터로 실행하세요.`);
          r.event((r.microTime+us)/1000,()=>{if(s.generation!==gen||!s.active)return;seq(r.microTime);tick();});};
        tick();return 0;
      }
      const convert=()=>{if(s.generation!==gen||!s.active)return;const x=s.ranks[k%s.nbr]??{channel:s.channel,sampling:0};s.value=this.adcRead(x.channel,r);k++;this.queue(this.adcIrq,function*(){yield* hal.userCall(r,'HAL_ADC_ConvCpltCallback',[a]);},id+':eoc');if(s.continuous||k<(s.scan?s.nbr:1))r.event((r.microTime+this.adcConversionUs((s.ranks[k%s.nbr]??x).sampling))/1000,convert);else s.active=false;};
      r.event((r.microTime+this.adcConversionUs((s.ranks[0]??{sampling:0}).sampling))/1000,convert);return 0;
    }
    if(['HAL_ADC_Start','HAL_ADC_Stop','HAL_ADC_PollForConversion','HAL_ADC_GetValue'].includes(name)){
      const {id}=this.requireHandle(a,r,'ADC'),s=this.adc.get(id);if(s.channel===null)throw new Error('ADC 채널 설정이 필요합니다.');
      if(name==='HAL_ADC_Stop'){s.active=false;return 0;}if(name==='HAL_ADC_Start'){if(s.trigger)throw new Error(`ADC1: External Trigger ${s.trigger}로 시작하는 변환은 내장 해석기에서 HAL_ADC_Start_IT(콜백)로 받습니다. 폴링·DMA는 ARM GCC 시뮬레이터로 실행하세요.`);s.value=this.adcRead(s.channel,r);s.active=true;s.read=false;s.eoc=true;return 0;}
      // Continuous Conversion Mode: the ADC keeps converting after one Start, so DR holds the latest input (single mode: one conversion).
      if(s.continuous&&s.active&&!s.scan)s.value=this.adcRead(s.channel,r);
      else if(name==='HAL_ADC_GetValue'&&s.read&&!s.noticed&&Math.abs(this.adcRead(s.channel,r)-s.value)>40){s.noticed=true;r.warn?.(s.continuous?'ADC1: 변환이 멈춰 있어 HAL_ADC_GetValue가 같은 값을 돌려줍니다(HAL_ADC_Stop을 불렀거나 HAL_ADC_Start를 부르지 않음). Continuous Conversion Mode에서도 HAL_ADC_Start를 한 번 불러야 변환이 이어집니다.':'ADC1: 단일 변환 모드라 HAL_ADC_GetValue가 같은 값을 돌려줍니다. 매번 HAL_ADC_Start · HAL_ADC_PollForConversion을 부르거나 Pinout의 ADC1에서 Continuous Conversion Mode를 켜세요.');}
      if(name==='HAL_ADC_GetValue')s.read=true;
      if(!s.active)return name==='HAL_ADC_GetValue'?s.value:1;if(name==='HAL_ADC_GetValue')return s.value;
      // HAL_ADC_PollForConversion in single mode: the conversion a Start began has ended and this call takes its end of
      // conversion. Asked again without a new Start, HAL waits for one that never comes and returns HAL_TIMEOUT (3).
      if(!s.continuous&&!s.scan){
        if(!s.eoc){if(!s.pollNoticed){s.pollNoticed=true;r.warn?.('ADC1: 단일 변환 모드에서 HAL_ADC_Start 없이 HAL_ADC_PollForConversion을 다시 불러 HAL_TIMEOUT이 반환됩니다. 변환마다 HAL_ADC_Start를 부르거나 Continuous Conversion Mode를 켜세요.');}return 3;}
        s.eoc=false;
      }
      return 0;
    }
    const timerResult=this.timerModel.call(name,args,r);if(timerResult!==undefined)return timerResult;
    if(['HAL_I2C_Master_Transmit','HAL_I2C_Master_Receive','HAL_I2C_Mem_Write','HAL_I2C_Mem_Read'].includes(name)){
      this.requireHandle(a,r,'I2C');int(b,16,238,'HAL I2C 주소(7비트 주소 << 1)');if(b&1)throw new Error('HAL I2C 주소는 7비트 주소를 왼쪽으로 1비트 이동하세요.');const addr=b>>1,mem=name.includes('_Mem_'),buffer=mem?e:c,count=mem?f:d;int(count,1,mem?255:256,'I2C 길이');int(mem?g:e,0,4294967295,'I2C timeout');if(mem&&d!==1)throw new Error('I2C 메모리는 8비트 주소를 지원합니다.');
      const receive=name.endsWith('Receive')||name.endsWith('Read');if(receive)r.pointerCell(buffer,count-1);
      const timeout=mem?g:e,duration=(count+1+(mem?(receive?2:1):0))*9000/this.buses.wire.clock;if(duration>timeout){r.microTime+=timeout*1000;return 3;}
      const bytes=receive?[]:this.bytes(buffer,count,r);if(!receive||mem){this.buses.call('Wire.beginTransmission',[addr],r);if(mem)this.buses.call('Wire.write',[int(c,0,255,'메모리 주소')],r);for(const byte of bytes)this.buses.call('Wire.write',[byte],r);if(this.buses.call('Wire.endTransmission',[],r)!==0)return 1;}
      if(receive){if(this.buses.call('Wire.requestFrom',[addr,count],r)!==count)return 1;for(let i=0;i<count;i++)r.set(r.pointerCell(buffer,i),this.buses.call('Wire.read',[],r));}return 0;
    }
    if(['HAL_SPI_Transmit','HAL_SPI_Receive','HAL_SPI_TransmitReceive'].includes(name)){
      this.requireHandle(a,r,'SPI');const both=name==='HAL_SPI_TransmitReceive',receive=name!=='HAL_SPI_Transmit',count=both?d:c;int(count,1,256,'SPI 길이');const timeout=int(both?e:d,0,4294967295,'SPI timeout');const rx=both?c:b;if(receive)r.pointerCell(rx,count-1);const bytes=name==='HAL_SPI_Receive'?Array(count).fill(255):this.bytes(b,count,r);if(count*8000/this.buses.spi.clock>timeout){r.microTime+=timeout*1000;return 3;}bytes.forEach((value,i)=>{const result=this.buses.call('SPI.transfer',[value],r);if(receive)r.set(r.pointerCell(rx,i),result);});return 0;
    }
    if(name==='strlen'){const str=r.format([a]);return str.length;}
    // <stdlib.h>: atoi / atol read the leading integer of a text (0 when there is none); rand gives 0..32767 from a
    // seed that srand sets (the same seed gives the same numbers, as on the board).
    if(name==='atoi'||name==='atol'){const m=/^\s*[+-]?\d+/.exec(r.format([a]));return m?Number(m[0])|0:0;}
    if(name==='srand'){this.randState=a>>>0;return 0;}
    if(name==='rand'){this.randState=(Math.imul(this.randState??1,1103515245)+12345)>>>0;return (this.randState>>>16)&0x7fff;}
    const text=stringCall(name,args,r);if(text!==undefined)return text;
    // ITM_SendChar (SWV ITM port 0): characters gather until a line end, then go to the console.
    if(name==='ITM_SendChar'){const ch=String.fromCharCode(a&255);if(ch==='\n'){r.api.print((this.itmLine||'').replace(/\r$/,''));this.itmLine='';}else{this.itmLine=(this.itmLine||'')+ch;if(this.itmLine.length>=1024){r.api.print(this.itmLine);this.itmLine='';}}return a;}
    if(name==='printf'){const text=formatPrintf(args,r);if(text)r.api.print(text.replace(/\r?\n$/,''));return text.length;}
    // putchar: characters gather until a line end, then go out as one log line.
    if(name==='putchar'){if(typeof a!=='number')throw new Error('putchar: 문자 값이 필요합니다.');const ch=String.fromCharCode(a&255);if(ch==='\n'){r.api.print((this.putLine||'').replace(/\r$/,''));this.putLine='';}else{this.putLine=(this.putLine||'')+ch;if(this.putLine.length>=1024){r.api.print(this.putLine);this.putLine='';}}return a&255;}
    if(name==='puts'){if(args.length!==1)throw new Error('puts는 문자열 하나가 필요합니다.');const text=r.format([a]);if(text.length>4096)throw new Error('puts 출력 한도는 4096자입니다.');r.api.print(text);return text.length+1;}
    // The other clock queries, from the Clock Configuration (without one: the single clock the timers run on).
    if(name==='HAL_RCC_GetHCLKFreq')return coreClockHz(this.config);
    if(name==='HAL_RCC_GetSysClockFreq')return this.clocks?Math.round(this.clocks.sysclk):this.config.timerClockHz;
    if(name==='HAL_RCC_GetPCLK2Freq')return this.clocks?Math.round(this.clocks.pclk2):this.config.timerClockHz;
    // Small queries and no-ops of everyday code: the tick is 1 kHz, assert_param is compiled out, the peripherals are
    // always ready between calls, the device has a fixed identity.
    if(name==='HAL_GetTickFreq')return 1;
    if(name==='assert_param')return 0;
    if(name==='HAL_UART_GetState'){this.requireHandle(a,r,'UART');return 0x20;}
    if(name==='HAL_ADC_GetState'){this.requireHandle(a,r,'ADC');return 1;}
    if(name==='HAL_GetUIDw0')return 0x00350041;if(name==='HAL_GetUIDw1')return 0x3233510B;if(name==='HAL_GetUIDw2')return 0x36323538;
    if(name==='HAL_GetDEVID')return this.f1?0x410:0x421;if(name==='HAL_GetREVID')return 0x1000;if(name==='HAL_GetHalVersion')return this.f1?0x01010900:0x01080100;
    // HAL_I2C_IsDeviceReady: the address is called and the answer (ACK) decides.
    if(name==='HAL_I2C_IsDeviceReady'){this.requireHandle(a,r,'I2C');int(b,16,238,'HAL I2C 주소(7비트 주소 << 1)');if(b&1)throw new Error('HAL I2C 주소는 7비트 주소를 왼쪽으로 1비트 이동하세요.');this.buses.call('Wire.beginTransmission',[b>>1],r);return this.buses.call('Wire.endTransmission',[],r)===0?0:1;}
    if(name.startsWith('HAL_')||name.startsWith('__HAL_'))throw new Error(`지원하지 않는 HAL API: ${name}`);
    return undefined;
  }
}
