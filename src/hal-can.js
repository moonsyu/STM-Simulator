// HAL_CAN_* (stm32f4xx_hal_can.c / stm32f1xx_hal_can.c) for the built-in interpreter (feature 65): the driver's steps
// function by function on the emulator's bxCAN model (src/emu/stm32f446/can.js, the model itself is in Rust), so the
// registers, the filters, the mailboxes, the FIFOs, the test modes and the interrupts are the ones a built firmware
// meets, and both engines share one model of the hardware.
//
// The bus is the circuit's (can-bus.js): a controller is on a bus through a powered CAN transceiver part on its TX and
// RX pins, two controllers hear each other when their transceivers share CANH and CANL, and the virtual CAN node (the
// serial monitor's "CAN 가상 노드") is on every bus a transceiver makes — it acknowledges, shows the frames it hears and
// puts the lines typed there on the bus. Without a transceiver nobody acknowledges: the frame ends in an ACK error, as
// on a board whose CAN pins go nowhere.
// The loopback modes need no transceiver (the frame returns inside the controller).
//
// The driver's functions are in Rust (rust/stm-core/src/interp/halcan.rs; feature 62) and run beside the program there.
// This side keeps the controllers' models with their clock, events and interrupt lines, and the bus of the circuit.
import {Can} from './emu/stm32f446/can.js';
import {CanBus} from './can-bus.js';
import {CAN_IDS,canIrqs,canTiming} from './can-config.js';
import {rustTable} from './rust-core.js';

export const CAN_HAL_CONSTANTS=rustTable('hal_can_constants');
const MSR=0x04;

export class HalCan{
 constructor(hal){this.hal=hal;this.bound=null;this.devs=new Map();this.lines=new Map();this.warned=new Set();this.wires=new CanBus(hal.buses,(id,role)=>Object.keys(hal.config.pins).find(p=>hal.config.pins[p].function===`${id}_${role}`));}
 /** What the virtual node heard, one line a frame. */
 get output(){return this.wires.output;}
 enabled(){return CAN_IDS.some(id=>this.hal.config.peripherals[id]?.enabled);}
 pclk1(){return this.clock??=canTiming(this.hal.config,CAN_IDS.find(id=>this.hal.config.peripherals[id])??'CAN1').pclk1;}
 // The model of an instance, with the interpreter's clock, events and interrupt queue behind it. CAN2 works through
 // CAN1's filter banks, so CAN1's model is there for it even when CAN1 is not used.
 dev(id,r){
  let d=this.devs.get(id);
  if(!d){
   const self=this,soc={r,sync(){},clock:{get pclk1(){return self.pclk1();}},nowUs:()=>soc.r?.microTime??0,
    after:(us,fn)=>{let off=false;soc.r.event((soc.r.microTime+us)/1000,()=>{if(!off)fn();});return {cancel(){off=true;}};},
    irqNumber:(n,key,active)=>self.lines.set(`${id}:${key.at(-1)}`,!!active),
    canBus:(can,frame)=>self.bus(soc.r,id,frame)};
   d={soc,handle:null};this.devs.set(id,d);
   if(id==='CAN2')soc.can1=this.dev('CAN1',r).can;
   d.can=new Can(soc,id);
  }
  if(r)d.soc.r=r;return d;
 }
 // The controllers of this adapter on the Rust side of the runtime, made when a program first asks.
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal,can=id=>this.dev(id,r).can;
  Object.assign(r._hostFns,{'can.read':(id,off)=>can(id).read(off,4)>>>0,'can.write':(id,off,v)=>{can(id).write(off,v>>>0,4);},'can.update':id=>{can(id).update();},
   'can.own':(id,on)=>{this.dev(id,r).handle=!!on;},'can.reset':id=>{can(id).reset();for(let a=0;a<4;a++)this.lines.delete(`${id}:${a}`);},'can.notice':irq=>{hal.noticeIrq.add(irq);}});
  r._list(140,0,0,String(hal.config.family),CAN_IDS.filter(id=>hal.family.extra[id]).join(),CAN_IDS.filter(id=>hal.config.peripherals[id]?.enabled).join());
 }
 // ---- the bus
 running(d){return !!d.handle&&!d.can.initMode();}
 // A controller asleep does not take a frame: it only wakes by it (the model does that).
 asleep(d){return !!(d.can.get(MSR)&2);}
 /** The controllers that hear the bus now, for the other boards of the circuit (can-bus.js `peers`). */
 controllers(){
  return [...this.devs].filter(([id,d])=>this.hal.config.peripherals[id]?.enabled&&this.running(d)).map(([id,d])=>({id,receive:frame=>{d.can.receive(frame);const r=d.soc.r;r?.event(r.microTime/1000,()=>{});}}));
 }
 // A frame a controller sends in normal mode: whether somebody on its bus acknowledged it.
 bus(r,id,frame){
  const w=this.wires,text=w.text(frame),hal=this.hal;
  if(!w.hear(id,frame)){hal.buses.report(r,'CAN',`${id} TX ${text} · 트랜시버 없음 (ACK 없음)`);return false;}
  for(const other of CAN_IDS){
   const o=other===id?null:this.devs.get(other);if(!o||!this.running(o)||!w.linked(id,other))continue;
   o.can.receive(frame);
  }
  // The controllers of the other STM32 boards on this bus (feature 66).
  w.deliver(id,frame);
  hal.buses.report(r,'CAN',`${id} TX ${text}`);return true;
 }
 /** A line the serial monitor sends to the virtual CAN node: its frame goes to every controller a transceiver puts on a
  *  bus. 0 when the line is not a frame (or no CAN instance is on), else the line's length. */
 send(text,r){
  if(!this.enabled())return 0;const line=this.wires.parse(text);if(!line)return 0;
  let heard=false;
  for(const [id,d]of this.devs){if(r)d.soc.r=r;if(!this.hal.config.peripherals[id]?.enabled||!this.running(d)||!this.wires.transceiver(id))continue;if(!this.asleep(d))heard=true;d.can.receive(line.frame);}
  if(this.wires.spread(line.frame))heard=true;
  if(r)this.hal.buses.report(r,'CAN',`가상 노드 TX ${line.text}${heard?'':' · 듣는 컨트롤러 없음'}`);
  return String(text).length;
 }
 // ---- interrupts: a line that is active is served while its NVIC line is on (level triggered, as the hardware's).
 poll(r){
  const hal=this.hal;
  for(const [id,d]of this.devs){
   if(!d.handle)continue;const irqs=canIrqs(hal.config.family,id);
   for(let a=0;a<4;a++){
    if(!this.lines.get(`${id}:${a}`))continue;const irq=irqs[a];
    if(hal.nvic.has(irq)){if(!hal.nvicModel.active.includes(irq))hal.queue(irq,()=>r._drive(()=>r._spawn(143,id)),`${id}:line${a}`);}
    else if(!this.warned.has(irq)){this.warned.add(irq);r.warn(`[NVIC] ${irq}가 활성화되지 않아 ${id}의 인터럽트 콜백이 실행되지 않습니다. NVIC에서 ${irq}를 켜세요.`);}
   }
  }
 }
 /** The functions that wait or call back. */
 invoke(name,args,r){
  if(!/^HAL_CAN_(Init|Start|Stop|DeInit|WakeUp|IRQHandler)$/.test(name)||!this.enabled())return null;
  this.bind(r);return r._drive(()=>r._spawn(142,name,args[0]));
 }
 call(name,args,r){if(!name.startsWith('HAL_CAN_')||!this.enabled())return undefined;this.bind(r);return r._one(141,0,0,name,...args);}
}
