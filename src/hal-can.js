// HAL_CAN_* (stm32f4xx_hal_can.c / stm32f1xx_hal_can.c) for the built-in interpreter (feature 65): the driver's steps
// function by function on the emulator's bxCAN model (src/emu/stm32f446/can.js, the model itself is in Rust), so the
// registers, the filters, the mailboxes, the FIFOs, the test modes and the interrupts are the ones a built firmware
// meets, and both engines share one model of the hardware.
//
// The bus is the circuit's: a controller is on a bus when a powered CAN transceiver part has its CAN-TX on the
// controller's TX pin and its CAN-RX on the RX pin; two controllers hear each other when their transceivers' CANH are
// one net and their CANL another. A frame sent in normal mode is acknowledged by another controller on the bus that is
// running (not in silent mode), and by the virtual CAN node — the serial monitor's "CAN 가상 노드", which is on every bus
// a transceiver makes: it shows the frames it hears and puts the lines typed there on the bus. Without a transceiver
// nobody acknowledges: the frame ends in an ACK error, as on a board whose CAN pins go nowhere.
// The loopback modes need no transceiver (the frame returns inside the controller).
//
// Differences from the driver: the 10 ms timeouts of HAL_CAN_Init / Start / Stop cannot run out (the model answers the
// mode requests within the time the driver waits); the time stamp of a received frame is 0 (no time triggered mode).
import {Can} from './emu/stm32f446/can.js';
import {parseCanLine,formatCanFrame} from './emu/ra6e1/can.js';
import {CAN_IDS,isCan,canIrqs,canTiming} from './can-config.js';

const tq=(prefix,count,shift)=>Object.fromEntries(Array.from({length:count},(_,i)=>[`${prefix}_${i+1}TQ`,(i<<shift)>>>0]));
export const CAN_HAL_CONSTANTS={CAN1:'CAN1',CAN2:'CAN2',GPIO_AF9_CAN1:9,GPIO_AF9_CAN2:9,
 CAN_MODE_NORMAL:0,CAN_MODE_LOOPBACK:0x40000000,CAN_MODE_SILENT:0x80000000,CAN_MODE_SILENT_LOOPBACK:0xC0000000,
 ...tq('CAN_SJW',4,24),...tq('CAN_BS1',16,16),...tq('CAN_BS2',8,20),
 CAN_ID_STD:0,CAN_ID_EXT:4,CAN_RTR_DATA:0,CAN_RTR_REMOTE:2,
 CAN_FILTERMODE_IDMASK:0,CAN_FILTERMODE_IDLIST:1,CAN_FILTERSCALE_16BIT:0,CAN_FILTERSCALE_32BIT:1,CAN_FILTER_DISABLE:0,CAN_FILTER_ENABLE:1,CAN_FILTER_FIFO0:0,CAN_FILTER_FIFO1:1,
 CAN_RX_FIFO0:0,CAN_RX_FIFO1:1,CAN_TX_MAILBOX0:1,CAN_TX_MAILBOX1:2,CAN_TX_MAILBOX2:4,
 CAN_IT_TX_MAILBOX_EMPTY:0x1,CAN_IT_RX_FIFO0_MSG_PENDING:0x2,CAN_IT_RX_FIFO0_FULL:0x4,CAN_IT_RX_FIFO0_OVERRUN:0x8,CAN_IT_RX_FIFO1_MSG_PENDING:0x10,CAN_IT_RX_FIFO1_FULL:0x20,CAN_IT_RX_FIFO1_OVERRUN:0x40,
 CAN_IT_ERROR_WARNING:0x100,CAN_IT_ERROR_PASSIVE:0x200,CAN_IT_BUSOFF:0x400,CAN_IT_LAST_ERROR_CODE:0x800,CAN_IT_ERROR:0x8000,CAN_IT_WAKEUP:0x10000,CAN_IT_SLEEP_ACK:0x20000,
 HAL_CAN_STATE_RESET:0,HAL_CAN_STATE_READY:1,HAL_CAN_STATE_LISTENING:2,HAL_CAN_STATE_SLEEP_PENDING:3,HAL_CAN_STATE_SLEEP_ACTIVE:4,HAL_CAN_STATE_ERROR:5,
 HAL_CAN_ERROR_NONE:0,HAL_CAN_ERROR_EWG:0x1,HAL_CAN_ERROR_EPV:0x2,HAL_CAN_ERROR_BOF:0x4,HAL_CAN_ERROR_STF:0x8,HAL_CAN_ERROR_FOR:0x10,HAL_CAN_ERROR_ACK:0x20,HAL_CAN_ERROR_BR:0x40,HAL_CAN_ERROR_BD:0x80,HAL_CAN_ERROR_CRC:0x100,
 HAL_CAN_ERROR_RX_FOV0:0x200,HAL_CAN_ERROR_RX_FOV1:0x400,HAL_CAN_ERROR_TX_ALST0:0x800,HAL_CAN_ERROR_TX_TERR0:0x1000,HAL_CAN_ERROR_TX_ALST1:0x2000,HAL_CAN_ERROR_TX_TERR1:0x4000,HAL_CAN_ERROR_TX_ALST2:0x8000,HAL_CAN_ERROR_TX_TERR2:0x10000,
 HAL_CAN_ERROR_TIMEOUT:0x20000,HAL_CAN_ERROR_NOT_INITIALIZED:0x40000,HAL_CAN_ERROR_NOT_READY:0x80000,HAL_CAN_ERROR_NOT_STARTED:0x100000,HAL_CAN_ERROR_PARAM:0x200000,HAL_CAN_ERROR_INTERNAL:0x800000};
