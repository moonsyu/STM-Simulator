import {rtcClockHz} from './rtc-config.js';
import {rustTable} from './rust-core.js';
// RTC on the built-in interpreter (HAL level): the calendar as seconds since 2000-01-01 00:00:00 that advance with the
// simulated time, HAL_RTC_Set/GetTime and Set/GetDate in BIN or BCD, alarm A (and B on the F4) with the F4 masks,
// the F4 wakeup timer, the F1 second interrupt and the backup registers. Interrupts go through the NVIC lines the
// generated code uses: RTC_Alarm_IRQn (EXTI 17), RTC_WKUP_IRQn (F4, EXTI 22) and RTC_IRQn (F1 second / overflow).
// The code is in Rust (rust/stm-core/src/interp/halrtc.rs; feature 62): it runs beside the program there and sets its
// timed checks and interrupt jobs itself; this side gives it what hal.js keeps (the interrupt queue, the callbacks).
const TABLES=rustTable('hal_rtc_tables');
export const RTC_CONSTANTS=TABLES.constants;
// STM32F1 HAL values that differ (stm32f1xx_hal_rtc.h / _ex.h): no hour format, output select, one alarm, DR1-DR10.
// The F1 HAL numbers Sunday 0 (F4: 7) and works the weekday out from the date itself (RTC_WeekDayNum).
export const RTC_F1_CONSTANTS=TABLES.f1;
export const RTC_F4_ONLY=/^RTC_(HOURFORMAT|OUTPUT_|DAYLIGHT|STOREOP|ALARMMASK|ALARMSUBSECOND|ALARMDATEWEEKDAYSEL|WAKEUPCLOCK|ALARM_B$|BKP_DR(0|1[1-9])$)/;
const HANDLERS=new Set(['HAL_RTC_AlarmIRQHandler','HAL_RTCEx_WakeUpTimerIRQHandler','HAL_RTCEx_RTCIRQHandler']);
const OTHER=new Set(['__HAL_RCC_RTC_ENABLE','__HAL_RCC_RTC_DISABLE','__HAL_RCC_BKP_CLK_ENABLE','HAL_PWR_EnableBkUpAccess','HAL_PWR_DisableBkUpAccess']);
export class HalRtc{
 constructor(hal){this.hal=hal;this.bound=null;}
 get f1(){return this.hal.f1;}
 // The RTC of this adapter on the Rust side of the runtime, made when a program first asks.
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal,cfg=hal.config.peripherals.RTC;
  Object.assign(r._hostFns,{'rtc.notice':irq=>{hal.noticeIrq.add(irq);},'rtc.callback':(name,...args)=>{hal.callback(r,name,args);},'rtc.queue':(irq,key,token)=>{hal.queue(irq,()=>r._job(token),key);}});
  r._list(85,0,0,!!hal.f1,!!cfg?.enabled,cfg?rtcClockHz(hal.config.family,cfg.clockSource):NaN,String(cfg?.clockSource??''));
 }
 invoke(name,args,r){
  if(!HANDLERS.has(name))return null;
  this.bind(r);const [irq]=r._list(87,0,0,name,...args);return irq?this.hal.drain(r,irq):null;
 }
 call(name,args,r){
  if(!OTHER.has(name)&&!/^HAL_RTC(Ex)?_/.test(name))return undefined;
  this.bind(r);const answer=r._list(86,0,0,name,...args);return answer.length?answer[0]:undefined;
 }
}
