import {CatalogPeripherals,CATALOG_HAL_CONSTANTS} from './catalog-peripherals.js';
import {TIMER_IDS,CHANNEL_TIMER_IDS,timerAf,timerIrq,timerCcIrq,timerOfIrq} from './timer-config.js';
import {HalTimers} from './hal-timers.js';
import {validateMcu,configProblems,irqForPin,IRQ_NAMES} from './mcu-config.js';
import {BusDevices} from './buses.js';
import {SERIAL_IDS,isSerial,serialAf,serialFunction} from './serial-config.js';
import {stringCall,stdoutHook} from './hal-stdio.js';
import {Nvic,NVIC_CONSTANTS,IRQ_NUMBERS,SYSTICK} from './hal-nvic.js';
import {receiveWs2812} from './rgb-color.js';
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
export class HalAdapter {
  constructor(config,buses,{session}={}){this.config=validateMcu(config);/* Clock Configuration: bus clocks from the tree (null: the single APB1 timer clock). */this.clocks=this.config.clock?clockFrequencies(this.config.family,this.config.clock):null;this.family=familyProfile(this.config.family);this.f1=this.family.pinMux==='remap';this.remaps=new Set();this.bound=null;const errors=configProblems(this.config);if(errors.length)throw new Error(errors.join('\n'));this.buses=buses;this.serials=new Map();this.timerModel=new HalTimers(this);this.catalog=new CatalogPeripherals(this);this.nvicModel=new Nvic(this);this.session=session;this.dma=new HalDma(this);this.usart=new HalUsart(this);this.camera=new HalDcmi(this);this.storage=new HalStorage(this);this.rtc=new HalRtc(this);this.dac=new HalDac(this);this.wdg=new HalWdg(this);this.can=new HalCan(this);this.extensions=[this.dma,this.usart,this.camera,this.storage,this.rtc,this.dac,this.wdg,this.can];/* RCC_CSR reset flags (power-on until a reset passes them on: inheritReset). */this.resetFlags=powerOnFlags(this.f1);this.resetCause=null;this.listening=false;}
  // After a reset the new HAL keeps the flags not cleared yet, plus PIN and the reset's own cause (software unless a watchdog).
  inheritReset(old){this.resetFlags=new Set([...old.resetFlags,26,old.resetCause??28]);}
  get active(){return this.nvicModel.active;}
  // The virtual CAN node of the serial monitor (hal-can.js; feature 65): what it heard, and a line typed for it.
  canOutput(){return this.can.output;}
  canSend(text,r){return this.can.send(text,r);}
  uart(id){
    if(!isSerial(id))throw new Error(`지원하지 않는 UART 인스턴스: ${id}`);
    if(!this.serials.has(id)){const bus=id==='USART2'?this.buses:new BusDevices(this.buses.project,this.buses.getResult,this.buses.trace);bus.uart.instance=id;bus.received=this.buses.received;bus.signals=this.buses.signals;bus.noise=this.buses.noise;if(bus!==this.buses){bus.peers=(...a)=>this.buses.peers?.(...a);bus.wireless=this.buses.wireless;}this.serials.set(id,{bus});}
    return this.serials.get(id);
  }
  uartWrite(channel,bytes,r){const before=channel.bus.uart.queue.length;channel.bus.call('Serial1.write',[r.array(bytes),bytes.length],r);r.api.uart?.({instance:channel.bus.uart.instance,direction:'TX',bytes,micros:r.microTime});for(const byte of channel.bus.uart.queue.slice(before))r.event(byte.at/1000,()=>{});}
  // Reads one received byte through the RX wire model: channel.rxError holds FE/PE/NE of that frame.
  uartRead(channel,r){
    const u=channel.bus.uart,item=u.queue.find(x=>x.at<=r.microTime+1e-6),raw=channel.bus.call('Serial1.read',[],r);channel.rxError=0;if(raw<0)return raw;
    const f=channel.bus.uartRx(raw,item.at-1e7/u.baud),value=f.value;channel.rxError=(f.pe?1:0)|(f.ne?2:0)|(f.fe?4:0);
    r.api.uart?.({instance:u.instance,direction:'RX',bytes:[value],micros:r.microTime,...(channel.rxError?{error:channel.rxError}:{})});return value;
  }
  field(object,key){if(object?.kind!=='struct'||!Object.hasOwn(object.fields,key))throw new Error(`HAL 구조체 필드 오류: ${key}`);return object.fields[key].value;}
  // The circuit has one I2C and one SPI engine: which instance it plays is chosen in Rust (halcore.rs) and set here.
  useI2c(id,clock,r){if(id==='I2C1')this.listening=true;this.buses.i2cId=id;this.buses.call('Wire.begin',[this.pinFor(id+'_SDA'),this.pinFor(id+'_SCL')],r);this.buses.call('Wire.setClock',[clock],r);}
  useSpi(id,clock,slave,r){
    this.buses.spiId=id;this.buses.call('SPI.setPins',[this.pinFor(id+'_MOSI'),this.config.peripherals[id]?.direction==='TX_ONLY'?null:this.pinFor(id+'_MISO'),this.pinFor(id+'_SCK')],r);this.spiSlaveMode=slave;
    // A slave leaves SCK and MOSI to the master; it drives only MISO.
    if(slave)this.buses.beginPins(r,[this.buses.spi.miso],[this.buses.spi.mosi,this.buses.spi.sck]);
    else{this.buses.call('SPI.begin',[],r);this.buses.call('SPI.setClock',[clock],r);}
  }
  pinFor(fn){const pin=Object.keys(this.config.pins).find(p=>this.config.pins[p].function===fn);if(!pin)throw new Error(`${fn}: 핀을 지정하세요.`);return pin;}
  callback(r,name,args=[]){if(r.program.functions[name])r.runCallback({name,args});}
  // What runs when an interrupt is served is made in Rust (halirq.rs): it is a context of the runtime like the program.
  dispatch(r,irq,jobs){
    const nvic=this.nvicModel;nvic.active.push(irq);nvic.updateTick(r);
    return r.enterIsr(r._drive(()=>r._spawn(204,irq,...jobs)),{irq,name:irq.replace(/_IRQn$/,'_IRQHandler'),exit:()=>{const k=nvic.active.lastIndexOf(irq);if(k>=0)nvic.active.splice(k,1);nvic.updateTick(r);}});
  }
  // HAL_xxx_IRQHandler inside a user IRQ handler: that IRQ's pending jobs run now.
  drain(r,irq){return r._drive(()=>r._spawn(207,irq));}
  preempt(r){return this.bound===r&&!!r._one(205,0,0);}
  poll(r){
    if(this.bound!==r)return;
    this.timerModel.observe(r);
    if(this.serials.size)r._list(183,Number(!!this.buses.noise?.cfg.enabled),0);
    for(const ext of this.extensions)ext.poll?.(r);
    this.nvicModel.updateTick(r);
    if(r.atomic)return;
    // Highest priority first. Only the jobs pending now form this batch; a job queued by a callback waits for the next
    // poll. Each dispatch may nest.
    for(let last=-1;;){const [upTo,irq,...jobs]=r._list(203,last,0);if(irq===undefined)break;last=upTo;if(this.dispatch(r,irq,jobs)==='paused')break;}
  }
  adcConversionUs(sampling){const r=this.runtime;this.bind(r);return r._one(174,sampling??0,0);}
  // The GPIO, the clocks, the ADC and the C library calls that print or count are in Rust
  // (rust/stm-core/src/interp/halcore.rs; feature 62) and run beside the program there. This gives them what is here: the
  // pins of the runtime, the handles, the interrupt queue.
  bind(r){
    if(this.bound===r)return;this.bound=r;const c=this.clocks;
    Object.assign(r._hostFns,{'hal.callback':(name,...args)=>{this.callback(r,name,args);},'hal.print':text=>{r.api.print(text);},'hal.hung':irq=>{this.hung={irq,at:r.microTime};},
      'gpio.catalog':(pin,mode,af)=>Number(!!this.catalog.configurePin(pin,mode,af,r)),'gpio.analog':pin=>{r.setPinMode(pin,'ANALOG');},'gpio.release':pin=>{r.interrupts.delete(pin);},
      'gpio.output':(pin,openDrain,pull,level)=>{r.call('pinMode',[pin,'OUTPUT']);r.gpio[pin].openDrain=!!openDrain;r.gpio[pin].pull=pull;r.call('digitalWrite',[pin,level]);},
      'gpio.write':(pin,level)=>{const value=level??Number(!(r.gpio[pin]?.value));if(r.gpio[pin]?.mode==='OUTPUT')r.call('digitalWrite',[pin,value]);return value;},
      'gpio.exti':(pin,edge)=>{r.interrupts.set(pin,{mode:edge,previous:Number(!!r.api.read(pin)),pending:false,callback:{host:()=>{r._list(206,0,0,pin);}}});}});
    const of=list=>list?.values??[],bus=this.buses;
    Object.assign(r._hostFns,{'bus.openUart':(id,baud)=>{const {bus}=this.uart(id);bus.call('Serial1.setPins',[this.pinFor(id+'_RX'),this.pinFor(id+'_TX')],r);bus.call('Serial1.begin',[baud],r);},
      'bus.useI2c':(id,clock)=>{this.useI2c(id,clock,r);},'bus.useSpi':(id,clock,slave)=>{this.useSpi(id,clock,!!slave,r);},'bus.ownAddress':own=>{this.i2cOwn=own;},
      // The PWM DMA: its line of the logic analyzer, and the LEDs a fast sequence is for.
      'pwm.line':(id,n,pin)=>{bus.signals?.define(`${id}.CH${n}`,{label:`${id} CH${n} PWM`,pins:[pin],protocol:'gpio'});},'pwm.edge':(line,at,level)=>{bus.signals?.edge(line,at,level);},'pwm.leds':(pin,bits)=>{this.leds(pin,of(bits));}});
    Object.assign(r._hostFns,{'bus.uartAvailable':id=>this.uart(id).bus.call('Serial1.available',[],r),'bus.uartWrite':(id,bytes)=>{this.uartWrite(this.uart(id),of(bytes),r);},
      'bus.uartRead':id=>{const ch=this.uart(id),at=ch.bus.uart.queue.find(x=>x.at<=r.microTime+1e-6)?.at,value=this.uartRead(ch,r);return {kind:'initializer',values:[value,ch.rxError??0,at??0]};},
      // Nobody reads while two bytes have come: the first stays in RDR, the others are lost.
      'bus.uartOverrun':id=>{const u=this.uart(id).bus.uart;if(!u.ready)return 0;const avail=u.queue.filter(x=>x.at<=r.microTime+1e-6);if(avail.length<2)return 0;u.queue=u.queue.filter(x=>x===avail[0]||!avail.includes(x));return 1;},
      'bus.i2cClock':()=>bus.wire.clock,'bus.i2cReady':addr=>{bus.call('Wire.beginTransmission',[addr],r);return Number(bus.call('Wire.endTransmission',[],r)===0);},
      'bus.i2cSend':(addr,bytes)=>{bus.call('Wire.beginTransmission',[addr],r);for(const byte of of(bytes))bus.call('Wire.write',[byte],r);return Number(bus.call('Wire.endTransmission',[],r)===0);},
      'bus.i2cTake':(addr,count)=>({kind:'initializer',values:bus.call('Wire.requestFrom',[addr,count],r)===count?Array.from({length:count},()=>bus.call('Wire.read',[],r)):[]}),
      'bus.i2cWrite':(addr,bytes,at)=>{const x=bus.i2cWrite(addr,of(bytes),r,at);return x.ok?0:x.busError?2:1;},'bus.i2cRead':(addr,count,at)=>{const x=bus.i2cRead(addr,count,r,at);return {kind:'initializer',values:x.ok?[0,...x.data]:[x.busError?2:1]};},
      'bus.spiClock':()=>bus.spi.clock,'bus.spiTransfer':value=>bus.call('SPI.transfer',[value],r),'bus.spiExchange':(value,at)=>bus.spiExchange(value,r,at),
      'bus.report':(protocol,text)=>{bus.report(r,protocol,text);},'bus.changed':()=>{r.api.changed?.(r.microTime);}});
    r._list(180,0,0);const config=JSON.stringify(this.config);
    this.hook=stdoutHook(r.program);r._list(212,this.hook,0);
    r._list(200,this.nvicModel._h,0,config);this.timerModel.bind(r);this.dma.bind(r);
    r._list(170,0,0,config,...(c?[c.hclk,c.sysclk,c.pclk1,c.pclk2]:[]));
  }
  declareGlobals(r){for(const ext of this.extensions)ext.declareGlobals?.(r);}
  update(result,micros){for(const ext of this.extensions)ext.update?.(result,micros);}
  *pollCounter(name,args,r){yield .002;r.steps=0;return this.call(name,args,r);}
  invoke(name,args,r){
    this.runtime=r;
    this.bind(r);
    // <stdio.h> through the project's own newlib hooks, as on the board (feature 44), the waiting functions and the
    // handlers of the HAL: halirq.rs.
    if(/^(HAL_Delay|fflush|setvbuf|scanf|getchar|__WF[IE]|HAL_PWR_EnterSLEEPMode|HAL_GPIO_EXTI_IRQHandler|HAL_UART_IRQHandler|HAL_TIM_IRQHandler)$/.test(name)||this.hook&&/^(printf|puts|putchar)$/.test(name))return r._drive(()=>r._spawn(202,name,...args));
    if(name==='HAL_I2S_Transmit')return this.catalog.transmit(args,r);
    if(name==='NVIC_SystemReset'||name==='HAL_NVIC_SystemReset')return (function*(){r.warn('[NVIC] 시스템 리셋: 프로그램을 처음부터 다시 실행합니다.');yield {kind:'reset'};})();
    for(const ext of this.extensions){const it=ext.invoke?.(name,args,r);if(it)return it;}
    if(name==='__HAL_TIM_GET_COUNTER'&&this.buses.project.components.some(p=>p.type==='catalog_singlewire'))return this.pollCounter(name,args,r);
    if(['HAL_UART_Transmit','HAL_UART_Receive','HAL_I2C_Slave_Receive','HAL_I2C_Slave_Transmit'].includes(name)||this.spiSlaveMode&&['HAL_SPI_Transmit','HAL_SPI_Receive','HAL_SPI_TransmitReceive'].includes(name)){return r._drive(()=>r._spawn(182,name,...args));}
    return null;
  }
  // ---- this board as the I2C / SPI slave of another STM32 board (stm32-boards.js connects the buses).
  i2cSlaveInfo(){return this.i2cOwn&&this.listening?{address:this.i2cOwn,sda:this.pinFor('I2C1_SDA'),scl:this.pinFor('I2C1_SCL')}:null;}
  // false is a NACK: the program has not listened yet, or the master sent more than was asked for.
  i2cSlaveReceive(bytes,r){return r._one(187,0,0,...bytes);}
  i2cSlaveRequest(count,r){return r._list(188,count,0);}
  spiSlaveInfo(){const s=this.buses.spi;return this.spiSlaveMode?{mosi:s.mosi,miso:s.miso,sck:s.sck}:null;}
  spiSlaveExchange(value,r){return r._one(189,value,0);}
  // WS2812-style decoding of a fast PWM duty sequence (>50 % = 1): 24 bits GRB per LED.
  leds(pin,bits){
    const bus=this.buses,parts=bus.project.components.filter(p=>p.catalogVariant?.startsWith('rgb-')&&bus.powered(p)&&bus.same(bus.terminal(p,5),bus.pin(pin)));
    parts.forEach((p,k)=>{const b=bits.slice(k*24,k*24+24);if(b.length<24)return;const grb=b.reduce((v,x)=>v*2+x,0),s=bus.devices.state(p);receiveWs2812(s,grb);bus.devices.touch(s);});
  }
  bytes(buffer,count,r){int(count,1,256,'전송 길이');if(typeof buffer==='string'){if(count>buffer.length+1)throw new Error('문자열 범위를 벗어난 전송');return Array.from({length:count},(_,i)=>buffer.charCodeAt(i)||0);}return Array.from({length:count},(_,i)=>int(r.get(r.pointerCell(buffer,i)),0,255,'전송 바이트'));}
  // What only the F1 has: the AFIO clock and remaps, the ADC clock prescaler and calibration. The older CAN example asks
  // which remaps were called.
  callF1(name,args,r){const answer=r._list(172,0,0,name,args[0]);if(answer.length&&name.startsWith('__HAL_AFIO_REMAP_'))this.remaps.add(name);return answer.length?answer[0]:undefined;}
  call(name,args,r){
    // UNUSED(x) (stm32*xx_hal_def.h) only silences a compiler warning.
    if(name==='UNUSED')return 0;
    this.runtime=r;this.bind(r);if(this.f1){const out=this.callF1(name,args,r);if(out!==undefined)return out;}const catalogResult=this.catalog.call(name,args,r);if(catalogResult!==undefined)return catalogResult;
    for(const ext of this.extensions){const out=ext.call?.(name,args,r);if(out!==undefined)return out;}
    const asked=r._list(201,0,0,name,...args);if(asked.length)return asked[0];
    const core=r._list(171,0,0,name,...args);if(core.length)return core[0];
    if(/^HAL_(UART|I2C|SPI|ADC|TIM_(Base|PWM|OC|IC|Encoder))_Init$/.test(name)){r._list(209,0,0,name,...args);return 0;}
    if(name==='HAL_TIM_PWM_Start_DMA'||name==='HAL_TIM_PWM_Stop_DMA')return r._one(208,0,0,name,...args);
    const moved=r._list(181,0,0,name,...args);if(moved.length)return moved[0];
    const timerResult=this.timerModel.call(name,args,r);if(timerResult!==undefined)return timerResult;
    const text=stringCall(name,args,r);if(text!==undefined)return text;
    if(name.startsWith('HAL_')||name.startsWith('__HAL_'))throw new Error(`지원하지 않는 HAL API: ${name}`);
    return undefined;
  }
}
