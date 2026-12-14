// Cortex-M4 NVIC model for the HAL interpreter: 4 priority bits (STM32F4), PRIGROUP split into
// preemption (group) and sub priority, PRIMASK/BASEPRI masking, pending/active state and SysTick.
// The code is in Rust (rust/stm-core/src/halnvic.rs; feature 62): this file is what the JavaScript callers import.
// The model is asked at every statement of a running program, so its questions go to the module's numeric exports;
// an interrupt line is its place in the list of names the model was made with.
import {rustFn,rustTable,rustExports as W} from './rust-core.js';

const TABLES=rustTable('hal_nvic_tables');
export const IRQ_NUMBERS=TABLES.numbers;
export const SYSTICK=TABLES.systick;
// HAL NVIC_PRIORITYGROUP_x register values -> number of preemption bits.
export const PRIORITY_GROUPS=TABLES.groups;
export const NVIC_CONSTANTS=TABLES.constants;
const freed=new FinalizationRegistry(handle=>rustFn('hal_nvic_free',handle));
// The priorities a program has set, by line name: a Map whose changes go to the Rust side.
class Encoded extends Map{
 constructor(nvic){super();this.nvic=nvic;}
 set(irq,value){super.set(irq,value);W.stm_nvic_encoded(this.nvic._h,2,this.nvic._id(irq),Number(value));return this;}
 delete(irq){W.stm_nvic_encoded(this.nvic._h,3,this.nvic._id(irq),0);return super.delete(irq);}
 clear(){for(const irq of this.keys())W.stm_nvic_encoded(this.nvic._h,3,this.nvic._id(irq),0);super.clear();}
}
export class Nvic{
 constructor(hal){
  this.hal=hal;this.numbers=hal.family?.irqNumbers??IRQ_NUMBERS;
  const configured=hal.config?.nvic??{},names=[...new Set([SYSTICK,...Object.keys(this.numbers),...Object.keys(configured)])];
  this._ids=new Map(names.map((name,i)=>[name,i]));this._names=names;
  this._h=rustFn('hal_nvic_new',names,this.numbers,Object.fromEntries(Object.entries(configured).map(([irq,line])=>[irq,Number(line?.priority??0)||0])));
  freed.register(this,this._h);
  this.encoded=new Encoded(this);
  // The handlers that are active, innermost last: an array here, brought to the Rust side when the model is asked.
  this.active=[];this._sent=[];
  const handle=this._h;
  this.tick={get lost(){return W.stm_nvic_get(handle,3);},set lost(v){W.stm_nvic_set(handle,3,Number(v));},
   get blockedAt(){const v=W.stm_nvic_get(handle,4);return Number.isNaN(v)?null:v;},set blockedAt(v){W.stm_nvic_set(handle,4,v==null?NaN:Number(v));},
   get frozen(){return W.stm_nvic_get(handle,5);},set frozen(v){W.stm_nvic_set(handle,5,Number(v));}};
 }
 get preemptBits(){return W.stm_nvic_get(this._h,0);}
 set preemptBits(v){W.stm_nvic_set(this._h,0,Number(v));}
 get basepri(){return W.stm_nvic_get(this._h,1);}
 set basepri(v){W.stm_nvic_set(this._h,1,Number(v));}
 get tickEncoded(){return W.stm_nvic_get(this._h,2);}
 set tickEncoded(v){W.stm_nvic_set(this._h,2,Number(v));}
 // The number of a line: a name that was not in the lists gets one when it is first used.
 _id(irq){
  let id=this._ids.get(irq);
  if(id===undefined){if(typeof irq!=='string')return -1;id=rustFn('hal_nvic_name',this._h,irq);this._ids.set(irq,id);this._names[id]=irq;}
  return id;
 }
 _sync(){
  const now=this.active,sent=this._sent;
  if(now.length===sent.length&&now.every((irq,i)=>irq===sent[i]))return;
  W.stm_nvic_active(this._h,2,0,sent.length);for(const irq of now)W.stm_nvic_active(this._h,1,this._id(irq),0);
  this._sent=[...now];
 }
 _calc(op,a=0,b=0,r=null){this._sync();return W.stm_nvic_calc(this._h,op,a,b,r&&!r.interruptsEnabled?0:1,r?r.microTime:0);}
 isIrq(irq){return Object.hasOwn(this.numbers,irq);}
 encode(pre,sub){return this._calc(0,pre,sub);}
 groupOfValue(p){return this._calc(1,p);}
 encodedOf(irq){return this._calc(2,this._id(irq));}
 group(irq){return this._calc(3,this._id(irq));}
 setGrouping(value){rustFn('hal_nvic_set_grouping',this._h,value);}
 setPriority(irq,pre,sub){
  rustFn('hal_nvic_set_priority',this._h,this._ids.get(irq)??-1,irq,pre,sub);
  // The Map shows what the model holds.
  if(irq!==SYSTICK)Map.prototype.set.call(this.encoded,irq,W.stm_nvic_encoded(this._h,1,this._id(irq),0));
 }
 // Current execution priority as a group value; Infinity = thread mode without masking.
 exec(r){return this._calc(4,0,0,r);}
 canPreempt(irq,r){return !!this._calc(5,this._id(irq),0,r);}
 order(a,b){return this._calc(6,this._id(a),this._id(b));}
 tickBlocked(r){return !!this._calc(7,0,0,r);}
 // SysTick cannot run while masked: HAL_GetTick() freezes and only one pending tick survives.
 updateTick(r){this._calc(8,0,0,r);}
 now(r){return this._calc(9,0,0,r);}
 activeName(){return this.active.at(-1);}
 ipsr(){return this._calc(10);}
}
