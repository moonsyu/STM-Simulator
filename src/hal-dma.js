import {readElement,writeElement,readBytes,checkRange} from './hal-memory.js';
import {receiveWs2812} from './rgb-color.js';
import {rustTable} from './rust-core.js';
// STM32F446 DMA1/DMA2 streams and the peripheral DMA paths of the HAL interpreter.
// The streams, the checks of a handle and the transfer engine are in Rust (rust/stm-core/src/interp/haldma.rs; feature
// 62): HAL_DMA_xxx runs there beside the program. The UART, ADC, SPI and I2C paths are there too (halbus.rs, halcore.rs).
// The timer PWM path below reaches the part models (the WS2812 LEDs), so it describes a transfer here — what an item does, what the half, the end and the
// interrupts call — and the engine asks for each by the transfer's number.
// Transfers take peripheral time (UART byte frames, ADC conversions, SPI/I2C clocks, timer periods)
// and move data into / out of the user's C arrays item by item.
export const DMA_STREAMS=['DMA1','DMA2'].flatMap(d=>Array.from({length:8},(_,i)=>`${d}_Stream${i}`));
// RM0390 tables 28/29: request -> [stream, channel] options.
export const DMA_REQUESTS=rustTable('hal_dma_requests');
export const DMA_CONSTANTS={...Object.fromEntries(DMA_STREAMS.map(s=>[s,s])),...Object.fromEntries(Array.from({length:8},(_,i)=>['DMA_CHANNEL_'+i,i*0x2000000])),
 DMA_PERIPH_TO_MEMORY:0,DMA_MEMORY_TO_PERIPH:0x40,DMA_MEMORY_TO_MEMORY:0x80,DMA_PINC_ENABLE:0x200,DMA_PINC_DISABLE:0,DMA_MINC_ENABLE:0x400,DMA_MINC_DISABLE:0,
 DMA_PDATAALIGN_BYTE:0,DMA_PDATAALIGN_HALFWORD:0x800,DMA_PDATAALIGN_WORD:0x1000,DMA_MDATAALIGN_BYTE:0,DMA_MDATAALIGN_HALFWORD:0x2000,DMA_MDATAALIGN_WORD:0x4000,
 DMA_NORMAL:0,DMA_CIRCULAR:0x100,DMA_PFCTRL:0x20,DMA_PRIORITY_LOW:0,DMA_PRIORITY_MEDIUM:0x10000,DMA_PRIORITY_HIGH:0x20000,DMA_PRIORITY_VERY_HIGH:0x30000,
 DMA_FIFOMODE_DISABLE:0,DMA_FIFOMODE_ENABLE:4,DMA_FIFO_THRESHOLD_1QUARTERFULL:0,DMA_FIFO_THRESHOLD_HALFFULL:1,DMA_FIFO_THRESHOLD_3QUARTERSFULL:2,DMA_FIFO_THRESHOLD_FULL:3,
 DMA_MBURST_SINGLE:0,DMA_MBURST_INC4:0x800000,DMA_PBURST_SINGLE:0,DMA_PBURST_INC4:0x200000,DMA_IT_TC:0x10,DMA_IT_HT:0x08,DMA_IT_TE:0x04,DMA_IT_DME:0x02,DMA_IT_FE:0x80,
 HAL_DMA_FULL_TRANSFER:0,HAL_DMA_HALF_TRANSFER:1,HAL_DMA_XFER_CPLT_CB_ID:0,HAL_DMA_XFER_HALFCPLT_CB_ID:1,HAL_DMA_XFER_M1CPLT_CB_ID:2,HAL_DMA_XFER_M1HALFCPLT_CB_ID:3,HAL_DMA_XFER_ERROR_CB_ID:4,HAL_DMA_XFER_ABORT_CB_ID:5,HAL_DMA_XFER_ALL_CB_ID:6,
 HAL_DMA_STATE_RESET:0,HAL_DMA_STATE_READY:1,HAL_DMA_STATE_BUSY:2,HAL_DMA_STATE_TIMEOUT:3,HAL_DMA_STATE_ERROR:4,HAL_DMA_STATE_ABORT:5,
 HAL_DMA_ERROR_NONE:0,HAL_DMA_ERROR_TE:1,HAL_DMA_ERROR_FE:2,HAL_DMA_ERROR_DME:4,HAL_DMA_ERROR_TIMEOUT:0x20,HAL_DMA_ERROR_PARAM:0x40,HAL_DMA_ERROR_NO_XFER:0x80,
 TIM_DMA_ID_UPDATE:0,TIM_DMA_ID_CC1:1,TIM_DMA_ID_CC2:2,TIM_DMA_ID_CC3:3,TIM_DMA_ID_CC4:4,TIM_DMA_ID_COMMUTATION:5,TIM_DMA_ID_TRIGGER:6,
 HAL_UART_RXEVENT_TC:0,HAL_UART_RXEVENT_HT:1,HAL_UART_RXEVENT_IDLE:2,HAL_UART_RECEPTION_STANDARD:0,HAL_UART_RECEPTION_TOIDLE:1,UART_IT_IDLE:0x10,UART_IT_RXNE:0x20,UART_IT_TC:0x40,UART_IT_TXE:0x80,UART_IT_PE:0x100,UART_IT_ERR:1,
 ADC_SCAN_ENABLE:1,ADC_EOC_SEQ_CONV:0,ADC_CLOCK_SYNC_PCLK_DIV2:0,ADC_CLOCK_SYNC_PCLK_DIV6:0x20000,ADC_CLOCK_SYNC_PCLK_DIV8:0x30000,ADC_SAMPLETIME_15CYCLES:1,ADC_SAMPLETIME_28CYCLES:2,ADC_SAMPLETIME_56CYCLES:3,ADC_SAMPLETIME_84CYCLES:4,ADC_SAMPLETIME_112CYCLES:5,ADC_SAMPLETIME_144CYCLES:6,
 ADC_CHANNEL_16:16,ADC_CHANNEL_17:17,ADC_CHANNEL_18:18,ADC_CHANNEL_TEMPSENSOR:16,ADC_CHANNEL_VREFINT:17,ADC_CHANNEL_VBAT:18,HAL_ADC_STATE_READY:1,HAL_I2C_ERROR_NONE:0,HAL_I2C_ERROR_BERR:1,HAL_I2C_ERROR_ARLO:2,HAL_I2C_ERROR_AF:4,HAL_I2C_ERROR_OVR:8,HAL_I2C_ERROR_DMA:16,HAL_I2C_ERROR_TIMEOUT:32,
 HAL_SPI_ERROR_NONE:0,HAL_SPI_ERROR_MODF:1,HAL_SPI_ERROR_CRC:2,HAL_SPI_ERROR_OVR:4,HAL_SPI_ERROR_DMA:16};
