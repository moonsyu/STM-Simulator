// R_CAN_* (r_can, normal mailbox mode, no FIFO) for the built-in interpreter (feature 40): FSP 6.6 r_can.c function by
// function, in the configuration the app generates (r_can_cfg.h: CAN_CFG_PARAM_CHECKING_ENABLE 1, CAN_CFG_FIFO_SUPPORT 0),
// on the emulator's CAN0 model with its virtual node (src/emu/ra6e1/can.js) — so the checks and their return codes, the
// register sequences, the interrupts (can_error_isr, can_rx_isr, can_tx_isr at the configuration's ipl, raised again
// while a cause remains) and the callback's events and frames are the driver's, and both engines share one model of the
// hardware and of the bus.
// Differences from the driver: the members of the callback's argument the driver leaves unset (an uninitialised local in
// the receive and transmit ISRs: `error`, and the frame of a transmit event) are 0 here, and so are the bytes of
// frame.data past the DLC; can_instance_ctrl_t.p_reg is a void * (no register block in the interpreter) and is not set;
// g_can0.p_api is NULL.
import {Can,CAN_EVENT} from './emu/ra6e1/can.js';

const E={SUCCESS:0,ASSERTION:1,INVALID_ARGUMENT:3,UNSUPPORTED:6,NOT_OPEN:7,ALREADY_OPEN:14,INIT_FAILED:60002,TRANSMIT_NOT_READY:60003,RECEIVE_MAILBOX:60004};
const CAN_OPEN=0x5243414e,XTAL_HZ=24000000;
// R_CAN0 register offsets (R7FA6E10F.h).
const MB=0x200,MKR=0x400,MKIVLR=0x428,MIER=0x42c,MCTL=0x820,CTLR=0x840,STR=0x842,BCR=0x844,EIER=0x84c,EIFR=0x84d,RECR=0x84e,TECR=0x84f,ECSR=0x850,MSSR=0x852,MSMR=0x853,TCR=0x858;
const isNull=p=>p===0||p===null||p===undefined;
// The three interrupts: vector (raVectors), ISR.
const IRQS={error:['CAN0_ERROR','can_error_isr',CAN_EVENT.ERROR],rx:['CAN0_MAILBOX_RX','can_rx_isr',CAN_EVENT.MAILBOX_RX],tx:['CAN0_MAILBOX_TX','can_tx_isr',CAN_EVENT.MAILBOX_TX]};

