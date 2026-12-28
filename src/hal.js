import {CatalogPeripherals} from './catalog-peripherals.js';
import {HalTimers} from './hal-timers.js';
import {validateMcu,configProblems} from './mcu-config.js';
import {BusDevices} from './buses.js';
import {isSerial} from './serial-config.js';
import {stringCall,stdoutHook} from './hal-stdio.js';
import {Nvic} from './hal-nvic.js';
import {receiveWs2812} from './rgb-color.js';
import {HalDma} from './hal-dma.js';
import {HalUsart} from './hal-usart.js';
import {HalDcmi} from './hal-dcmi.js';
import {HalStorage} from './hal-storage.js';
import {HalRtc} from './hal-rtc.js';
import {HalDac} from './hal-dac.js';
import {HalCan} from './hal-can.js';
import {HalWdg,powerOnFlags} from './hal-wdg.js';
import {familyProfile} from './mcu-family.js';
import {clockFrequencies} from './clock-tree.js';
import {rustTable} from './rust-core.js';

/** HCLK of a validated MCU configuration: what SystemCoreClock and HAL_RCC_GetHCLKFreq give. */
export function coreClockHz(config){return config.clock?Math.round(clockFrequencies(config.family,config.clock).hclk):config.timerClockHz;}
/** The constants of the HAL headers (rust/stm-core/src/data/hal_constants.json): the F446RE's … */
const TABLES=rustTable('hal_constants');
export const HAL_CONSTANTS=TABLES.all;
/** … and what the C source of a project of a family may use. */
export const halConstantsFor=family=>familyProfile(family).pinMux==='remap'?TABLES.f1:HAL_CONSTANTS;

