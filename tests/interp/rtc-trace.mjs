// RTC programs on the built-in interpreter and what a run of each looks like (what is printed and warned, the error it
// stops with). Recorded with the JavaScript RTC adapter before it moved to Rust
// (tests/fixtures/moved-interp/rtc-traces-*.json) and compared by tests/interp/rtc-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/rtc-trace.mjs tests/fixtures/moved-interp/rtc-traces-<version>.json
import fs from 'node:fs';
import {halProject} from './helpers.js';
import {wdgTrace} from './wdg-trace.mjs';
import {blankProject} from '../../src/project.js';

const CALLBACKS=`void HAL_RTC_AlarmAEventCallback(RTC_HandleTypeDef *h) { (void)h; a++; }
void HAL_RTCEx_AlarmBEventCallback(RTC_HandleTypeDef *h) { (void)h; b++; }
void HAL_RTCEx_WakeUpTimerEventCallback(RTC_HandleTypeDef *h) { (void)h; w++; }
void HAL_RTCEx_RTCEventCallback(RTC_HandleTypeDef *h) { (void)h; s++; }`;
const HANDLERS=`void RTC_Alarm_IRQHandler(void) { HAL_RTC_AlarmIRQHandler(&hrtc); }
void RTC_WKUP_IRQHandler(void) { HAL_RTCEx_WakeUpTimerIRQHandler(&hrtc); }`;
const F1_HANDLERS=`void RTC_Alarm_IRQHandler(void) { HAL_RTC_AlarmIRQHandler(&hrtc); }
void RTC_IRQHandler(void) { HAL_RTCEx_RTCIRQHandler(&hrtc); }`;
const HEAD='#include "main.h"\n#include <stdio.h>\nRTC_HandleTypeDef hrtc;\nRTC_TimeTypeDef t;\nRTC_DateTypeDef d;\nRTC_AlarmTypeDef al;\nvolatile uint32_t a, b, w, s;\n';
const SHOW4='static void show(void) { HAL_RTC_GetTime(&hrtc, &t, RTC_FORMAT_BIN); HAL_RTC_GetDate(&hrtc, &d, RTC_FORMAT_BIN); printf("%02u-%02u-%02u %02u:%02u:%02u wd%u tf%u a%lu b%lu w%lu ss%lu/%lu\\n", d.Year, d.Month, d.Date, t.Hours, t.Minutes, t.Seconds, d.WeekDay, t.TimeFormat, a, b, w, (unsigned long)t.SubSeconds, (unsigned long)t.SecondFraction); }\n';
const SHOW1='static void show(void) { HAL_RTC_GetTime(&hrtc, &t, RTC_FORMAT_BIN); HAL_RTC_GetDate(&hrtc, &d, RTC_FORMAT_BIN); printf("%02u-%02u-%02u %02u:%02u:%02u wd%u a%lu s%lu\\n", d.Year, d.Month, d.Date, t.Hours, t.Minutes, t.Seconds, d.WeekDay, a, s); }\n';
const INIT4=(hour='RTC_HOURFORMAT_24',A=127,S=255)=>`  hrtc.Instance = RTC;\n  hrtc.Init.HourFormat = ${hour};\n  hrtc.Init.AsynchPrediv = ${A};\n  hrtc.Init.SynchPrediv = ${S};\n  HAL_RTC_Init(&hrtc);\n`;
const INIT1=(pre='RTC_AUTO_1_SECOND')=>`  hrtc.Instance = RTC;\n  hrtc.Init.AsynchPrediv = ${pre};\n  HAL_RTC_Init(&hrtc);\n`;
const NVIC4={RTC_Alarm_IRQn:{enabled:true,priority:1},RTC_WKUP_IRQn:{enabled:true,priority:2}},NVIC1={RTC_Alarm_IRQn:{enabled:true,priority:1},RTC_IRQn:{enabled:true,priority:2}};
const RTC=(clockSource='LSE')=>({RTC:{enabled:true,clockSource}});
const f4=(body,{init=INIT4(),peripherals=RTC(),nvic=NVIC4,extra=CALLBACKS,period=500}={})=>()=>halProject({peripherals,nvic,code:`${HEAD}${extra}\n${SHOW4}int main(void) {\n  HAL_Init();\n${Object.keys(nvic??{}).map(irq=>`  HAL_NVIC_SetPriority(${irq}, 1, 0);\n  HAL_NVIC_EnableIRQ(${irq});\n`).join('')}${init}${body}\n  while (1) { show(); HAL_Delay(${period}); }\n}\n`});
const f1=(body,{init=INIT1(),peripherals=RTC(),nvic=NVIC1,extra=CALLBACKS,period=500}={})=>()=>{
 const p=blankProject('STM32F103RB');p.boardId='nucleo-f103rb';Object.assign(p.mcu.peripherals,peripherals);Object.assign(p.mcu.nvic,nvic);
 p.code=`${HEAD}${extra}\n${SHOW1}int main(void) {\n  HAL_Init();\n${Object.keys(nvic??{}).map(irq=>`  HAL_NVIC_SetPriority(${irq}, 1, 0);\n  HAL_NVIC_EnableIRQ(${irq});\n`).join('')}${init}${body}\n  while (1) { show(); HAL_Delay(${period}); }\n}\n`;return p;};