/** Methods of FspAdapter (fsp-interp.js) for R_CAN_*. */
export const CAN_METHODS={
 // The CAN0 model and its node, with the interpreter's clock and interrupt queue behind them; module stop (MSTPCRB b2) is
 // the adapter's `canStopped`.
 canDev(r){
  if(!this.canHw){
   const self=this,soc={r,mstp:{peek:()=>self.canStopped===false?0:1<<2},clock:{pclkb:this.pclkb},nowUs:()=>soc.r?.microTime??0,
    after:(us,fn)=>{soc.r.event((soc.r.microTime+us)/1000,fn);return null;},raiseEvent:ev=>self.canRaise(soc.r,ev)};
   this.canHw=new Can(soc);if(this.canKeep)this.canHw.node.output=this.canKeep;
  }
  if(r)this.canHw.soc.r=r;return this.canHw;
 },
 canR(r,off,size){return this.canDev(r).read(off,size);},
 canW(r,off,v,size){this.canDev(r).write(off,v,size);},
 // R_BSP_IrqCfgEnable / R_BSP_IrqDisable: the interrupts Open enabled, with their priority and control block.
 canIrqs(){if(!this.canIrq)this.canIrq={};return this.canIrq;},
 canRaise(r,ev){
  const [kind]=Object.entries(IRQS).find(([,i])=>i[2]===ev)??[];if(!kind)return;
  const on=this.canIrqs()[kind],v=this.vectors.find(x=>x.event===IRQS[kind][0]);if(!on||!v||on.irq!==v.index)return;
  this.canPend(r,kind);
 },
 // NVIC_SetPendingIRQ (and an event the ICU passes on): the ISR as an interrupt job at the configuration's ipl.
 // The three share the ipl: pending together, the NVIC takes the lowest IRQ number first (error, receive, transmit), so
 // the CAN jobs waiting are taken in that order.
 canPend(r,kind){
  const on=this.canIrqs()[kind];if(!on)return;const [irq,isr]=IRQS[kind];this.queue(r,irq,on.ipl,()=>this.canIsr(r,kind,on.ctrl),isr,'CAN0:'+kind);
  const mine=this.pending.filter(j=>/^CAN0:/.test(j.key));if(mine.length<2)return;
  const orders=mine.map(j=>j.order).sort((a,b)=>a-b),rank=j=>this.canIrqs()[j.key.slice(5)]?.irq??0;
  mine.sort((a,b)=>rank(a)-rank(b)).forEach((j,i)=>{j.order=orders[i];});
 },
 canGet(v,k){const x=v.fields[k].value;return typeof x==='number'?x>>>0:Number(x)>>>0;},
 canAt(r,ptr,i=0){return r.get(r.pointerCell(ptr,i));},
 // ---- r_can_mode_transition / r_can_switch_to_operation_mode (FSP_HARDWARE_REGISTER_WAIT waits as long as it takes)
 *canSwitch(r,mode){
  this.canW(r,CTLR,this.canR(r,CTLR,2)&~0x400,2);
  this.canW(r,CTLR,(this.canR(r,CTLR,2)&~0x300)|((mode&3)<<8),2);
  while((this.canR(r,STR,2)&0x700)!==(((mode&0xff)<<8)>>>0))yield .01;
 },
 *canTransition(r,ctrl,mode,test){
  if(this.canGet(ctrl,'test_mode')!==(test>>>0)){
   yield* this.canSwitch(r,2);this.canW(r,TCR,test&0xff,1);this.setField(ctrl,'test_mode',test,r);this.setField(ctrl,'operation_mode',2,r);
  }
  if(this.canGet(ctrl,'operation_mode')!==(mode>>>0)){
   if(mode===5){yield* this.canSwitch(r,2);this.canW(r,CTLR,this.canR(r,CTLR,2)|0x400,2);while(!(this.canR(r,STR,2)&0x400))yield .01;}
   else yield* this.canSwitch(r,mode);
   this.setField(ctrl,'operation_mode',mode,r);
  }
 },
 // r_can_mailbox_id_set
 canIdSet(r,ext,off,m){
  const g=this.canGet(ext,'global_id_mode'),idm=this.canGet(m,'id_mode'),id=this.canGet(m,'mailbox_id'),type=this.canGet(m,'frame_type');
  let ide=0,v;
  if(g===0||g===2&&idm===0)v=((id&0x7ff)<<18)>>>0;else{if(g===2&&idm===1)ide=0x80000000;v=id&0x1fffffff;}
  this.canW(r,off,(ide|((type<<30)>>>0)|v)>>>0,4);
 },
 // r_can_call_callback: the callback memory (R_CAN_CallbackSet) takes the arguments when given, as the driver copies them.
 *canCallback(r,ctrl,fields){
  const cb=ctrl.fields.p_callback.value,name=cb?.kind==='function'?cb.name:'';if(!name)return;
  const memPtr=ctrl.fields.p_callback_memory.value;
  if(isNull(memPtr)){yield* this.callback(r,name,'can_callback_args_t',fields);return;}
  const mem=this.canAt(r,memPtr),saved=r.clone?r.clone(mem,mem.fields.channel.owner):null,fresh=r.defaultValue('can_callback_args_t',r.globals);
  for(const [k,v]of Object.entries(fields))if(Object.hasOwn(fresh.fields,k))fresh.fields[k].value=v;
  for(const k of Object.keys(mem.fields))mem.fields[k].value=fresh.fields[k].value;if(fresh.last!==undefined)mem.last=fresh.last;
  if(!r.program.functions[name]){this.warnOnce(r,'cb:'+name,`[FSP] 콜백 ${name}()이 hal_entry.c에 없어 인터럽트에서 부르지 않습니다. ARM GCC 빌드에서는 링크 오류(undefined reference)가 납니다.`);}
  else yield* r.invoke(name,[memPtr]);
  if(saved)for(const k of Object.keys(mem.fields))mem.fields[k].value=saved.fields[k].value;
 },
 // A can_frame_t value with the frame the driver reads from a mailbox (r_can_mailbox_read).
 canFrame(r,ctrl,ext,mb){
  const id=this.canR(r,MB+16*mb,4),f=r.defaultValue('can_frame_t',r.globals),set=(k,v)=>{f.fields[k].value=v;};
  set('type',(id>>>30)&1);const idMode=(this.canGet(ext,'global_id_mode')|(id>>>31))&1;set('id_mode',idMode);
  set('id',idMode===0?(id>>>18)&0x7ff:id&0x1fffffff);
  const dlc=Math.min(8,this.canR(r,MB+16*mb+4,2)&0xf);set('data_length_code',dlc);
  for(let i=0;i<dlc;i++)f.fields.data.value.cells[i].value=this.canR(r,MB+16*mb+6+i,1);
  this.canW(r,MCTL+mb,0x44,1);set('options',0);
  return f;
 },
 // The ISR, entered again while its interrupt is pending at its end (its own NVIC_SetPendingIRQ, or a new event during
 // it) — in the same job, as the NVIC takes the pending CAN interrupt with the lowest number next; when a lower-numbered CAN
 // interrupt waits, this one waits as a job behind it.
 *canIsr(r,kind,ctrlPtr){
  for(;;){
   const again=yield* this.canIsrOnce(r,kind,ctrlPtr),key='CAN0:'+kind,own=this.pending.find(j=>j.key===key);
   if(!again&&!own)return;
   const irq=this.canIrqs()[kind]?.irq;if(irq===undefined)return;
   if(this.pending.some(j=>/^CAN0:/.test(j.key)&&j.key!==key&&(this.canIrqs()[j.key.slice(5)]?.irq??Infinity)<irq)){if(!own)this.canPend(r,kind);return;}
   if(own)this.pending.splice(this.pending.indexOf(own),1);
  }
 },
 *canIsrOnce(r,kind,ctrlPtr){
  const ctrl=this.canAt(r,ctrlPtr),cfg=this.canAt(r,ctrl.fields.p_cfg.value),ext=this.canAt(r,cfg.fields.p_extend.value);
  const search=mode=>{const saved=this.canR(r,MSMR,1);this.canW(r,MSMR,mode,1);const mb=this.canR(r,MSSR,1)&0x1f;this.canW(r,MSMR,saved,1);return mb;};
  const base={channel:this.canGet(cfg,'channel'),p_context:ctrl.fields.p_context.value};
  if(kind==='error'){
   let event=this.canR(r,EIFR,1),mb=0;this.canW(r,EIFR,0,1);
   if(this.canR(r,STR,2)&0x10){event|=0x20;mb=search(2);this.canW(r,MCTL+mb,this.canR(r,MCTL+mb,1)&~4,1);}
   yield* this.canCallback(r,ctrl,{...base,event,error:0,mailbox:mb,buffer:mb});
   return !!(this.canR(r,STR,2)&0x10&&this.canGet(ext,'message_mode')!==0);
  }else if(kind==='rx'){
   const mb=search(0),frame=this.canFrame(r,ctrl,ext,mb);
   yield* this.canCallback(r,ctrl,{...base,event:0x400,mailbox:mb,buffer:mb,frame});
   return !!(this.canR(r,STR,2)&1);
  }else{
   const mb=search(1);this.canW(r,MCTL+mb,0,1);this.canW(r,MCTL+mb,0,1);
   yield* this.canCallback(r,ctrl,{...base,event:0x800,mailbox:mb,buffer:mb});
   return !!(this.canR(r,STR,2)&2);
  }
 },
 canCtrl(ptr,r,fn){return this.struct(ptr,r,'can_instance_ctrl_t',fn);},
 /** R_CAN_* by name: a generator, or null for another name (and without the CAN stack). */
 canCall(name,args,r){if(!this.config.peripherals?.CAN0?.enabled||!Object.hasOwn(CAN_API,name))return null;return CAN_API[name].call(this,args,r,name);},
 /** A line the serial monitor sends to the virtual CAN node (session.js inject). */
 canSend(text,r){return this.config.peripherals?.CAN0?.enabled?this.canDev(r).node.send(text):0;},
 canOutput(){return this.canHw?.node.output??this.canKeep??[];}
};

