// Watchdog programs on the built-in interpreter and what a run of each looks like: what is printed and warned, when the
// program restarts, the error it stops with. Recorded with the JavaScript watchdog adapter before it moved to Rust
// (tests/fixtures/moved-interp/wdg-traces-*.json) and compared by tests/interp/wdg-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/wdg-trace.mjs tests/fixtures/moved-interp/wdg-traces-<version>.json
import fs from 'node:fs';
import {halProject,run,advance} from './helpers.js';
import {blankProject} from '../../src/project.js';
import {generateHal} from '../../src/mcu-config.js';

const boot='  printf("boot iwdg=%d wwdg=%d sft=%d por=%d pin=%d\\n", (int)__HAL_RCC_GET_FLAG(RCC_FLAG_IWDGRST), (int)__HAL_RCC_GET_FLAG(RCC_FLAG_WWDGRST), (int)__HAL_RCC_GET_FLAG(RCC_FLAG_SFTRST), (int)__HAL_RCC_GET_FLAG(RCC_FLAG_PORRST), (int)__HAL_RCC_GET_FLAG(RCC_FLAG_PINRST));';
const raw=(peripherals,body,extra='',nvic={})=>halProject({peripherals,nvic,code:`#include "main.h"\n#include <stdio.h>\nIWDG_HandleTypeDef hiwdg;\nWWDG_HandleTypeDef hwwdg;\nvolatile uint32_t early;\n${extra}\nint main(void) {\n  HAL_Init();\n${boot}\n${body}\n  while (1) { HAL_Delay(1); }\n}\n`});
const f1=p=>{const q=blankProject('STM32F103RB');q.boardId='nucleo-f103rb';Object.assign(q.mcu.peripherals,p.peripherals);q.code=generateHal(q.mcu,{minimal:true}).replace('  /* USER CODE BEGIN 2 */','  /* USER CODE BEGIN 2 */\n'+boot).replace('    /* USER CODE BEGIN 3 */','    /* USER CODE BEGIN 3 */\n'+p.loop);return q;};
const IW='  hiwdg.Instance = IWDG;',WW='  hwwdg.Instance = WWDG;';
const iwdg=(pr,reload)=>`${IW}\n  hiwdg.Init.Prescaler = ${pr};\n  hiwdg.Init.Reload = ${reload};\n  HAL_IWDG_Init(&hiwdg);`;
const wwdg=(pr,win,cnt,ewi)=>`${WW}\n  hwwdg.Init.Prescaler = ${pr};\n  hwwdg.Init.Window = ${win};\n  hwwdg.Init.Counter = ${cnt};\n  hwwdg.Init.EWIMode = ${ewi};\n  HAL_WWDG_Init(&hwwdg);`;
const ON={IWDG:{enabled:true},WWDG:{enabled:true}};
const EWI='void HAL_WWDG_EarlyWakeupCallback(WWDG_HandleTypeDef *h) { early++; HAL_WWDG_Refresh(h); }\nvoid WWDG_IRQHandler(void) { HAL_WWDG_IRQHandler(&hwwdg); }';
/** [[id, () => project, ms]] */
export function wdgPrograms(){
 const list=[];const add=(id,make,ms=260)=>list.push([id,make,ms]);
 for(const [pr,reload] of [[32,99],[4,49],[64,30],[256,5]])for(const loop of ['    HAL_Delay(50);','    HAL_IWDG_Refresh(&hiwdg);\n    HAL_Delay(20);','    static int n; if (n++ < 4) HAL_IWDG_Refresh(&hiwdg);\n    HAL_Delay(15);'])
  add(`iwdg ${pr}/${reload} ${loop.length}`,()=>halProject({peripherals:{IWDG:{enabled:true,prescaler:pr,reload}},init:boot,loop}));
 add('iwdg f1',()=>f1({peripherals:{IWDG:{enabled:true,prescaler:32,reload:99}},loop:'    HAL_Delay(50);'}));
 for(const [pr,win,cnt] of [[1,80,127],[8,127,127],[2,100,110],[4,64,90]])for(const loop of ['    HAL_Delay(14);\n    HAL_WWDG_Refresh(&hwwdg);','    HAL_Delay(5);\n    HAL_WWDG_Refresh(&hwwdg);','    HAL_Delay(200);','    HAL_Delay(2);'])
  add(`wwdg ${pr}/${win}/${cnt} ${loop.length}`,()=>halProject({peripherals:{WWDG:{enabled:true,prescaler:pr,window:win,counter:cnt}},init:boot,loop}));
 add('wwdg f1',()=>f1({peripherals:{WWDG:{enabled:true,prescaler:8,window:127,counter:127}},loop:'    HAL_Delay(30);\n    HAL_WWDG_Refresh(&hwwdg);'}));
 for(const [pr,nvicOn] of [[8,true],[1,true],[8,false]])
  add(`wwdg ewi ${pr} ${nvicOn}`,()=>halProject({peripherals:{WWDG:{enabled:true,prescaler:pr,window:127,counter:127,ewi:true}},nvic:nvicOn?{WWDG_IRQn:{enabled:true,priority:0}}:{},globals:'volatile uint32_t early;',init:boot,loop:'    HAL_Delay(100);\n    printf("early %d\\n", (int)early);',extra:EWI}),500);
 add('wwdg ewi no handler',()=>halProject({peripherals:{WWDG:{enabled:true,prescaler:8,window:127,counter:127,ewi:true}},nvic:{WWDG_IRQn:{enabled:true,priority:0}},globals:'volatile uint32_t early;',init:boot,loop:'    HAL_Delay(100);',extra:'void HAL_WWDG_EarlyWakeupCallback(WWDG_HandleTypeDef *h) { early++; HAL_WWDG_Refresh(h); }'}),300);
 add('both',()=>halProject({peripherals:{IWDG:{enabled:true,prescaler:32,reload:99},WWDG:{enabled:true,prescaler:8,window:127,counter:127}},init:boot,loop:'    HAL_IWDG_Refresh(&hiwdg);\n    HAL_Delay(40);'}));
 add('storm iwdg',()=>halProject({peripherals:{IWDG:{enabled:true,prescaler:4,reload:0}},loop:'    HAL_Delay(10);'}),60);
 add('storm wwdg',()=>halProject({peripherals:{WWDG:{enabled:true,prescaler:1,window:64,counter:64}},loop:'    HAL_Delay(10);'}),60);
 add('reset flags cleared',()=>raw(ON,`  __HAL_RCC_CLEAR_RESET_FLAGS();\n${boot}\n${iwdg('IWDG_PRESCALER_4',99)}`),120);
 add('msp and clock',()=>raw(ON,`  __HAL_RCC_WWDG_CLK_ENABLE();\n${wwdg('WWDG_PRESCALER_8',127,127,'WWDG_EWI_DISABLE')}\n  HAL_WWDG_MspInit(&hwwdg);`,'void HAL_WWDG_MspInit(WWDG_HandleTypeDef *h) { printf("msp\\n"); }'),300);
 const bad=(id,peripherals,body)=>add('bad '+id,()=>raw(peripherals,body),20);
 bad('refresh before init',ON,`${IW}\n  HAL_IWDG_Refresh(&hiwdg);`);bad('wwdg refresh before init',ON,`${WW}\n  HAL_WWDG_Refresh(&hwwdg);`);
 bad('iwdg off',{},iwdg('IWDG_PRESCALER_4',4095));bad('wwdg off',{},wwdg('WWDG_PRESCALER_1',80,127,'WWDG_EWI_DISABLE'));
 bad('iwdg clock',ON,'  __HAL_RCC_IWDG_CLK_ENABLE();');bad('iwdg prescaler',ON,iwdg(7,10));bad('iwdg reload',ON,iwdg('IWDG_PRESCALER_4',4096));bad('iwdg reload fraction',ON,iwdg('IWDG_PRESCALER_4','1.5'));
 bad('wwdg prescaler',ON,wwdg(3,80,127,0));bad('wwdg window',ON,wwdg(0,63,127,0));bad('wwdg counter',ON,wwdg(0,80,128,0));bad('wwdg ewi',ON,wwdg(0,80,127,1));
 bad('wrong handle',ON,'  HAL_IWDG_Init((IWDG_HandleTypeDef *)&hwwdg);');bad('wrong instance',ON,`  hiwdg.Instance = WWDG;\n  HAL_IWDG_Init(&hiwdg);`);
 bad('flag range',ON,'  int x = __HAL_RCC_GET_FLAG(5);');bad('unsupported',ON,`${IW}\n  HAL_IWDG_DeInit(&hiwdg);`);bad('irq handler',ON,`${WW}\n  HAL_WWDG_IRQHandler(&hwwdg);`);
 bad('refresh counter',ON,`${wwdg('WWDG_PRESCALER_8',127,127,0)}\n  hwwdg.Init.Counter = 200;\n  HAL_Delay(1);\n  HAL_WWDG_Refresh(&hwwdg);`);
 bad('reinit',ON,`${iwdg('IWDG_PRESCALER_4',99)}\n${iwdg('IWDG_PRESCALER_8',199)}\n${wwdg('WWDG_PRESCALER_8',127,127,0)}\n${wwdg('WWDG_PRESCALER_4',127,120,0)}`);
 return list;
}
export function wdgTrace(make,ms){
 let r,error=null;const marks=[];
 try{r=run(make());for(let t=1;t<=ms;t++){advance(r.s,t,1);if(t%20===0)marks.push([r.output.length,r.warnings.length,r.s.runtime.resetCount??0,r.s.runtime.steps]);}}
 catch(e){error=String(e?.message??e);}
 return {error,output:r?.output??null,warnings:r?.warnings??null,resets:r?.s.runtime.resetCount??0,marks,early:r?.s.runtime.vars.early??null};
}
if(process.argv[2]&&/wdg-trace.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of wdgPrograms())traces[id]=wdgTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript watchdog adapter (src/hal-wdg.js of 1.63.66).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+t.resets,0),'restarts,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
