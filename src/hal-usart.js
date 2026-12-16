import {encodeUsartSync,risingSamples} from './signals.js';
import {isSerial} from './serial-config.js';
// Synchronous USART (HAL_USART): master clock on the CK pin, data LSB first on TX, sampled RX.
// SPI-style shift devices wired to CK/TX/CS receive the bits they latch on rising CK edges,
// so CPOL/CPHA/LastBit mistakes show up as shifted or missing bits like on real hardware.
// The handles and the transfers (blocking, interrupt, DMA) are in Rust (rust/stm-core/src/interp/halusart.rs; feature
// 62) and run beside the program there. This side keeps the wires of a port: its pins, the edges of a frame and the
// devices that latch them, which reach the buses and the part models.
export const USART_CONSTANTS={USART_WORDLENGTH_8B:0,USART_WORDLENGTH_9B:0x1000,USART_STOPBITS_1:0,USART_STOPBITS_0_5:0x1000,USART_STOPBITS_2:0x2000,USART_STOPBITS_1_5:0x3000,USART_PARITY_NONE:0,USART_PARITY_EVEN:0x400,USART_PARITY_ODD:0x600,
 USART_MODE_RX:4,USART_MODE_TX:8,USART_MODE_TX_RX:12,USART_POLARITY_LOW:0,USART_POLARITY_HIGH:0x400,USART_PHASE_1EDGE:0,USART_PHASE_2EDGE:0x200,USART_LASTBIT_DISABLE:0,USART_LASTBIT_ENABLE:0x100,
 USART_CLOCK_DISABLE:0,USART_CLOCK_ENABLE:0x800,HAL_USART_STATE_RESET:0,HAL_USART_STATE_READY:1,HAL_USART_STATE_BUSY:2,HAL_USART_STATE_BUSY_TX:0x12,HAL_USART_STATE_BUSY_RX:0x22,HAL_USART_STATE_BUSY_TX_RX:0x32,HAL_USART_ERROR_NONE:0};
const reverse8=v=>{let o=0;for(let i=0;i<8;i++)o|=((v>>i)&1)<<(7-i);return o;};
export class HalUsart{
 constructor(hal){this.hal=hal;this.bound=null;this.ports=[];}
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal;
  Object.assign(r._hostFns,{'usart.config':id=>{const c=hal.config.peripherals[id];return {kind:'initializer',values:[Number(isSerial(id)&&!!c?.enabled),Number(c?.mode==='synchronous'),c?.baud,c?.cpol??0,c?.cpha??0,c?.lastBit??0]};},
   'usart.callback':(name,ptr)=>{hal.callback(r,name,[ptr]);},'usart.open':(...a)=>this.open(r,...a),'usart.exchange':(n,value,at)=>this.exchange(r,this.ports[n],value,at),
   'usart.report':text=>{hal.buses.report(r,'USART',text);r.api.changed?.(r.microTime);},'usart.notice':irq=>{hal.noticeIrq.add(irq);},'usart.dma':()=>{hal.dma.bind(r);},
   'usart.queue':(irq,key,token)=>{hal.queue(irq,()=>r._job(token),key);}});
  r._list(133,0,0);
 }
 // The wires of a port: its pins at rest and the lines of the logic analyzer. Answers the number it is kept under.
 open(r,id,baud,cpol,cpha,lastBit){
  const hal=this.hal,p={id,baud,cpol,cpha,lastBit:!!lastBit,ck:hal.pinFor(id+'_CK'),tx:hal.pinFor(id+'_TX'),rx:hal.pinFor(id+'_RX'),acc:0,bits:0};
  r.call('pinMode',[p.ck,'OUTPUT']);r.call('digitalWrite',[p.ck,p.cpol]);r.call('pinMode',[p.tx,'OUTPUT']);r.call('digitalWrite',[p.tx,1]);r.call('pinMode',[p.rx,'INPUT']);
  const sig=hal.buses.signals;if(sig){const g={group:id+'.SYNC',busLabel:`${id} 동기`,protocol:'usart-sync',params:{cpol:p.cpol,cpha:p.cpha,lsbFirst:true,clockHz:p.baud}};for(const [role,pin]of [['ck',p.ck],['tx',p.tx],['rx',p.rx]])sig.define(`${id}.SYNC.${role.toUpperCase()}`,{...g,label:role.toUpperCase(),pins:[pin],params:{...g.params,role}});}
  return this.ports.push(p)-1;
 }
 // One frame at time t: drive CK/TX, let wired shift devices latch, sample RX.
 exchange(r,p,value,t){
  const hal=this.hal,bus=hal.buses,e=encodeUsartSync(t,value&255,{baud:p.baud,cpol:p.cpol,cpha:p.cpha,lastBit:p.lastBit,noise:bus.noise});
  const sig=bus.signals;if(sig){sig.write(`${p.id}.SYNC.CK`,e.ck);sig.write(`${p.id}.SYNC.TX`,e.tx);}
  let answer=null;
  for(const bit of risingSamples(e.ck,e.tx)){p.acc=((p.acc<<1)|bit)&255;if(++p.bits===8){p.bits=0;answer=this.device(r,p,p.acc);}}
  let rx=answer==null?255:reverse8(answer);if(bus.same(bus.pin(p.tx),bus.pin(p.rx)))rx=value&255;
  if(sig){const T=1e6/p.baud,rxe=[[t,1]];for(let i=0;i<8;i++)rxe.push([t+(i+1)*T,(rx>>i)&1]);rxe.push([t+9*T,1]);sig.write(`${p.id}.SYNC.RX`,rxe);}
  return rx;
 }
 device(r,p,value){const s=this.hal.buses.spi,saved={sck:s.sck,mosi:s.mosi,miso:s.miso};Object.assign(s,{sck:p.ck,mosi:p.tx,miso:p.rx});try{return this.hal.buses.spiRespond(value,r);}finally{Object.assign(s,saved);}}
 invoke(name,args,r){
  if(name==='HAL_USART_Transmit'||name==='HAL_USART_Receive'||name==='HAL_USART_TransmitReceive'){this.bind(r);return r._drive(()=>r._spawn(131,name,...args));}
  if(name==='HAL_USART_IRQHandler'){this.bind(r);return this.hal.drain(r,r._one(132,0,0,args[0])+'_IRQn');}
  return null;
 }
 call(name,args,r){if(!name.startsWith('HAL_USART_'))return undefined;this.bind(r);return r._one(130,0,0,name,...args);}
}
