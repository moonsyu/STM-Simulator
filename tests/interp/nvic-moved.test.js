// Feature 62 stage 6 (1.63.66): the NVIC model of the HAL interpreter is on the Rust side
// (rust/stm-core/src/halnvic.rs; src/hal-nvic.js calls it). Compared here with the JavaScript it replaces
// (tests/unit/helpers/hal-nvic-before-move.js): the tables, and the same sequence of settings, handler entries and exits,
// and questions put to both models.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as now from '../../src/hal-nvic.js';
import * as before from '../unit/helpers/hal-nvic-before-move.js';
import {familyProfile} from '../../src/mcu-family.js';

test('the tables are the ones the JavaScript had',()=>{
 for(const name of ['IRQ_NUMBERS','PRIORITY_GROUPS','NVIC_CONSTANTS']){assert.deepEqual(now[name],before[name],name);assert.deepEqual(Object.keys(now[name]),Object.keys(before[name]),name+' order');}
 assert.equal(now.SYSTICK,before.SYSTICK);
});

function rng(seed){let s=seed>>>0;return ()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}
const LINES=['SysTick_IRQn','TIM2_IRQn','USART2_IRQn','EXTI15_10_IRQn','DMA1_Stream5_IRQn','ADC_IRQn','ADC1_2_IRQn','DMA1_Channel7_IRQn','MADE_UP_IRQn'];
const shot=n=>({preemptBits:n.preemptBits,basepri:n.basepri,tickEncoded:n.tickEncoded,tick:{lost:n.tick.lost,blockedAt:n.tick.blockedAt,frozen:n.tick.frozen},encoded:[...n.encoded].sort(),active:[...n.active],name:n.activeName()});
test('two models given the same settings and questions answer the same',()=>{
 const random=rng(1967),pick=list=>list[Math.floor(random()*list.length)],int=n=>Math.floor(random()*n);
 let answers=0,refused=0;
 for(let round=0;round<60;round++){
  const family=pick([undefined,'STM32F103RB']),profile=family?familyProfile(family):undefined;
  const config={nvic:Object.fromEntries(LINES.filter(()=>random()<0.5).map(irq=>[irq,pick([{priority:int(16)},{priority:int(16),enabled:true},{}])]))};
  const hal=()=>({family:profile,config});
  const a=new before.Nvic(hal()),b=new now.Nvic(hal()),r={interruptsEnabled:true,microTime:0};
  for(let step=0;step<120;step++){
   const irq=pick(LINES),x=pick([0,1,2,3,5,7,8,15,16,-1,1.5,NaN]),y=pick([0,1,3,15,16]),other=LINES[(LINES.indexOf(irq)+1+int(3))%LINES.length];
   const grouping=pick([7,6,5,4,3,2,8]),mask=pick([0,0x10,0x40,0x80,0xF0]),small=int(16),few=int(5);
   r.microTime+=pick([0,0,300,1000,2000,2500,40000]);if(random()<0.08)r.interruptsEnabled=!r.interruptsEnabled;
   const ops=[
    n=>n.isIrq(irq),n=>n.encode(x,y),n=>n.groupOfValue(x),n=>n.encodedOf(irq),n=>n.group(irq),n=>n.setGrouping(grouping),n=>n.setPriority(irq,x,y),
    n=>n.exec(r),n=>n.canPreempt(irq,r),n=>n.order(irq,other),n=>n.tickBlocked(r),n=>n.updateTick(r),n=>n.now(r),n=>n.ipsr(),
    n=>{n.active.push(irq);},n=>{const at=n.active.lastIndexOf(irq);if(at>=0)n.active.splice(at,1);return at;},n=>n.active.includes(irq),n=>n.active.at(-1),
    n=>{n.basepri=mask;},n=>{n.encoded.set(irq,small);},n=>n.encoded.has(irq),n=>{n.tick.lost=few;},n=>{n.tickEncoded=small;},n=>{n.preemptBits=few;}
   ];
   const which=int(ops.length);
   const run=n=>{try{return {value:ops[which](n)};}catch(error){return {error:error.message};}};
   const was=run(a),is=run(b);
   assert.deepEqual(is,was,`round ${round} step ${step} op ${which} ${irq} ${x} ${y}`);
   assert.deepEqual(shot(b),shot(a),`round ${round} step ${step} after op ${which}`);
   if('error' in was)refused++;else answers++;
  }
 }
 assert.ok(answers>6000&&refused>100,`${answers} answers, ${refused} refused`);
});