const time=(h,m,s,fmt='RTC_FORMAT_BIN',tf='')=>`  t.Hours = ${h}; t.Minutes = ${m}; t.Seconds = ${s};${tf?` t.TimeFormat = ${tf};`:''}\n  HAL_RTC_SetTime(&hrtc, &t, ${fmt});\n`;
const date=(wd,mo,da,yr,fmt='RTC_FORMAT_BIN')=>`  d.WeekDay = ${wd}; d.Month = ${mo}; d.Date = ${da}; d.Year = ${yr};\n  HAL_RTC_SetDate(&hrtc, &d, ${fmt});\n`;
const alarm=(h,m,s,{which='RTC_ALARM_A',mask='RTC_ALARMMASK_DATEWEEKDAY',sel='RTC_ALARMDATEWEEKDAYSEL_DATE',day=1,it=true,fmt='RTC_FORMAT_BIN',tf=''}={})=>`  al.AlarmTime.Hours = ${h}; al.AlarmTime.Minutes = ${m}; al.AlarmTime.Seconds = ${s};${tf?` al.AlarmTime.TimeFormat = ${tf};`:''}\n  al.AlarmMask = ${mask}; al.AlarmDateWeekDaySel = ${sel}; al.AlarmDateWeekDay = ${day}; al.Alarm = ${which};\n  HAL_RTC_SetAlarm${it?'_IT':''}(&hrtc, &al, ${fmt});\n`;
const alarm1=(h,m,s,it=true)=>`  al.AlarmTime.Hours = ${h}; al.AlarmTime.Minutes = ${m}; al.AlarmTime.Seconds = ${s}; al.Alarm = RTC_ALARM_A;\n  HAL_RTC_SetAlarm${it?'_IT':''}(&hrtc, &al, RTC_FORMAT_BIN);\n`;
/** [[id, () => project, ms]] */
export function rtcPrograms(){
 const list=[];const add=(id,make,ms=3200)=>list.push([id,make,ms]);
 add('f4 reset values',f4(''));add('f4 time date',f4(time(23,59,58)+date('RTC_WEEKDAY_THURSDAY','RTC_MONTH_DECEMBER',31,26)));
 add('f4 bcd',f4(time('0x23','0x59','0x58','RTC_FORMAT_BCD')+date(4,'RTC_MONTH_DECEMBER','0x31','0x26','RTC_FORMAT_BCD')));
 add('f4 leap day',f4(time(23,59,59)+date(6,2,28,24)));add('f4 non leap',f4(time(23,59,59)+date(7,2,28,27)));add('f4 month end',f4(time(23,59,59)+date(2,4,30,30)));
 add('f4 twelve pm',f4(time(11,59,59,'RTC_FORMAT_BIN','RTC_HOURFORMAT12_PM')+date(1,1,1,0),{init:INIT4('RTC_HOURFORMAT_12')}));
 add('f4 twelve am',f4(time(12,0,1,'RTC_FORMAT_BIN','RTC_HOURFORMAT12_AM'),{init:INIT4('RTC_HOURFORMAT_12')}));
 add('f4 alarm a',f4(time(0,0,0)+alarm(0,0,2)));add('f4 alarm a handlers',f4(time(0,0,0)+alarm(0,0,2),{extra:CALLBACKS+'\n'+HANDLERS}));
 add('f4 alarm a+b',f4(time(0,0,0)+alarm(0,0,1)+alarm(0,0,2,{which:'RTC_ALARM_B'})));
 add('f4 alarm seconds masked',f4(time(0,0,0)+alarm(0,0,30,{mask:'RTC_ALARMMASK_DATEWEEKDAY | RTC_ALARMMASK_SECONDS'})));
 add('f4 alarm all masked',f4(time(5,6,7)+alarm(0,0,0,{mask:'RTC_ALARMMASK_ALL'})));
 add('f4 alarm date',f4(time(0,0,0)+date(1,1,15,25)+alarm(0,0,1,{mask:'RTC_ALARMMASK_NONE',day:15})));add('f4 alarm other date',f4(time(0,0,0)+date(1,1,15,25)+alarm(0,0,1,{mask:'RTC_ALARMMASK_NONE',day:16})));
 add('f4 alarm weekday',f4(time(0,0,0)+date(3,1,15,25)+alarm(0,0,1,{mask:'RTC_ALARMMASK_NONE',sel:'RTC_ALARMDATEWEEKDAYSEL_WEEKDAY',day:3})));
 add('f4 alarm polled',f4(time(0,0,0)+alarm(0,0,1,{it:false})));add('f4 alarm nvic off',f4(time(0,0,0)+alarm(0,0,1),{nvic:{}}));
 add('f4 alarm bcd',f4(time(0,0,0)+alarm('0x00','0x00','0x02',{fmt:'RTC_FORMAT_BCD'})));
 add('f4 alarm deactivated',f4(time(0,0,0)+alarm(0,0,1)+'  HAL_RTC_DeactivateAlarm(&hrtc, RTC_ALARM_A);\n'));
 add('f4 alarm twelve',f4(time(11,59,59,'RTC_FORMAT_BIN','RTC_HOURFORMAT12_AM')+alarm(12,0,1,{tf:'RTC_HOURFORMAT12_PM'}),{init:INIT4('RTC_HOURFORMAT_12')}));
 for(const [counter,clock] of [[0,'RTC_WAKEUPCLOCK_CK_SPRE_16BITS'],[1,'RTC_WAKEUPCLOCK_CK_SPRE_16BITS'],[2047,'RTC_WAKEUPCLOCK_RTCCLK_DIV16'],[8191,'RTC_WAKEUPCLOCK_RTCCLK_DIV2'],[0,'RTC_WAKEUPCLOCK_CK_SPRE_17BITS']])
  add(`f4 wakeup ${counter} ${clock.slice(16)}`,f4(`  HAL_RTCEx_SetWakeUpTimer_IT(&hrtc, ${counter}, ${clock});\n`));
 add('f4 wakeup polled',f4('  HAL_RTCEx_SetWakeUpTimer(&hrtc, 0, RTC_WAKEUPCLOCK_CK_SPRE_16BITS);\n'));
 add('f4 wakeup deactivated',f4('  HAL_RTCEx_SetWakeUpTimer_IT(&hrtc, 0, RTC_WAKEUPCLOCK_CK_SPRE_16BITS);\n  HAL_Delay(1500);\n  HAL_RTCEx_DeactivateWakeUpTimer(&hrtc);\n'));
 add('f4 wakeup and alarm, handlers',f4(time(0,0,0)+alarm(0,0,2)+'  HAL_RTCEx_SetWakeUpTimer_IT(&hrtc, 0, RTC_WAKEUPCLOCK_CK_SPRE_16BITS);\n',{extra:CALLBACKS+'\n'+HANDLERS}));
 add('f4 fast prescaler',f4(time(0,0,58),{init:INIT4('RTC_HOURFORMAT_24',127,127)}));add('f4 lsi',f4(time(0,0,58),{peripherals:RTC('LSI'),init:INIT4('RTC_HOURFORMAT_24',127,249)}));
 add('f4 reinit keeps time',f4(time(1,2,3)+'  HAL_Delay(1200);\n'+INIT4()));
 add('f4 backup',f4('  HAL_PWR_EnableBkUpAccess();\n  __HAL_RCC_RTC_ENABLE();\n  HAL_RTCEx_BKUPWrite(&hrtc, RTC_BKP_DR1, 0x12345678);\n  HAL_RTCEx_BKUPWrite(&hrtc, RTC_BKP_DR19, 7);\n  printf("bkp %lx %lu %lu\\n", (unsigned long)HAL_RTCEx_BKUPRead(&hrtc, RTC_BKP_DR1), (unsigned long)HAL_RTCEx_BKUPRead(&hrtc, RTC_BKP_DR19), (unsigned long)HAL_RTCEx_BKUPRead(&hrtc, RTC_BKP_DR5));\n  HAL_RTC_WaitForSynchro(&hrtc);\n',{period:1000}),1200);
 add('f4 msp',f4('',{extra:CALLBACKS+'\nvoid HAL_RTC_MspInit(RTC_HandleTypeDef *h) { (void)h; printf("msp\\n"); }'}),600);
 add('f1 reset values',f1(''));add('f1 time date',f1(time(23,59,58)+date('RTC_WEEKDAY_THURSDAY',12,31,26)));add('f1 bcd december',f1(time('0x23','0x59','0x58','RTC_FORMAT_BCD')+date(4,'RTC_MONTH_DECEMBER','0x31','0x26','RTC_FORMAT_BCD')));
 add('f1 alarm',f1(time(0,0,0)+alarm1(0,0,2)));add('f1 alarm handlers',f1(time(0,0,0)+alarm1(0,0,2),{extra:CALLBACKS+'\n'+F1_HANDLERS}));add('f1 second',f1('  HAL_RTCEx_SetSecond_IT(&hrtc);\n'));
 add('f1 second off',f1('  HAL_RTCEx_SetSecond_IT(&hrtc);\n  HAL_Delay(1500);\n  HAL_RTCEx_DeactivateSecond(&hrtc);\n'));add('f1 prescaler',f1(time(0,0,58),{init:INIT1(32767)}));add('f1 fast prescaler',f1(time(0,0,58),{init:INIT1(16383)}));
 add('f1 backup',f1('  __HAL_RCC_BKP_CLK_ENABLE();\n  HAL_RTCEx_BKUPWrite(&hrtc, RTC_BKP_DR1, 0x12345678);\n  printf("bkp %lx\\n", (unsigned long)HAL_RTCEx_BKUPRead(&hrtc, RTC_BKP_DR1));\n',{period:1000}),1200);
 const bad=(id,make)=>add('bad '+id,make,300);
 bad('no init',f4(time(1,2,3),{init:'  hrtc.Instance = RTC;\n'}));bad('rtc off',f4('',{peripherals:{}}));bad('wrong handle',f4('  HAL_RTC_GetTime((RTC_HandleTypeDef *)&t, &t, RTC_FORMAT_BIN);\n'));
 bad('prescaler range',f4('',{init:INIT4('RTC_HOURFORMAT_24',128,255)}));bad('hour format',f4('',{init:INIT4(3)}));
 bad('hours',f4(time(24,0,0)));bad('minutes',f4(time(0,60,0)));bad('seconds bcd',f4(time(0,0,'0x5A','RTC_FORMAT_BCD')));bad('twelve hours 0',f4(time(0,0,0),{init:INIT4('RTC_HOURFORMAT_12')}));
 bad('month',f4(date(1,13,1,0)));bad('date 31 april',f4(date(1,4,31,26)));bad('feb 29',f4(date(1,2,29,27)));bad('year',f4(date(1,1,1,100)));bad('weekday',f4(date(0,1,1,1)));bad('month october bin',f4(date(1,'RTC_MONTH_OCTOBER',5,26)));
 bad('alarm selector',f4(alarm(0,0,1,{which:5})));bad('alarm weekday range',f4(alarm(0,0,1,{mask:'RTC_ALARMMASK_NONE',sel:'RTC_ALARMDATEWEEKDAYSEL_WEEKDAY',day:8})));bad('alarm date range',f4(alarm(0,0,1,{mask:'RTC_ALARMMASK_NONE',day:32})));
 bad('wakeup counter',f4('  HAL_RTCEx_SetWakeUpTimer_IT(&hrtc, 70000, RTC_WAKEUPCLOCK_CK_SPRE_16BITS);\n'));bad('wakeup clock',f4('  HAL_RTCEx_SetWakeUpTimer_IT(&hrtc, 0, 5);\n'));bad('wakeup too short',f4('  HAL_RTCEx_SetWakeUpTimer_IT(&hrtc, 0, RTC_WAKEUPCLOCK_RTCCLK_DIV2);\n'));
 bad('second on f4',f4('  HAL_RTCEx_SetSecond_IT(&hrtc);\n'));bad('bkp clock on f4',f4('  __HAL_RCC_BKP_CLK_ENABLE();\n'));bad('backup number',f4('  HAL_RTCEx_BKUPWrite(&hrtc, 20, 1);\n'));bad('unsupported',f4('  HAL_RTC_DeInit(&hrtc);\n'));
 bad('f1 october bin',f1(date(1,'RTC_MONTH_OCTOBER',5,26)));bad('f1 wakeup',f1('  HAL_RTCEx_SetWakeUpTimer_IT(&hrtc, 0, 4);\n'));bad('f1 backup number',f1('  HAL_RTCEx_BKUPRead(&hrtc, 11);\n'));bad('f1 no init',f1(time(1,2,3),{init:'  hrtc.Instance = RTC;\n'}));
 return list;
}
if(process.argv[2]&&/rtc-trace.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of rtcPrograms())traces[id]=wdgTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript RTC adapter (src/hal-rtc.js of 1.63.67).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
