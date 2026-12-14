import {lsiHz,pclk1Hz} from './wdg-config.js';
import {rustTable} from './rust-core.js';
// Watchdogs on the built-in interpreter (both boards). HAL_IWDG_Init starts the independent watchdog: unless
// HAL_IWDG_Refresh comes within (Reload + 1) × Prescaler / LSI the program restarts from the top, as after a reset.
// HAL_WWDG_Init starts the window watchdog counting down from Counter at PCLK1 / 4096 / Prescaler: HAL_WWDG_Refresh while
// the counter is still above Window resets at once, the counter passing 0x40 → 0x3F resets, and with EWIMode the early
// wakeup interrupt (WWDG_IRQn → HAL_WWDG_EarlyWakeupCallback) comes at 0x40. RCC_CSR reset flags (__HAL_RCC_GET_FLAG) tell
// the restarted program why it restarted; the adapter keeps them across the restart (hal.js inheritReset).
// The code is in Rust (rust/stm-core/src/interp/halwdg.rs; feature 62): it runs beside the program there, sets its timed
// events and its interrupt job itself, and asks this side only for what hal.js keeps (below).
const TABLES=rustTable('hal_wdg_tables');
export const WDG_CONSTANTS=TABLES.constants;
export const WDG_F4_ONLY=/^RCC_FLAG_BORRST$/;
// RCC_CSR bits: 25 BOR (F4), 26 PIN, 27 POR, 28 SFT, 29 IWDG, 30 WWDG.
export const RESET_BITS=TABLES.resetBits;
export const powerOnFlags=f1=>new Set(f1?TABLES.powerOn.f1:TABLES.powerOn.f4);
const OTHER=new Set(['__HAL_RCC_GET_FLAG','__HAL_RCC_CLEAR_RESET_FLAGS','__HAL_RCC_WWDG_CLK_ENABLE','__HAL_RCC_IWDG_CLK_ENABLE']);
export class HalWdg{
 constructor(hal){this.hal=hal;this.bound=null;}
 // The watchdogs of this adapter on the Rust side of the runtime, made when a program first asks (a reset makes a new
 // adapter, and so new watchdogs).
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal,config=hal.config;
  Object.assign(r._hostFns,{'wdg.resetCause':bit=>{hal.resetCause=bit;},'wdg.notice':irq=>{hal.noticeIrq.add(irq);},'wdg.callback':(name,...args)=>{hal.callback(r,name,args);},
   'wdg.queue':(irq,key,token)=>{hal.queue(irq,()=>r._job(token),key);},'wdg.flag':bit=>Number(hal.resetFlags.has(bit)),'wdg.clearFlags':()=>{hal.resetFlags.clear();}});
  r._list(80,0,0,lsiHz(config.family),pclk1Hz(config),!!config.peripherals.IWDG?.enabled,!!config.peripherals.WWDG?.enabled);
 }
 invoke(name,args,r){
  if(name!=='HAL_WWDG_Refresh'&&name!=='HAL_WWDG_IRQHandler')return null;
  this.bind(r);const [what]=r._list(84,0,0,name,...args);
  // A refresh above the window resets right away: the program must not run past it.
  if(what==='reset')return (function*(){yield {kind:'reset'};})();
  if(what==='drain')return this.hal.drain(r,'WWDG_IRQn');
  return null;
 }
 call(name,args,r){
  if(!OTHER.has(name)&&!/^HAL_[IW]WDG_/.test(name))return undefined;
  this.bind(r);const answer=r._list(83,0,0,name,...args);return answer.length?answer[0]:undefined;
 }
}
