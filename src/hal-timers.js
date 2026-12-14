import {TIM_TRGO} from './timer-config.js';
// Timers on the built-in interpreter (HAL level): one counter per peripheral; capture / PWM / output compare channels
// share that counter. The code is in Rust (rust/stm-core/src/interp/haltim.rs; feature 62): it runs beside the program
// there, drives the pins through the runtime's pin functions and sets its timed events and interrupt jobs itself.
// This side gives it what hal.js keeps (handles, the Pinout, the clocks, the interrupt queue) and gives the adapters that
// work with a timer (the ADC trigger in hal.js, hal-dac.js, hal-dma.js) its state and its channels as objects.
const STATE={active:1,trgo:2,repetition:3},CHANNEL={kind:0,active:1,it:2,pulse:3,pin:4};
export class HalTimers {
  constructor(hal){
    this.hal=hal;this.bound=null;
    // The state of a timer by its name, as the Map it was: `get` answers undefined before the timer is initialized.
    const timers=this;
    this.states={get(id){const r=timers.bound;return r&&r._one(94,0,0,String(id))?timers.stateFace(id):undefined;}};
  }
  // The timers of this adapter on the Rust side of the runtime, made when a program first asks.
  bind(r){
    if(this.bound===r)return;this.bound=r;const hal=this.hal;
    Object.assign(r._hostFns,{'tim.handle':ptr=>hal.handle(ptr,r,'TIM').id,'tim.require':ptr=>hal.requireHandle(ptr,r,'TIM').id,
      'tim.config':id=>{const p=hal.config.peripherals[id];return {kind:'initializer',values:[p?.prescaler,p?.period]};},
      'tim.pinFor':fn=>hal.pinFor(fn),'tim.hasPin':fn=>Number(Object.values(hal.config.pins).some(p=>p.function===fn)),
      // With a Clock Configuration, TIM1/8/9/10/11 count on the APB2 timer clock and the others on APB1's.
      'tim.clock':id=>{const c=hal.clocks;return c?(/^TIM(1|8|9|10|11)$/.test(id)?c.tim2:c.tim1):hal.config.timerClockHz;},
      'tim.trgoNames':()=>Object.keys(TIM_TRGO).map(k=>'TIM_TRGO_'+k).join('·'),'tim.queue':(irq,key,token)=>{hal.queue(irq,()=>r._job(token),key);}});
    r._list(90,0,0,String(hal.config.family??''),!!hal.f1);
  }
  stateFace(id){
    const timers=this,face={id};
    for(const [name,which]of Object.entries(STATE))Object.defineProperty(face,name,{enumerable:true,get(){return timers.bound._one(94,which,0,id);}});
    return face;
  }
  channelFace(id,key){
    const timers=this,face={};Object.defineProperty(face,'_key',{value:key});
    for(const [name,which]of Object.entries(CHANNEL))Object.defineProperty(face,name,{enumerable:true,get(){return timers.bound._one(96,key,which,id);},set(value){timers.bound._list(97,key,which,id,value);}});
    return face;
  }
  init(ptr,r,kind,encoder){this.bind(r);r._list(91,0,0,ptr,String(kind),encoder);}
  get(ptr,r){this.bind(r);return this.stateFace(r._one(95,0,0,ptr));}
  channel(s,key){this.bound._one(96,key,0,s.id);return this.channelFace(s.id,key);}
  period(s){return this.bound._one(94,4,0,s.id);}
  hz(s){return this.bound._one(94,5,0,s.id);}
  freeze(s){this.bound._list(98,0,0,s.id);}
  syncActive(s){this.bound._list(98,1,0,s.id);}
  pwm(s,ch,r){r._list(98,2,this.keyOf(ch),s.id);}
  keyOf(ch){return ch._key;}
  observe(r,us=r.microTime){if(this.bound===r)r._list(93,us,0);}
  call(name,args,r){
    if(!name.startsWith('HAL_TIM')&&!name.startsWith('__HAL_TIM'))return undefined;
    this.bind(r);const answer=r._list(92,0,0,name,...args);return answer.length?answer[0]:undefined;
  }
}