const E=CAN_HAL_CONSTANTS,OK=0,ERROR=1;
// bxCAN register offsets (RM0390 30.9).
const MCR=0x00,MSR=0x04,TSR=0x08,RF0R=0x0c,IER=0x14,ESR=0x18,BTR=0x1c,TI0R=0x180,RI0R=0x1b0,FMR=0x200,FM1R=0x204,FS1R=0x20c,FFA1R=0x214,FA1R=0x21c,F0R1=0x240;
const OUTPUT_LINES=1000;
// The error code of ESR's LEC field (1 stuff … 6 CRC).
const LEC=[0,E.HAL_CAN_ERROR_STF,E.HAL_CAN_ERROR_FOR,E.HAL_CAN_ERROR_ACK,E.HAL_CAN_ERROR_BR,E.HAL_CAN_ERROR_BD,E.HAL_CAN_ERROR_CRC,0];
// A frame of the model ({tir, ide, rtr, stid, exid, dlc, tdlr, tdhr}) as the virtual node writes one, and back.
const plain=f=>{const data=[];for(let i=0;i<Math.min(8,f.dlc);i++)data.push(((i<4?f.tdlr:f.tdhr)>>>(8*(i&3)))&0xff);return {id:f.ide?((f.stid<<18)|f.exid)>>>0:f.stid,extended:!!f.ide,remote:!!f.rtr,dlc:f.dlc,data:f.rtr?[]:data};};
const word=(d,at)=>((d[at]??0)|((d[at+1]??0)<<8)|((d[at+2]??0)<<16)|((d[at+3]??0)<<24))>>>0;
const modelFrame=f=>{const rtr=f.remote?2:0,tir=f.extended?(((f.id<<3)>>>0)|4|rtr)>>>0:(((f.id<<21)>>>0)|rtr)>>>0;return {tir,ide:f.extended?1:0,rtr:f.remote?1:0,stid:tir>>>21,exid:(tir>>>3)&0x3ffff,dlc:f.dlc,tdlr:word(f.data,0),tdhr:word(f.data,4)};};