const CAN_API={
 *R_CAN_Open([ctrlPtr,cfgPtr],r,fn){
  if(isNull(ctrlPtr)||isNull(cfgPtr))return E.ASSERTION;
  const ctrl=this.canCtrl(ctrlPtr,r,fn),cfg=this.struct(cfgPtr,r,'can_cfg_t',fn),c=k=>this.canGet(cfg,k);
  if(isNull(cfg.fields.p_extend.value)||isNull(cfg.fields.p_callback.value)||isNull(cfg.fields.p_bit_timing.value))return E.ASSERTION;
  for(const k of ['error_irq','rx_irq','tx_irq'])if((Number(cfg.fields[k].value)|0)<0)return E.ASSERTION;
  const ext=this.canAt(r,cfg.fields.p_extend.value),x=k=>this.canGet(ext,k),count=x('mailbox_count');
  if(count>32||count%4)return E.INIT_FAILED;
  if(this.canGet(ctrl,'open')===CAN_OPEN)return E.ALREADY_OPEN;
  for(let i=0;i<count/4;i++)if((Number(r.get(r.pointerCell(ext.fields.p_mailbox_mask.value,i)))>>>0)>0x1fffffff)return E.INIT_FAILED;
  const bt=this.canAt(r,cfg.fields.p_bit_timing.value),b=k=>this.canGet(bt,k);
  if(b('baud_rate_prescaler')>1024||b('baud_rate_prescaler')<1)return E.INIT_FAILED;
  if(b('time_segment_1')<=b('time_segment_2'))return E.INIT_FAILED;
  if(b('time_segment_2')<b('synchronization_jump_width'))return E.INIT_FAILED;
  // CANMCLK: fPCLKB >= fCANMCLK (BSP_CFG_XTAL_HZ); PCLKB: the system clock is the PLL (always so in the generated BSP).
  if(x('clock_source')===1&&this.pclkb<XTAL_HZ)return E.INIT_FAILED;
  this.canStopped=false; // R_BSP_MODULE_START
  ctrl.fields.p_cfg.value=cfgPtr;ctrl.fields.p_callback.value=cfg.fields.p_callback.value;ctrl.fields.p_context.value=cfg.fields.p_context.value;ctrl.fields.p_callback_memory.value=0;
  this.setField(ctrl,'clock_source',x('clock_source'),r);
  yield* this.canTransition(r,ctrl,1,0);
  this.canW(r,CTLR,((x('global_id_mode')<<1)|(x('message_mode')<<3)|(3<<6)|(1<<8))&0xffff,2);
  this.canW(r,BCR,((((b('baud_rate_prescaler')-1)&0x3ff)<<16)|(((b('time_segment_1')-1)<<28)>>>0)|((b('time_segment_2')-1)<<8)|((b('synchronization_jump_width')-1)<<12)|x('clock_source'))>>>0,4);
  yield* this.canTransition(r,ctrl,2,0);
  this.canW(r,ECSR,0x80,1);
  for(let off=MB;off<MB+16*32;off+=4)this.canW(r,off,0,4);
  for(let i=0;i<32;i++){
   // (an entry past mailbox_count is never a receive mailbox: not read, as an array of mailbox_count entries may end there)
   let mctl=0;
   if(i<count){const m=this.canAt(r,ext.fields.p_mailbox.value,i);if(this.canGet(m,'mailbox_type')===0){this.canIdSet(r,ext,MB+16*i,m);mctl=0x40;}}
   this.canW(r,MCTL+i,mctl,1);
  }
  let enabled=0;
  for(let i=0;i<count/4;i++){
   let mask=Number(r.get(r.pointerCell(ext.fields.p_mailbox_mask.value,i)))>>>0;
   if(mask<0x1fffffff){if(x('global_id_mode')===0)mask=((mask&0x7ff)<<18)>>>0;this.canW(r,MKR+4*i,mask,4);enabled|=0xf<<(i<<2);}
  }
  this.canW(r,MKIVLR,(~enabled)>>>0,4);
  yield* this.canTransition(r,ctrl,0,0);
  this.canW(r,CTLR,this.canR(r,CTLR,2)|0x20,2);while(this.canR(r,CTLR,2)&0x20)yield .01;
  const irqs=this.canIrqs();for(const [kind,k]of [['error','error_irq'],['rx','rx_irq'],['tx','tx_irq']])irqs[kind]={irq:Number(cfg.fields[k].value)|0,ipl:c('ipl')&0xff,ctrl:ctrlPtr};
  this.canW(r,EIER,0x3e,1);this.canW(r,MIER,0xffffffff,4);
  this.setField(ctrl,'open',CAN_OPEN,r);
  return E.SUCCESS;
 },
 *R_CAN_Close([ctrlPtr],r,fn){
  if(isNull(ctrlPtr))return E.ASSERTION;
  const ctrl=this.canCtrl(ctrlPtr,r,fn);if(this.canGet(ctrl,'open')!==CAN_OPEN)return E.NOT_OPEN;
  // R_BSP_IrqDisable: the CAN interrupts waiting are not taken any more (a later Open's R_BSP_IrqCfgEnable clears them).
  this.setField(ctrl,'open',0,r);this.canIrq={};this.pending=this.pending.filter(j=>!/^CAN0:/.test(j.key));
  this.canW(r,EIER,0,1);this.canW(r,MIER,0,4);
  this.canStopped=true; // R_BSP_MODULE_STOP
  return E.SUCCESS;
 },
 *R_CAN_Write([ctrlPtr,mailbox,framePtr],r,fn){
  if(isNull(ctrlPtr)||isNull(framePtr))return E.ASSERTION;
  const ctrl=this.canCtrl(ctrlPtr,r,fn);if(this.canGet(ctrl,'open')!==CAN_OPEN)return E.NOT_OPEN;
  const cfg=this.canAt(r,ctrl.fields.p_cfg.value),ext=this.canAt(r,cfg.fields.p_extend.value),mb=mailbox>>>0;
  if(mb>=this.canGet(ext,'mailbox_count'))return E.INVALID_ARGUMENT;
  if(this.canR(r,MCTL+mb,1)&0x40)return E.RECEIVE_MAILBOX;
  const f=this.struct(framePtr,r,'can_frame_t',fn),dlc=this.canGet(f,'data_length_code')&0xff;
  if(dlc>8)return E.INVALID_ARGUMENT;
  if(this.canR(r,MCTL+mb,1)&0x80)return E.TRANSMIT_NOT_READY;
  // (the frame as a can_mailbox_t: id, id_mode, type)
  const id={fields:{mailbox_id:f.fields.id,id_mode:f.fields.id_mode,frame_type:f.fields.type}};
  this.canIdSet(r,ext,MB+16*mb,id);
  this.canW(r,MB+16*mb+4,(this.canR(r,MB+16*mb+4,2)&~0xf)|(dlc&0xf),2);
  for(let i=0;i<dlc;i++)this.canW(r,MB+16*mb+6+i,Number(f.fields.data.value.cells[i].value)&0xff,1);
  this.canW(r,MCTL+mb,0x80,1);
  return E.SUCCESS;
 },
 *R_CAN_Read(){return E.UNSUPPORTED;},
 *R_CAN_ModeTransition([ctrlPtr,mode,test],r,fn){
  if(isNull(ctrlPtr))return E.ASSERTION;
  const ctrl=this.canCtrl(ctrlPtr,r,fn);if(this.canGet(ctrl,'open')!==CAN_OPEN)return E.NOT_OPEN;
  yield* this.canTransition(r,ctrl,mode>>>0,test>>>0);
  return E.SUCCESS;
 },
 *R_CAN_InfoGet([ctrlPtr,infoPtr],r,fn){
  if(isNull(ctrlPtr)||isNull(infoPtr))return E.ASSERTION;
  const ctrl=this.canCtrl(ctrlPtr,r,fn);if(this.canGet(ctrl,'open')!==CAN_OPEN)return E.NOT_OPEN;
  const info=this.struct(infoPtr,r,'can_info_t',fn),code=this.canR(r,ECSR,1)&0x7f;
  this.setField(info,'status',this.canR(r,STR,2),r);this.setField(info,'error_count_receive',this.canR(r,RECR,1),r);this.setField(info,'error_count_transmit',this.canR(r,TECR,1),r);this.setField(info,'error_code',code,r);
  this.canW(r,ECSR,(code^0x7f)&0xff,1);
  return E.SUCCESS;
 },
 *R_CAN_CallbackSet([ctrlPtr,callback,context,memory],r,fn){
  if(isNull(ctrlPtr)||isNull(callback))return E.ASSERTION;
  const ctrl=this.canCtrl(ctrlPtr,r,fn);if(this.canGet(ctrl,'open')!==CAN_OPEN)return E.NOT_OPEN;
  ctrl.fields.p_callback.value=r.callback(callback);ctrl.fields.p_context.value=context;ctrl.fields.p_callback_memory.value=memory;
  return E.SUCCESS;
 }
};
/** Every R_CAN_* name the interpreter answers. */
export const CAN_NAMES=Object.freeze(Object.keys(CAN_API));