const int=(v,min,max,label)=>{if(!Number.isInteger(v)||v<min||v>max)throw new Error(`${label}: ${min}~${max} 범위의 정수가 필요합니다.`);return v;};
const STREAM={busy:0,paused:1,circular:2,base:3,index:4,count:5,remaining:6,gen:7,inited:8,handle:9};
export class HalDma{
 constructor(hal){this.hal=hal;this.bound=null;this.faces=new Map();this.specs=new Map();this.current=new Map();this.next=0;}
 // The streams of this adapter on the Rust side of the runtime, made when a program first asks.
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal,spec=token=>this.specs.get(token);
  Object.assign(r._hostFns,{'dma.notice':irq=>{hal.noticeIrq.add(irq);},'dma.queue':(irq,key,token)=>{hal.queue(irq,()=>r._job(token),key);},
   'dma.item':(token,i)=>{spec(token).item(i,r);},'dma.done':token=>{spec(token).onDone?.(r);},
   'dma.interrupt':(token,half,irq,key)=>{const s=spec(token),job=half?s.onHalf:s.onComplete;if(job)hal.queue(irq,job,key);}});
  r._list(100,0,0,String(hal.config.family),!!hal.f1,hal.clocks?.hclk??hal.config.timerClockHz);
 }
 // A stream as the peripheral paths read it: the same object each time for a stream.
 face(id){
  if(this.faces.has(id))return this.faces.get(id);
  const dma=this,face={id,irq:id+'_IRQn'};
  for(const [name,which]of Object.entries(STREAM))Object.defineProperty(face,name,{enumerable:true,get(){return dma.bound._one(108,which,0,id);},set(value){dma.bound._list(109,which,0,id,value);}});
  this.faces.set(id,face);return face;
 }
 // ---- DMA handles ----
 state(h,r=this.bound){this.bind(r);return this.face(r._one(103,0,0,h));}
 // Handle linked with __HAL_LINKDMA(handle, field, hdma).
 linked(r,handle,field,label){this.bind(r);const [h,id,ptr]=r._list(104,0,0,handle,field,label);return {h,st:this.face(id),ptr};}
 check(link,request,direction){this.bound._list(105,0,0,link.h,request,direction);return link;}
 widths(h){const [mem,periph,minc,pinc,circular]=this.bound._list(106,0,0,h);return {mem,periph,minc,pinc,circular};}
 // ---- transfer engine: `spec` is {count, itemUs, item(i), onHalf, onComplete, onDone, phase:'start', external, it} ----
 start(r,link,spec){
  if(link.st.busy)return 2;
  const token=++this.next,how=(spec.phase==='start'?1:0)|(spec.external?2:0)|(spec.it!==false?4:0);
  this.specs.delete(this.current.get(link.st.id));this.current.set(link.st.id,token);this.specs.set(token,spec);
  return r._one(107,0,0,link.h,link.ptr,spec.count,token,spec.itemUs,how);
 }
 advance(r,st){r._list(110,3,0,st.id);}
 stop(st){if(st)this.bound._list(110,0,0,st.id);}
 pause(st){if(st)this.bound._list(110,1,0,st.id);}
 resume(st){if(st)this.bound._list(110,2,0,st.id);}
 // ---- user-level API ----
 invoke(name,args,r){
  if(name==='HAL_DMA_IRQHandler'){this.bind(r);const h=r.get(r.pointerCell(args[0]));if(h?.type!=='DMA_HandleTypeDef')throw new Error('DMA_HandleTypeDef 포인터가 필요합니다.');return this.hal.drain(r,this.state(h,r).irq);}
  if(name==='HAL_DMA_PollForTransfer'){this.bind(r);return r._drive(()=>r._spawn(102,...args));}
  return null;
 }
 call(name,args,r){
  if(/^(__)?HAL_DMA_|^__HAL_RCC_DMA[12]_CLK_ENABLE$/.test(name)){this.bind(r);const answer=r._list(101,0,0,name,...args);if(answer.length)return answer[0];}
  return this.peripheral(name,args,r);
 }
 // ---- peripherals ----
 peripheral(name,args,r){
  if(name==='HAL_TIM_PWM_Start_DMA'||name==='HAL_TIM_PWM_Stop_DMA')return this.timPwm(name,args,r);
  return undefined;
 }
 // UART reception through DMA is fed by arriving bytes, in the engine's side (halbus.rs).
 poll(r){if(this.hal.serials.size&&this.hal.bound===r)r._list(184,0,0);}
 timPwm(name,args,r){
  const hal=this.hal,tm=hal.timerModel,[a,b,c,d]=args,s=tm.get(a,r),ch=tm.channel(s,b),{h}=hal.requireHandle(a,r,'TIM');this.timJobs??=new Map();const key=s.id+':'+b;
  if(name==='HAL_TIM_PWM_Stop_DMA'){const job=this.timJobs.get(key);if(job){this.stop(job.st);this.timJobs.delete(key);}tm.freeze(s,r.microTime);ch.active=false;tm.syncActive(s,r);tm.pwm(s,ch,r);return 0;}
  if(ch.kind!=='PWM')throw new Error('HAL_TIM_PWM_Start_DMA: PWM 채널이 필요합니다.');if(this.timJobs.has(key))return 2;int(d,1,65535,'PWM DMA 길이');
  const n=b/4+1,slot=h.fields.hdma.value.cells[n].value;if(slot?.kind!=='pointer')throw new Error(`${s.id}: __HAL_LINKDMA(htim, hdma[TIM_DMA_ID_CC${n}], hdma_…)가 필요합니다.`);
  return this._timStart(r,s,ch,n,a,c,d,key);
 }
 _timStart(r,s,ch,n,a,buffer,count,key){
  const hal=this.hal,tm=hal.timerModel,{h}=hal.requireHandle(a,r,'TIM'),ptr=h.fields.hdma.value.cells[n].value,dh=r.get(r.pointerCell(ptr));if(dh?.type!=='DMA_HandleTypeDef')throw new Error(`${s.id}: hdma[CC${n}]에 DMA 핸들이 필요합니다.`);const st=this.state(dh,r);if(!st.inited||st.handle!==dh)throw new Error(`${s.id}: HAL_DMA_Init(${st.id})이 필요합니다.`);const link=this.check({h:dh,st,ptr},`${s.id}_CH${n}`,0x40),w=this.widths(dh);
  checkRange(r,buffer,count*w.mem,'PWM DMA 버퍼');const period=tm.period(s),hz=tm.hz(s)/period,itemUs=1e6/hz,fast=hz>2000,line=`${s.id}.CH${n}`,pin=ch.pin,bits=[];
  if(hal.buses.signals)hal.buses.signals.define(line,{label:`${s.id} CH${n} PWM`,pins:[pin],protocol:'gpio'});
  tm.freeze(s,r.microTime);ch.active=true;ch.it=false;tm.syncActive(s,r);if(fast){r.call('pinMode',[pin,'OUTPUT']);r.call('digitalWrite',[pin,0]);}const job={st};this.timJobs.set(key,job);
  const setChannel=fn=>function*(){h.fields.Channel.value=1<<(n-1);try{yield* fn();}finally{h.fields.Channel.value=0;}};
  return this.start(r,link,{count,itemUs,item:(i)=>{ch.pulse=readElement(r,buffer,i,w.mem);const t=st.base+i*itemUs,hi=Math.min(1,ch.pulse/period);
    if(hal.buses.signals){hal.buses.signals.edge(line,t,hi>0?1:0);if(hi>0&&hi<1)hal.buses.signals.edge(line,t+hi*itemUs,0);}
    if(fast){if(ch.pulse>0)bits.push(hi>.5?1:0);else if(bits.length){this.ws2812(pin,bits.splice(0));}}else tm.pwm(s,ch,r);},
   onHalf:setChannel(function*(){yield* hal.userCall(r,'HAL_TIM_PWM_PulseFinishedHalfCpltCallback',[a]);}),
   onComplete:setChannel(function*(){yield* hal.userCall(r,'HAL_TIM_PWM_PulseFinishedCallback',[a]);}),
   onDone:()=>{if(fast&&bits.length)this.ws2812(pin,bits.splice(0));if(!st.circular)this.timJobs.delete(key);if(fast)r.call('digitalWrite',[pin,0]);}});
 }
 // WS2812-style decoding of a fast PWM duty sequence (>50 % = 1). 24 bits GRB per LED.
 ws2812(pin,bits){
  const bus=this.hal.buses,parts=bus.project.components.filter(p=>p.catalogVariant?.startsWith('rgb-')&&bus.powered(p)&&bus.same(bus.terminal(p,5),bus.pin(pin)));
  parts.forEach((p,k)=>{const b=bits.slice(k*24,k*24+24);if(b.length<24)return;const grb=b.reduce((v,x)=>v*2+x,0),s=bus.devices.state(p);receiveWs2812(s,grb);bus.devices.touch(s);});
  this.ws2812Frames=(this.ws2812Frames||0)+1;
 }
}