export class HalCan{
 constructor(hal){this.hal=hal;this.devs=new Map();this.lines=new Map();this.output=[];this.sent=new Map();this.warned=new Set();}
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
 handle(ptr,r){
  const h=r.get(r.pointerCell(ptr));if(h?.type!=='CAN_HandleTypeDef')throw new Error('CAN_HandleTypeDef 포인터가 필요합니다.');
  const id=this.hal.field(h,'Instance');if(!isCan(id)||!this.hal.family.extra[id])throw new Error(`CAN 인스턴스를 확인하세요: ${id} (${CAN_IDS.filter(x=>this.hal.family.extra[x]).join(' / ')})`);
  if(!this.hal.config.peripherals[id]?.enabled)throw new Error(`${id}: Pinout & Configuration에서 주변장치를 활성화하세요.`);
  return {h,id,d:this.dev(id,r),set:(key,v)=>{h.fields[key].value=v;},get:key=>Number(h.fields[key].value)>>>0};
 }
 // ---- the bus
 pin(id,role){return Object.keys(this.hal.config.pins).find(p=>this.hal.config.pins[p].function===`${id}_${role}`);}
 /** The powered transceiver part wired to an instance's TX and RX pins, or undefined. */
 transceiver(id){
  const b=this.hal.buses,tx=this.pin(id,'TX'),rx=this.pin(id,'RX');if(!tx||!rx)return undefined;
  return b.project.components.find(p=>p.type==='catalog_can'&&b.powered(p)&&b.same(b.terminal(p,3),b.pin(tx))&&b.same(b.terminal(p,4),b.pin(rx)));
 }
 sameBus(a,c){const b=this.hal.buses;return !!a&&!!c&&a!==c&&b.same(b.terminal(a,5),b.terminal(c,5))&&b.same(b.terminal(a,6),b.terminal(c,6));}
 running(d){return !d.can.initMode()&&!(d.can.get(MCR)&2);}
 heard(text){this.output.push(text);if(this.output.length>OUTPUT_LINES)this.output.splice(0,this.output.length-OUTPUT_LINES);}
 // A frame a controller sends in normal mode: whether somebody on its bus acknowledged it.
 bus(r,id,frame){
  const t=this.transceiver(id),text=formatCanFrame(plain(frame)),hal=this.hal;
  if(!t){hal.buses.report(r,'CAN',`${id} TX ${text} · 트랜시버 없음 (ACK 없음)`);return false;}
  for(const other of CAN_IDS){
   const o=other===id?null:this.devs.get(other);if(!o||!this.running(o)||!this.sameBus(t,this.transceiver(other)))continue;
   o.can.receive(frame);
  }
  this.heard(text);const n=(this.sent.get(id)??0)+1;this.sent.set(id,n);
  Object.assign(t.catalogState??={},{transmitted:n,errors:0,lastId:plain(frame).id,lastData:plain(frame).data,loopback:false});
  hal.buses.report(r,'CAN',`${id} TX ${text}`);return true;
 }
 /** A line the serial monitor sends to the virtual CAN node: its frame goes to every controller a transceiver puts on a
  *  bus. 0 when the line is not a frame (or no CAN instance is on), else the line's length. */
 send(text,r){
  if(!this.enabled())return 0;const f=parseCanLine(text);if(!f)return 0;
  const frame=modelFrame(f);let heard=false;
  for(const [id,d]of this.devs){if(r)d.soc.r=r;if(!this.hal.config.peripherals[id]?.enabled||!this.running(d)||!this.transceiver(id))continue;d.can.receive(frame);heard=true;}
  if(r)this.hal.buses.report(r,'CAN',`가상 노드 TX ${formatCanFrame(f)}${heard?'':' · 듣는 컨트롤러 없음'}`);
  return String(text).length;
 }
 // ---- interrupts: a line that is active is served while its NVIC line is on (level triggered, as the hardware's).
 poll(r){
  const hal=this.hal;
  for(const [id,d]of this.devs){
   if(!d.handle)continue;const irqs=canIrqs(hal.config.family,id);
   for(let a=0;a<4;a++){
    if(!this.lines.get(`${id}:${a}`))continue;const irq=irqs[a];
    if(hal.nvic.has(irq)){if(!hal.nvicModel.active.includes(irq))hal.queue(irq,()=>this.serve(r,id),`${id}:line${a}`);}
    else if(!this.warned.has(irq)){this.warned.add(irq);r.warn(`[NVIC] ${irq}가 활성화되지 않아 ${id}의 인터럽트 콜백이 실행되지 않습니다. NVIC에서 ${irq}를 켜세요.`);}
   }
  }
 }
 *callback(r,d,name,extra=[]){yield* this.hal.userCall(r,name,[d.handle,...extra]);}
 // HAL_CAN_IRQHandler.
 *serve(r,id){
  const d=this.dev(id,r),can=d.can,R=off=>can.read(off,4)>>>0,W=(off,v)=>can.write(off,v>>>0,4);if(!d.handle)return 0;
  const ier=R(IER),msr=R(MSR),tsr=R(TSR),rf=[R(RF0R),R(RF0R+4)],esr=R(ESR);let code=0;
  if(ier&E.CAN_IT_TX_MAILBOX_EMPTY)for(let mb=0;mb<3;mb++){
   const s=mb*8;if(!(tsr&(1<<s)))continue;
   W(TSR,1<<s);
   if(tsr&(2<<s))yield* this.callback(r,d,`HAL_CAN_TxMailbox${mb}CompleteCallback`);
   else if(tsr&(4<<s))code|=E.HAL_CAN_ERROR_TX_ALST0<<(2*mb);
   else if(tsr&(8<<s))code|=E.HAL_CAN_ERROR_TX_TERR0<<(2*mb);
   else yield* this.callback(r,d,`HAL_CAN_TxMailbox${mb}AbortCallback`);
  }
  for(let n=0;n<2;n++){
   const reg=RF0R+4*n,shift=n?3:0;
   if(ier&(E.CAN_IT_RX_FIFO0_OVERRUN<<shift)&&rf[n]&0x10){code|=n?E.HAL_CAN_ERROR_RX_FOV1:E.HAL_CAN_ERROR_RX_FOV0;W(reg,0x10);}
   if(ier&(E.CAN_IT_RX_FIFO0_FULL<<shift)&&rf[n]&0x8){W(reg,0x8);yield* this.callback(r,d,`HAL_CAN_RxFifo${n}FullCallback`);}
   if(ier&(E.CAN_IT_RX_FIFO0_MSG_PENDING<<shift)&&R(reg)&3)yield* this.callback(r,d,`HAL_CAN_RxFifo${n}MsgPendingCallback`);
  }
  if(ier&E.CAN_IT_SLEEP_ACK&&msr&0x10){W(MSR,0x10);yield* this.callback(r,d,'HAL_CAN_SleepCallback');}
  if(ier&E.CAN_IT_WAKEUP&&msr&0x8){W(MSR,0x8);yield* this.callback(r,d,'HAL_CAN_WakeUpFromRxMsgCallback');}
  if(ier&E.CAN_IT_ERROR&&msr&0x4){
   if(ier&E.CAN_IT_ERROR_WARNING&&esr&1)code|=E.HAL_CAN_ERROR_EWG;
   if(ier&E.CAN_IT_ERROR_PASSIVE&&esr&2)code|=E.HAL_CAN_ERROR_EPV;
   if(ier&E.CAN_IT_BUSOFF&&esr&4)code|=E.HAL_CAN_ERROR_BOF;
   if(ier&E.CAN_IT_LAST_ERROR_CODE&&esr&0x70){code|=LEC[(esr>>4)&7];W(ESR,R(ESR)&~0x70);}
   W(MSR,0x4);
  }
  if(code){const h=r.get(r.pointerCell(d.handle));h.fields.ErrorCode.value=(Number(h.fields.ErrorCode.value)|code)>>>0;yield* this.callback(r,d,'HAL_CAN_ErrorCallback');}
  return 0;
 }
 // The model follows a mode request a little later: the driver's wait (FSP-like, 10 µs steps; it cannot run out here).
 *wait(test){for(let i=0;i<2000&&!test();i++)yield .01;return test();}
 *init(ptr,r){
  const {h,id,d,set,get}=this.handle(ptr,r),can=d.can,init=this.hal.field(h,'Init'),f=key=>this.hal.field(init,key),R=off=>can.read(off,4)>>>0,W=(off,v)=>can.write(off,v>>>0,4);
  const prescaler=f('Prescaler');if(!Number.isInteger(prescaler)||prescaler<1||prescaler>1024)throw new Error(`${id}: Init.Prescaler는 1~1024입니다.`);
  for(const [key,mask]of [['Mode',0xC0000000],['SyncJumpWidth',0x03000000],['TimeSeg1',0x000F0000],['TimeSeg2',0x00700000]])if(!Number.isInteger(f(key))||(f(key)&~mask)>>>0)throw new Error(`${id}: Init.${key} 값을 확인하세요.`);
  d.handle=ptr;
  if(get('State')===E.HAL_CAN_STATE_RESET)yield* this.hal.userCall(r,'HAL_CAN_MspInit',[ptr]);
  W(MCR,R(MCR)|1);if(!(yield* this.wait(()=>R(MSR)&1))){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_TIMEOUT);set('State',E.HAL_CAN_STATE_ERROR);return ERROR;}
  W(MCR,R(MCR)&~2);if(!(yield* this.wait(()=>!(R(MSR)&2)))){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_TIMEOUT);set('State',E.HAL_CAN_STATE_ERROR);return ERROR;}
  let mcr=R(MCR)&~0xfc;
  if(f('TimeTriggeredMode'))mcr|=0x80;if(f('AutoBusOff'))mcr|=0x40;if(f('AutoWakeUp'))mcr|=0x20;if(!f('AutoRetransmission'))mcr|=0x10;if(f('ReceiveFifoLocked'))mcr|=0x08;if(f('TransmitFifoPriority'))mcr|=0x04;
  W(MCR,mcr);W(BTR,(f('Mode')|f('SyncJumpWidth')|f('TimeSeg1')|f('TimeSeg2')|(prescaler-1))>>>0);
  set('ErrorCode',0);set('State',E.HAL_CAN_STATE_READY);return OK;
 }
 *start(ptr,r){
  const {d,set,get}=this.handle(ptr,r),can=d.can,R=off=>can.read(off,4)>>>0;
  if(get('State')!==E.HAL_CAN_STATE_READY){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_NOT_READY);return ERROR;}
  set('State',E.HAL_CAN_STATE_LISTENING);can.write(MCR,R(MCR)&~1,4);
  if(!(yield* this.wait(()=>!(R(MSR)&1)))){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_TIMEOUT);set('State',E.HAL_CAN_STATE_ERROR);return ERROR;}
  set('ErrorCode',0);return OK;
 }
 *stop(ptr,r){
  const {d,set,get}=this.handle(ptr,r),can=d.can,R=off=>can.read(off,4)>>>0;
  if(get('State')!==E.HAL_CAN_STATE_LISTENING){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_NOT_STARTED);return ERROR;}
  can.write(MCR,R(MCR)|1,4);
  if(!(yield* this.wait(()=>R(MSR)&1))){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_TIMEOUT);set('State',E.HAL_CAN_STATE_ERROR);return ERROR;}
  can.write(MCR,R(MCR)&~2,4);set('State',E.HAL_CAN_STATE_READY);return OK;
 }
 *deinit(ptr,r){
  const {d,set,get}=this.handle(ptr,r);
  if(get('State')===E.HAL_CAN_STATE_LISTENING)yield* this.stop(ptr,r);
  yield* this.hal.userCall(r,'HAL_CAN_MspDeInit',[ptr]);
  d.can.reset();for(let a=0;a<4;a++)this.lines.delete(`${d.can.name}:${a}`);d.handle=null;
  set('ErrorCode',0);set('State',E.HAL_CAN_STATE_RESET);return OK;
 }
 *wake(ptr,r){
  const {d,set,get}=this.handle(ptr,r),can=d.can,R=off=>can.read(off,4)>>>0;
  if(![E.HAL_CAN_STATE_READY,E.HAL_CAN_STATE_LISTENING].includes(get('State'))){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_NOT_INITIALIZED);return ERROR;}
  can.write(MCR,R(MCR)&~2,4);if(!(yield* this.wait(()=>!(R(MSR)&2)))){set('ErrorCode',get('ErrorCode')|E.HAL_CAN_ERROR_TIMEOUT);return ERROR;}
  return OK;
 }
 /** The functions that wait or call back: a generator, or null for another name. */
 invoke(name,args,r){
  if(!name.startsWith('HAL_CAN_')||!this.enabled())return null;
  if(name==='HAL_CAN_Init')return this.init(args[0],r);
  if(name==='HAL_CAN_Start')return this.start(args[0],r);
  if(name==='HAL_CAN_Stop')return this.stop(args[0],r);
  if(name==='HAL_CAN_DeInit')return this.deinit(args[0],r);
  if(name==='HAL_CAN_WakeUp')return this.wake(args[0],r);
  if(name==='HAL_CAN_IRQHandler')return this.serve(r,this.handle(args[0],r).id);
  return null;
 }
 call(name,args,r){
  if(!name.startsWith('HAL_CAN_')||!this.enabled())return undefined;
  if(name==='HAL_CAN_MspInit'||name==='HAL_CAN_MspDeInit')return 0;
  const hal=this.hal,[ptr,a,b,c]=args,{id,d,set,get}=this.handle(ptr,r),can=d.can,R=off=>can.read(off,4)>>>0,W=(off,v)=>can.write(off,v>>>0,4);
  const state=get('State'),ready=state===E.HAL_CAN_STATE_READY||state===E.HAL_CAN_STATE_LISTENING,fail=code=>{set('ErrorCode',get('ErrorCode')|code);return ERROR;};
  const out=(target,key,v)=>{r.get(r.pointerCell(target)).fields[key].value=v;};
  if(name==='HAL_CAN_GetState')return state;
  if(name==='HAL_CAN_GetError')return get('ErrorCode');
  if(name==='HAL_CAN_ResetError'){if(!ready)return fail(E.HAL_CAN_ERROR_NOT_INITIALIZED);set('ErrorCode',0);return OK;}
  if(name==='HAL_CAN_ConfigFilter'){
   if(!ready)return fail(E.HAL_CAN_ERROR_NOT_INITIALIZED);
   const cfg=r.get(r.pointerCell(a)),f=key=>Number(hal.field(cfg,key))>>>0,bank=f('FilterBank'),dual=!!hal.family.extra.CAN2;
   if(bank>(dual?27:13))throw new Error(`${id}: FilterBank는 0~${dual?27:13}입니다.`);
   // The filter banks are CAN1's registers (CAN2 has none of its own).
   const ip=this.dev('CAN1',r).can,FR=off=>ip.read(off,4)>>>0,FW=(off,v)=>ip.write(off,v>>>0,4),bit=(1<<bank)>>>0;
   FW(FMR,FR(FMR)|1);
   if(dual){const start=f('SlaveStartFilterBank');if(start>28)throw new Error(`${id}: SlaveStartFilterBank는 0~28입니다.`);FW(FMR,(FR(FMR)&~0x3f00)|(start<<8));}
   FW(FA1R,FR(FA1R)&~bit);
   if(f('FilterScale')===E.CAN_FILTERSCALE_16BIT){
    FW(FS1R,FR(FS1R)&~bit);
    FW(F0R1+8*bank,(((f('FilterMaskIdLow')&0xffff)<<16)|(f('FilterIdLow')&0xffff))>>>0);
    FW(F0R1+8*bank+4,(((f('FilterMaskIdHigh')&0xffff)<<16)|(f('FilterIdHigh')&0xffff))>>>0);
   }else{
    FW(FS1R,FR(FS1R)|bit);
    FW(F0R1+8*bank,(((f('FilterIdHigh')&0xffff)<<16)|(f('FilterIdLow')&0xffff))>>>0);
    FW(F0R1+8*bank+4,(((f('FilterMaskIdHigh')&0xffff)<<16)|(f('FilterMaskIdLow')&0xffff))>>>0);
   }
   FW(FM1R,f('FilterMode')===E.CAN_FILTERMODE_IDMASK?FR(FM1R)&~bit:FR(FM1R)|bit);
   FW(FFA1R,f('FilterFIFOAssignment')===E.CAN_FILTER_FIFO0?FR(FFA1R)&~bit:FR(FFA1R)|bit);
   if(f('FilterActivation')===E.CAN_FILTER_ENABLE)FW(FA1R,FR(FA1R)|bit);
   FW(FMR,FR(FMR)&~1);return OK;
  }
  if(name==='HAL_CAN_AddTxMessage'){
   if(!ready)return fail(E.HAL_CAN_ERROR_NOT_INITIALIZED);
   const header=r.get(r.pointerCell(a)),f=key=>Number(hal.field(header,key))>>>0,ide=f('IDE'),rtr=f('RTR'),dlc=f('DLC');
   if(ide!==E.CAN_ID_STD&&ide!==E.CAN_ID_EXT||rtr!==E.CAN_RTR_DATA&&rtr!==E.CAN_RTR_REMOTE||dlc>8||(ide?f('ExtId')>0x1fffffff:f('StdId')>0x7ff))throw new Error(`${id}: CAN_TxHeaderTypeDef의 IDE / RTR / DLC(0~8) / ID(표준 11비트, 확장 29비트)를 확인하세요.`);
   const tsr=R(TSR);if(!(tsr&0x1c000000))return fail(E.HAL_CAN_ERROR_PARAM);
   const mb=(tsr>>>24)&3;if(mb>2)return fail(E.HAL_CAN_ERROR_INTERNAL);
   if(c)r.set(r.pointerCell(c),1<<mb);
   const base=TI0R+0x10*mb,data=i=>Number(r.get(r.pointerCell(b,i)))&0xff;
   W(base,ide===E.CAN_ID_STD?((f('StdId')<<21)|rtr)>>>0:((f('ExtId')<<3)|ide|rtr)>>>0);
   W(base+4,dlc|(f('TransmitGlobalTime')?0x100:0));
   const n=rtr?0:dlc,byte=i=>i<n?data(i):0;
   W(base+12,(byte(4)|(byte(5)<<8)|(byte(6)<<16)|(byte(7)<<24))>>>0);W(base+8,(byte(0)|(byte(1)<<8)|(byte(2)<<16)|(byte(3)<<24))>>>0);
   W(base,R(base)|1);return OK;
  }
  if(name==='HAL_CAN_AbortTxRequest'){if(!ready)return fail(E.HAL_CAN_ERROR_NOT_INITIALIZED);for(let mb=0;mb<3;mb++)if(a&(1<<mb))W(TSR,0x80<<(8*mb));return OK;}
  if(name==='HAL_CAN_GetTxMailboxesFreeLevel'){if(!ready)return 0;const tsr=R(TSR);return ((tsr>>>26)&1)+((tsr>>>27)&1)+((tsr>>>28)&1);}
  if(name==='HAL_CAN_IsTxMessagePending'){if(!ready)return 0;const mask=((a&7)<<26)>>>0;return (R(TSR)&mask)>>>0!==mask?1:0;}
  if(name==='HAL_CAN_GetRxFifoFillLevel'){if(a!==0&&a!==1)throw new Error(`${id}: CAN_RX_FIFO0 또는 CAN_RX_FIFO1입니다.`);return ready?R(RF0R+4*a)&3:0;}
  if(name==='HAL_CAN_GetRxMessage'){
   if(a!==0&&a!==1)throw new Error(`${id}: CAN_RX_FIFO0 또는 CAN_RX_FIFO1입니다.`);
   if(!ready)return fail(E.HAL_CAN_ERROR_NOT_INITIALIZED);
   if(!(R(RF0R+4*a)&3))return fail(E.HAL_CAN_ERROR_PARAM);
   const base=RI0R+0x10*a,rir=R(base),rdtr=R(base+4),low=R(base+8),high=R(base+12),ext=rir&4,dlc=Math.min(8,rdtr&0xf);
   for(const [key,v]of Object.entries({IDE:ext,StdId:ext?0:rir>>>21,ExtId:ext?rir>>>3:0,RTR:rir&2,DLC:dlc,FilterMatchIndex:(rdtr>>>8)&0xff,Timestamp:rdtr>>>16}))out(b,key,v);
   for(let i=0;i<8;i++)r.set(r.pointerCell(c,i),((i<4?low:high)>>>(8*(i&3)))&0xff);
   W(RF0R+4*a,0x20);return OK;
  }
  if(name==='HAL_CAN_ActivateNotification'||name==='HAL_CAN_DeactivateNotification'){
   if(!ready)return fail(E.HAL_CAN_ERROR_NOT_INITIALIZED);
   const irqs=canIrqs(hal.config.family,id);
   if(name==='HAL_CAN_ActivateNotification'){W(IER,R(IER)|a);for(const [mask,line]of [[0x1,0],[0xe,1],[0x70,2],[0x38f00,3]])if(a&mask)hal.noticeIrq.add(irqs[line]);}
   else W(IER,R(IER)&~a);
   can.update();return OK;
  }
  if(name==='HAL_CAN_RequestSleep'){if(!ready)return fail(E.HAL_CAN_ERROR_NOT_INITIALIZED);W(MCR,R(MCR)|2);return OK;}
  if(name==='HAL_CAN_IsSleepActive')return ready&&R(MSR)&2?1:0;
  throw new Error(`${name}: 내장 해석기에서 지원하지 않는 CAN 함수입니다. ARM GCC 시뮬레이터로 실행하세요.`);
 }
}