const int=(value,min,max,label)=>{if(!Number.isInteger(value)||value<min||value>max)throw new Error(`${label}: ${min}~${max} 범위의 정수가 필요합니다.`);return value;};
export class HalAdapter {
  constructor(config,buses,{session}={}){this.config=validateMcu(config);/* Clock Configuration: bus clocks from the tree (null: the single APB1 timer clock). */this.clocks=this.config.clock?clockFrequencies(this.config.family,this.config.clock):null;this.family=familyProfile(this.config.family);this.f1=this.family.pinMux==='remap';this.bound=null;const errors=configProblems(this.config);if(errors.length)throw new Error(errors.join('\n'));this.buses=buses;this.serials=new Map();this.timerModel=new HalTimers(this);this.catalog=new CatalogPeripherals(this);this.nvicModel=new Nvic(this);this.session=session;this.dma=new HalDma(this);this.usart=new HalUsart(this);this.camera=new HalDcmi(this);this.storage=new HalStorage(this);this.rtc=new HalRtc(this);this.dac=new HalDac(this);this.wdg=new HalWdg(this);this.can=new HalCan(this);this.extensions=[this.dma,this.usart,this.camera,this.storage,this.rtc,this.dac,this.wdg,this.can];/* RCC_CSR reset flags (power-on until a reset passes them on: inheritReset). */this.resetFlags=powerOnFlags(this.f1);this.resetCause=null;this.listening=false;}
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
  uartWrite(channel,bytes,r){const before=channel.bus.waiting;channel.bus.call('Serial1.write',[r.array(bytes),bytes.length],r);r.api.uart?.({instance:channel.bus.uart.instance,direction:'TX',bytes,micros:r.microTime});for(const at of channel.bus.arrivals(channel.bus.waiting-before))r.event(at/1000);}
  // Reads one received byte through the RX wire model: [value, FE/PE/NE of that frame, when it came]; value -1 without one.
  uartRead(channel,r){
    if(!channel.bus.uart.ready)channel.bus.call('Serial1.read',[],r);const got=channel.bus.receive(r.microTime);if(!got)return [-1,0,0];
    const {value,error,at}=got;
    r.api.uart?.({instance:channel.bus.uart.instance,direction:'RX',bytes:[value],micros:r.microTime,...(error?{error}:{})});return [value,error,at];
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
  callback(r,name,args=[]){if(r.program.functions[name])r.runCallback(name,args);}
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
      'gpio.output':(pin,openDrain,pull,level)=>{r.call('pinMode',[pin,'OUTPUT']);r.gpio[pin].openDrain=!!openDrain;r.gpio[pin].pull=pull;r.call('digitalWrite',[pin,level]);},
      'gpio.write':(pin,level)=>{const value=level??Number(!(r.gpio[pin]?.value));if(r.gpio[pin]?.mode==='OUTPUT')r.call('digitalWrite',[pin,value]);return value;}});
    const of=list=>list?.values??[],bus=this.buses;
    Object.assign(r._hostFns,{'bus.openUart':(id,baud)=>{const {bus}=this.uart(id);bus.call('Serial1.setPins',[this.pinFor(id+'_RX'),this.pinFor(id+'_TX')],r);bus.call('Serial1.begin',[baud],r);},
      'bus.useI2c':(id,clock)=>{this.useI2c(id,clock,r);},'bus.useSpi':(id,clock,slave)=>{this.useSpi(id,clock,!!slave,r);},'bus.ownAddress':own=>{this.i2cOwn=own;},
      // The PWM DMA: its line of the logic analyzer, and the LEDs a fast sequence is for.
      'pwm.line':(id,n,pin)=>{bus.signals?.define(`${id}.CH${n}`,{label:`${id} CH${n} PWM`,pins:[pin],protocol:'gpio'});},'pwm.edge':(line,at,level)=>{bus.signals?.edge(line,at,level);},'pwm.leds':(pin,bits)=>{this.leds(pin,of(bits));}});
    Object.assign(r._hostFns,{'bus.line':id=>this.uart(id).bus._ptr,'bus.uartWrite':(id,bytes)=>{this.uartWrite(this.uart(id),of(bytes),r);},
      'bus.uartRead':id=>({kind:'initializer',values:this.uartRead(this.uart(id),r)}),
      'bus.i2cClock':()=>bus.wire.clock,'bus.i2cReady':addr=>{bus.call('Wire.beginTransmission',[addr],r);return Number(bus.call('Wire.endTransmission',[],r)===0);},
      'bus.i2cSend':(addr,bytes)=>{bus.call('Wire.beginTransmission',[addr],r);for(const byte of of(bytes))bus.call('Wire.write',[byte],r);return Number(bus.call('Wire.endTransmission',[],r)===0);},
      'bus.i2cTake':(addr,count)=>({kind:'initializer',values:bus.call('Wire.requestFrom',[addr,count],r)===count?Array.from({length:count},()=>bus.call('Wire.read',[],r)):[]}),
      'bus.i2cWrite':(addr,bytes,at)=>{const x=bus.i2cWrite(addr,of(bytes),r,at);return x.ok?0:x.busError?2:1;},'bus.i2cRead':(addr,count,at)=>{const x=bus.i2cRead(addr,count,r,at);return {kind:'initializer',values:x.ok?[0,...x.data]:[x.busError?2:1]};},
      'bus.spiClock':()=>bus.spi.clock,'bus.spiTransfer':value=>bus.call('SPI.transfer',[value],r),'bus.spiExchange':(value,at)=>bus.spiExchange(value,r,at),
      'bus.report':(protocol,text)=>{bus.report(r,protocol,text);},'bus.changed':()=>{r.api.changed?.(r.microTime);}});
    r._list(180,0,0);const config=JSON.stringify(this.config);
    this.hook=stdoutHook(r.program);r._list(212,this.hook,0);
    r._list(200,this.nvicModel._h,0,config);this.timerModel.bind(r);this.dma.bind(r);this.catalog.bind(r);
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
  // What only the F1 has: the AFIO clock and remaps, the ADC clock prescaler and calibration.
  callF1(name,args,r){const answer=r._list(172,0,0,name,args[0]);return answer.length?answer[0]:undefined;}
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
