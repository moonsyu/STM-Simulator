// Timer programs on the built-in interpreter and what a run of each looks like: what is printed and warned, the pins
// every 10 ms, the error it stops with. Recorded with the JavaScript timer adapter before it moved to Rust
// (tests/fixtures/moved-interp/tim-traces-*.json) and compared by tests/interp/tim-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/tim-trace.mjs tests/fixtures/moved-interp/tim-traces-<version>.json
import fs from 'node:fs';
import {halProject,run,advance,pin} from './helpers.js';
import {blankProject} from '../../src/project.js';

const HEAD=`#include "main.h"
#include <stdio.h>
TIM_HandleTypeDef htim;
TIM_OC_InitTypeDef oc;
TIM_IC_InitTypeDef ic;
TIM_Encoder_InitTypeDef enc;
TIM_MasterConfigTypeDef mc;
TIM_ClockConfigTypeDef cc;
TIM_BreakDeadTimeConfigTypeDef bd;
volatile uint32_t ups, hits, caps, chan;
void HAL_TIM_PeriodElapsedCallback(TIM_HandleTypeDef *h) { (void)h; ups++; }
void HAL_TIM_OC_DelayElapsedCallback(TIM_HandleTypeDef *h) { hits++; chan = h->Channel; }
void HAL_TIM_IC_CaptureCallback(TIM_HandleTypeDef *h) { caps++; chan = h->Channel; }
`;
const SHOW='    printf("cnt=%lu down=%lu arr=%lu ups=%lu hits=%lu caps=%lu ch=%lu\\n", (unsigned long)__HAL_TIM_GET_COUNTER(&htim), (unsigned long)__HAL_TIM_IS_TIM_COUNTING_DOWN(&htim), (unsigned long)__HAL_TIM_GET_AUTORELOAD(&htim), ups, hits, caps, chan);\n';
const init=(id,psc,arr,{mode='TIM_COUNTERMODE_UP',kind='Base',rep=null,div='TIM_CLOCKDIVISION_DIV1'}={})=>`  htim.Instance = ${id};\n  htim.Init.Prescaler = ${psc};\n  htim.Init.CounterMode = ${mode};\n  htim.Init.Period = ${arr};\n  htim.Init.ClockDivision = ${div};\n${rep===null?'':`  htim.Init.RepetitionCounter = ${rep};\n`}  HAL_TIM_${kind}_Init(&htim);\n`;
const pwmCh=(ch,pulse,{mode='TIM_OCMODE_PWM1',pol='TIM_OCPOLARITY_HIGH'}={})=>`  oc.OCMode = ${mode}; oc.Pulse = ${pulse}; oc.OCPolarity = ${pol};\n  HAL_TIM_PWM_ConfigChannel(&htim, &oc, ${ch});\n`;
const ocCh=(ch,mode,pulse,pol='TIM_OCPOLARITY_HIGH')=>`  oc.OCMode = ${mode}; oc.Pulse = ${pulse}; oc.OCPolarity = ${pol};\n  HAL_TIM_OC_ConfigChannel(&htim, &oc, ${ch});\n`;
const icCh=(ch,{pol='TIM_ICPOLARITY_RISING',sel='TIM_ICSELECTION_DIRECTTI',psc='TIM_ICPSC_DIV1',filter=0}={})=>`  ic.ICPolarity = ${pol}; ic.ICSelection = ${sel}; ic.ICPrescaler = ${psc}; ic.ICFilter = ${filter};\n  HAL_TIM_IC_ConfigChannel(&htim, &ic, ${ch});\n`;
const on={enabled:true,priority:1},NVIC={TIM2:{TIM2_IRQn:on},TIM1:{TIM1_UP_TIM10_IRQn:on,TIM1_CC_IRQn:on},TIM6:{TIM6_DAC_IRQn:on},TIM3:{TIM3_IRQn:on}};
// A program on TIM `id` (its Pinout prescaler / period are the ones the source initializes with).
const prog=(id,psc,arr,body,{pins={},extra='',period=50,f1=false,nvic=f1?{TIM2_IRQn:on}:NVIC[id],clock,mode}={})=>()=>{
 const code=`${HEAD}${extra}\nint main(void) {\n  HAL_Init();\n${Object.keys(nvic??{}).map(irq=>`  HAL_NVIC_SetPriority(${irq}, 1, 0);\n  HAL_NVIC_EnableIRQ(${irq});\n`).join('')}${body}\n  while (1) {\n${SHOW}    HAL_Delay(${period});\n  }\n}\n`;
 if(!f1)return halProject({pins,peripherals:{[id]:{enabled:true,prescaler:psc,period:arr,...(mode?{mode}:{})}},nvic,clock,code});
 const p=blankProject('STM32F103RB');p.boardId='nucleo-f103rb';Object.assign(p.mcu.pins,pins);Object.assign(p.mcu.peripherals,{[id]:{enabled:true,prescaler:psc,period:arr}});Object.assign(p.mcu.nvic,{TIM2_IRQn:{enabled:true,priority:1}});p.code=code;return p;
};
const P={PA5:pin('TIM2_CH1')},P2={PA5:pin('TIM2_CH1'),PB3:pin('TIM2_CH2')},A={PA8:pin('TIM1_CH1'),PA7:pin('TIM1_CH1N')},AN={PA7:pin('TIM1_CH1N')};
/** [[id, () => project, ms]] */
export function timPrograms(){
 const list=[];const add=(id,make,ms=420)=>list.push([id,make,ms]);
 const T=(body,options)=>prog('TIM2',15999,499,init('TIM2',15999,499)+body,options);
 add('base',T('  HAL_TIM_Base_Start(&htim);\n'));add('base it',T('  HAL_TIM_Base_Start_IT(&htim);\n'),1300);add('base not started',T(''));
 add('base it fast',prog('TIM2',15,999,init('TIM2',15,999)+'  HAL_TIM_Base_Start_IT(&htim);\n'),60);
 add('base stop',T('  HAL_TIM_Base_Start_IT(&htim);\n  HAL_Delay(700);\n  HAL_TIM_Base_Stop_IT(&htim);\n'),1300);add('base start twice',T('  printf("%d %d\\n", (int)HAL_TIM_Base_Start(&htim), (int)HAL_TIM_Base_Start(&htim));\n'),120);
 for(const mode of ['TIM_COUNTERMODE_DOWN','TIM_COUNTERMODE_CENTERALIGNED1','TIM_COUNTERMODE_CENTERALIGNED3'])add('base it '+mode.slice(16),prog('TIM2',15999,499,init('TIM2',15999,499,{mode})+'  HAL_TIM_Base_Start_IT(&htim);\n'),1300);
 add('flag polling',T('  HAL_TIM_Base_Start(&htim);\n  HAL_Delay(1100);\n  printf("flag %d\\n", (int)__HAL_TIM_GET_FLAG(&htim, TIM_FLAG_UPDATE));\n  __HAL_TIM_CLEAR_FLAG(&htim, TIM_FLAG_UPDATE);\n  printf("flag %d\\n", (int)__HAL_TIM_GET_FLAG(&htim, TIM_FLAG_UPDATE));\n  __HAL_TIM_CLEAR_IT(&htim, TIM_IT_UPDATE);\n'),1400);
 add('set counter',T('  HAL_TIM_Base_Start_IT(&htim);\n  HAL_Delay(100);\n  __HAL_TIM_SET_COUNTER(&htim, 450);\n'),700);
 add('set counter center',prog('TIM2',15999,499,init('TIM2',15999,499,{mode:'TIM_COUNTERMODE_CENTERALIGNED1'})+'  HAL_TIM_Base_Start(&htim);\n  HAL_Delay(600);\n  __HAL_TIM_SET_COUNTER(&htim, 100);\n'),900);
 add('set autoreload',T('  HAL_TIM_Base_Start_IT(&htim);\n  HAL_Delay(100);\n  __HAL_TIM_SET_AUTORELOAD(&htim, 199);\n'),900);add('set prescaler',T('  HAL_TIM_Base_Start_IT(&htim);\n  HAL_Delay(100);\n  __HAL_TIM_SET_PRESCALER(&htim, 7999);\n'),900);
 add('clock source, master',T('  cc.ClockSource = TIM_CLOCKSOURCE_INTERNAL;\n  HAL_TIM_ConfigClockSource(&htim, &cc);\n  mc.MasterOutputTrigger = TIM_TRGO_UPDATE; mc.MasterSlaveMode = TIM_MASTERSLAVEMODE_DISABLE;\n  HAL_TIMEx_MasterConfigSynchronization(&htim, &mc);\n  HAL_TIM_Base_Start(&htim);\n'),160);
 add('one pulse',prog('TIM2',15999,499,init('TIM2',15999,499)+'  HAL_TIM_OnePulse_Init(&htim, TIM_OPMODE_SINGLE);\n'+pwmCh('TIM_CHANNEL_1',100)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  HAL_TIM_Base_Start_IT(&htim);\n',{pins:P}),900);
 add('basic timer',prog('TIM6',15999,99,init('TIM6',15999,99)+'  HAL_TIM_Base_Start_IT(&htim);\n'),500);
 const W=(body,psc=15,arr=999,options={})=>prog('TIM2',psc,arr,init('TIM2',psc,arr,{kind:'PWM',...options.init})+body,{pins:P2,...options});
 for(const pulse of [0,250,999,1000,1500])add('pwm '+pulse,W(pwmCh('TIM_CHANNEL_1',pulse)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n'),160);
 add('pwm two channels',W(pwmCh('TIM_CHANNEL_1',250)+pwmCh('TIM_CHANNEL_2',750)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_2);\n'),160);
 add('pwm stop',W(pwmCh('TIM_CHANNEL_1',250)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  HAL_Delay(60);\n  HAL_TIM_PWM_Stop(&htim, TIM_CHANNEL_1);\n'),200);
 add('pwm set compare',W(pwmCh('TIM_CHANNEL_1',100)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  for (int i = 0; i < 5; i++) { HAL_Delay(20); __HAL_TIM_SET_COMPARE(&htim, TIM_CHANNEL_1, 100 + i * 200); printf("ccr %lu\\n", (unsigned long)__HAL_TIM_GET_COMPARE(&htim, TIM_CHANNEL_1)); }\n'),260);
 add('pwm slow',W(pwmCh('TIM_CHANNEL_1',300)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n',15999,1999),600);add('pwm center',W(pwmCh('TIM_CHANNEL_1',250)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n',15,999,{init:{mode:'TIM_COUNTERMODE_CENTERALIGNED1'}}),160);
 add('pwm period 1',W(pwmCh('TIM_CHANNEL_1',1)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n',15,0),120);add('pwm with base it',W(pwmCh('TIM_CHANNEL_1',400)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  HAL_TIM_Base_Start_IT(&htim);\n',15999,99),700);
 add('pwm clock 84 MHz',W(pwmCh('TIM_CHANNEL_1',500)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n',83,999,{clock:84000000}),160);
 const O=(body,options={})=>prog('TIM2',15999,499,init('TIM2',15999,499,{kind:'OC',...options.init})+body,{pins:P2,...options});
 for(const [mode,pol] of [['TIM_OCMODE_TOGGLE','TIM_OCPOLARITY_HIGH'],['TIM_OCMODE_ACTIVE','TIM_OCPOLARITY_HIGH'],['TIM_OCMODE_ACTIVE','TIM_OCPOLARITY_LOW'],['TIM_OCMODE_INACTIVE','TIM_OCPOLARITY_HIGH'],['TIM_OCMODE_FORCED_ACTIVE','TIM_OCPOLARITY_HIGH'],['TIM_OCMODE_FORCED_INACTIVE','TIM_OCPOLARITY_LOW'],['TIM_OCMODE_TIMING','TIM_OCPOLARITY_HIGH']])
  add(`oc ${mode.slice(11)} ${pol.slice(15)}`,O(ocCh('TIM_CHANNEL_1',mode,100,pol)+'  HAL_TIM_OC_Start(&htim, TIM_CHANNEL_1);\n'),1300);
 add('oc it',O(ocCh('TIM_CHANNEL_1','TIM_OCMODE_TIMING',100)+'  HAL_TIM_OC_Start_IT(&htim, TIM_CHANNEL_1);\n'),1700);add('oc it toggle two',O(ocCh('TIM_CHANNEL_1','TIM_OCMODE_TOGGLE',100)+ocCh('TIM_CHANNEL_2','TIM_OCMODE_ACTIVE',300)+'  HAL_TIM_OC_Start_IT(&htim, TIM_CHANNEL_1);\n  HAL_TIM_OC_Start_IT(&htim, TIM_CHANNEL_2);\n'),1700);
 add('oc center it',O(ocCh('TIM_CHANNEL_1','TIM_OCMODE_TOGGLE',100)+'  HAL_TIM_OC_Start_IT(&htim, TIM_CHANNEL_1);\n',{init:{mode:'TIM_COUNTERMODE_CENTERALIGNED1'}}),1700);add('oc down',O(ocCh('TIM_CHANNEL_1','TIM_OCMODE_ACTIVE',100)+'  HAL_TIM_OC_Start(&htim, TIM_CHANNEL_1);\n',{init:{mode:'TIM_COUNTERMODE_DOWN'}}),900);
 add('oc stop, set compare',O(ocCh('TIM_CHANNEL_1','TIM_OCMODE_TOGGLE',100)+'  HAL_TIM_OC_Start_IT(&htim, TIM_CHANNEL_1);\n  HAL_Delay(700);\n  __HAL_TIM_SET_COMPARE(&htim, TIM_CHANNEL_1, 300);\n  HAL_Delay(700);\n  HAL_TIM_OC_Stop_IT(&htim, TIM_CHANNEL_1);\n'),1900);
 add('oc pulse above arr',O(ocCh('TIM_CHANNEL_1','TIM_OCMODE_TOGGLE',600)+'  HAL_TIM_OC_Start_IT(&htim, TIM_CHANNEL_1);\n'),700);
 add('ic idle',prog('TIM2',15,65535,init('TIM2',15,65535,{kind:'IC'})+icCh('TIM_CHANNEL_1')+'  HAL_TIM_IC_Start_IT(&htim, TIM_CHANNEL_1);\n  printf("cap %lu\\n", (unsigned long)HAL_TIM_ReadCapturedValue(&htim, TIM_CHANNEL_1));\n  __HAL_TIM_SET_CAPTUREPOLARITY(&htim, TIM_CHANNEL_1, TIM_ICPOLARITY_FALLING);\n',{pins:P}),200);
 add('encoder idle',prog('TIM2',0,65535,'  enc.EncoderMode = TIM_ENCODERMODE_TI12; enc.IC1Polarity = TIM_ICPOLARITY_RISING; enc.IC1Selection = TIM_ICSELECTION_DIRECTTI; enc.IC1Prescaler = TIM_ICPSC_DIV1; enc.IC1Filter = 0; enc.IC2Polarity = TIM_ICPOLARITY_RISING; enc.IC2Selection = TIM_ICSELECTION_DIRECTTI; enc.IC2Prescaler = TIM_ICPSC_DIV1; enc.IC2Filter = 0;\n  htim.Instance = TIM2; htim.Init.Prescaler = 0; htim.Init.CounterMode = TIM_COUNTERMODE_UP; htim.Init.Period = 65535; htim.Init.ClockDivision = 0;\n  HAL_TIM_Encoder_Init(&htim, &enc);\n  HAL_TIM_Encoder_Start(&htim, TIM_CHANNEL_ALL);\n  __HAL_TIM_SET_COUNTER(&htim, 100);\n',{pins:P2}),200);
 const ADV=(body,options={})=>prog('TIM1',15,999,init('TIM1',15,999,{kind:'PWM',rep:0,...options.init})+body,{pins:A,mode:'pwm',...options});
 add('advanced pwm + n',ADV(pwmCh('TIM_CHANNEL_1',300)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  HAL_TIMEx_PWMN_Start(&htim, TIM_CHANNEL_1);\n'),160);add('advanced n only',ADV(pwmCh('TIM_CHANNEL_1',300)+'  HAL_TIMEx_PWMN_Start(&htim, TIM_CHANNEL_1);\n',{pins:AN}),160);
 add('advanced n stop',ADV(pwmCh('TIM_CHANNEL_1',300)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  HAL_TIMEx_PWMN_Start(&htim, TIM_CHANNEL_1);\n  HAL_Delay(60);\n  HAL_TIMEx_PWMN_Stop(&htim, TIM_CHANNEL_1);\n'),200);
 add('advanced dead time',ADV('  bd.DeadTime = 40; bd.BreakState = TIM_BREAK_DISABLE;\n  HAL_TIMEx_ConfigBreakDeadTime(&htim, &bd);\n'+pwmCh('TIM_CHANNEL_1',300)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n  HAL_TIMEx_PWMN_Start(&htim, TIM_CHANNEL_1);\n'),160);
 add('advanced repetition',prog('TIM1',15999,99,init('TIM1',15999,99,{rep:2})+'  HAL_TIM_Base_Start_IT(&htim);\n',{}),1300);
 add('advanced ocn',prog('TIM1',15999,499,init('TIM1',15999,499,{kind:'OC',rep:0})+ocCh('TIM_CHANNEL_1','TIM_OCMODE_TOGGLE',100)+'  HAL_TIM_OC_Start(&htim, TIM_CHANNEL_1);\n  HAL_TIMEx_OCN_Start(&htim, TIM_CHANNEL_1);\n',{pins:A,mode:'oc'}),1300);
 add('f1 pwm',prog('TIM2',7,999,init('TIM2',7,999,{kind:'PWM'})+pwmCh('TIM_CHANNEL_1',250)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n',{pins:{PA0:pin('TIM2_CH1')},f1:true}),160);add('f1 base it',prog('TIM2',7999,499,init('TIM2',7999,499)+'  HAL_TIM_Base_Start_IT(&htim);\n',{f1:true}),1300);
 const bad=(id,make)=>add('bad '+id,make,200);
 bad('counter mode',prog('TIM2',15999,499,init('TIM2',15999,499,{mode:5})));bad('clock division',prog('TIM2',15999,499,init('TIM2',15999,499,{div:'0x100'})));
 bad('prescaler differs',prog('TIM2',15999,499,init('TIM2',100,499)));bad('period range',prog('TIM3',15999,499,init('TIM3',15999,70000)));bad('basic pwm',prog('TIM6',15999,99,init('TIM6',15999,99,{kind:'PWM'})));
 bad('basic channel',prog('TIM6',15999,99,init('TIM6',15999,99)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n'));bad('no init',prog('TIM2',15999,499,'  htim.Instance = TIM2;\n  HAL_TIM_Base_Start(&htim);\n'));
 bad('reinit running',T('  HAL_TIM_Base_Start(&htim);\n'+init('TIM2',15999,499)));bad('channel not configured',W('  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n'));bad('channel number',W(pwmCh(5,100)));
 bad('pwm2',W(pwmCh('TIM_CHANNEL_1',100,{mode:'TIM_OCMODE_PWM2'})));bad('pwm low',W(pwmCh('TIM_CHANNEL_1',100,{pol:'TIM_OCPOLARITY_LOW'})));bad('pwm too fast',W(pwmCh('TIM_CHANNEL_1',10)+'  HAL_TIM_PWM_Start(&htim, TIM_CHANNEL_1);\n',15,99));
 bad('pwm it',W(pwmCh('TIM_CHANNEL_1',100)+'  HAL_TIM_PWM_Start_IT(&htim, TIM_CHANNEL_1);\n'));bad('mode mismatch',W(pwmCh('TIM_CHANNEL_1',100)+'  HAL_TIM_OC_Start(&htim, TIM_CHANNEL_1);\n'));
 bad('oc mode',O(ocCh('TIM_CHANNEL_1','TIM_OCMODE_PWM1',100)));bad('oc toggle too fast',prog('TIM2',15,99,init('TIM2',15,99,{kind:'OC'})+ocCh('TIM_CHANNEL_1','TIM_OCMODE_TOGGLE',10)+'  HAL_TIM_OC_Start(&htim, TIM_CHANNEL_1);\n',{pins:P}));
 bad('oc it too fast',prog('TIM2',15,49,init('TIM2',15,49,{kind:'OC'})+ocCh('TIM_CHANNEL_1','TIM_OCMODE_TIMING',10)+'  HAL_TIM_OC_Start_IT(&htim, TIM_CHANNEL_1);\n',{pins:P}));bad('base it too fast',prog('TIM2',15,49,init('TIM2',15,49)+'  HAL_TIM_Base_Start_IT(&htim);\n'));
 bad('ic selection',prog('TIM2',15,65535,init('TIM2',15,65535,{kind:'IC'})+icCh('TIM_CHANNEL_1',{sel:'TIM_ICSELECTION_INDIRECTTI'}),{pins:P}));bad('capture polarity on pwm',W(pwmCh('TIM_CHANNEL_1',100)+'  __HAL_TIM_SET_CAPTUREPOLARITY(&htim, TIM_CHANNEL_1, 0);\n'));
 bad('clock source',T('  cc.ClockSource = 0x2000;\n  HAL_TIM_ConfigClockSource(&htim, &cc);\n'));bad('trgo',T('  mc.MasterOutputTrigger = 0x30; mc.MasterSlaveMode = 0;\n  HAL_TIMEx_MasterConfigSynchronization(&htim, &mc);\n'));
 bad('flag other',T('  __HAL_TIM_GET_FLAG(&htim, TIM_FLAG_CC1);\n'));bad('set counter range',prog('TIM3',15999,499,init('TIM3',15999,499)+'  __HAL_TIM_SET_COUNTER(&htim, 70000);\n'));bad('one pulse mode',T('  HAL_TIM_OnePulse_Init(&htim, 3);\n'));
 bad('one pulse running',T('  HAL_TIM_Base_Start(&htim);\n  HAL_TIM_OnePulse_Init(&htim, TIM_OPMODE_SINGLE);\n'));bad('complementary on tim2',W(pwmCh('TIM_CHANNEL_1',100)+'  HAL_TIMEx_PWMN_Start(&htim, TIM_CHANNEL_1);\n'));bad('dead time on tim2',T('  HAL_TIMEx_ConfigBreakDeadTime(&htim, &bd);\n'));
 bad('break',ADV('  bd.DeadTime = 0; bd.BreakState = TIM_BREAK_ENABLE;\n  HAL_TIMEx_ConfigBreakDeadTime(&htim, &bd);\n'));bad('encoder base start',prog('TIM2',0,65535,'  enc.EncoderMode = TIM_ENCODERMODE_TI12; enc.IC1Selection = TIM_ICSELECTION_DIRECTTI; enc.IC2Selection = TIM_ICSELECTION_DIRECTTI;\n  htim.Instance = TIM2; htim.Init.Prescaler = 0; htim.Init.CounterMode = TIM_COUNTERMODE_UP; htim.Init.Period = 65535; htim.Init.ClockDivision = 0;\n  HAL_TIM_Encoder_Init(&htim, &enc);\n  HAL_TIM_Base_Start(&htim);\n',{pins:P2}));
 bad('encoder channel',prog('TIM2',0,65535,'  enc.EncoderMode = TIM_ENCODERMODE_TI12; enc.IC1Selection = TIM_ICSELECTION_DIRECTTI; enc.IC2Selection = TIM_ICSELECTION_DIRECTTI;\n  htim.Instance = TIM2; htim.Init.Prescaler = 0; htim.Init.CounterMode = TIM_COUNTERMODE_UP; htim.Init.Period = 65535; htim.Init.ClockDivision = 0;\n  HAL_TIM_Encoder_Init(&htim, &enc);\n  HAL_TIM_Encoder_Start(&htim, TIM_CHANNEL_1);\n',{pins:P2}));
 bad('encoder mode',prog('TIM2',0,65535,'  enc.EncoderMode = 7;\n  htim.Instance = TIM2; htim.Init.Prescaler = 0; htim.Init.CounterMode = TIM_COUNTERMODE_UP; htim.Init.Period = 65535; htim.Init.ClockDivision = 0;\n  HAL_TIM_Encoder_Init(&htim, &enc);\n',{pins:P2}));
 return list;
}
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
export function timTrace(make,ms){
 let r,error=null,hash=2166136261;const marks=[];
 try{r=run(make());for(let t=5;t<=ms;t+=5){advance(r.s,t,5);hash=mix(hash,JSON.stringify(r.s.runtime.gpio)+'|'+r.s.runtime.steps);if(t%50===0)marks.push([r.output.length,r.warnings.length,hash]);}}
 catch(e){error=String(e?.message??e);}
 return {error,output:r?.output??null,warnings:r?.warnings??null,marks,gpio:r?JSON.stringify(r.s.runtime.gpio):null};
}
if(process.argv[2]&&/tim-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of timPrograms())traces[id]=timTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript timer adapter (src/hal-timers.js of 1.63.68).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
