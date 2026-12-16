// DAC programs on the built-in interpreter and what a run of each looks like (the trace of dma-trace.mjs: what is printed
// and warned, the pins and the step count every millisecond, the error it stops with). Recorded with the JavaScript DAC
// adapter before it moved to Rust (tests/fixtures/moved-interp/dac-traces-*.json), compared by dac-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/dac-trace.mjs tests/fixtures/moved-interp/dac-traces-<version>.json
import fs from 'node:fs';
import {halProject,pin} from './helpers.js';
import {dmaTrace} from './dma-trace.mjs';

const TIM={prescaler:15999,period:1,trgo:'UPDATE'};
const CALLBACKS='void HAL_DAC_ConvHalfCpltCallbackCh1(DAC_HandleTypeDef *h) { (void)h; half1++; }\nvoid HAL_DAC_ConvCpltCallbackCh1(DAC_HandleTypeDef *h) { (void)h; full1++; }\nvoid HAL_DACEx_ConvHalfCpltCallbackCh2(DAC_HandleTypeDef *h) { (void)h; half2++; }\nvoid HAL_DACEx_ConvCpltCallbackCh2(DAC_HandleTypeDef *h) { (void)h; full2++; }';
const SHOW='    printf("st=%d v=%lu,%lu cb=%lu,%lu,%lu,%lu\\n", (int)HAL_DAC_GetState(&hdac), HAL_DAC_GetValue(&hdac, DAC_CHANNEL_1), HAL_DAC_GetValue(&hdac, DAC_CHANNEL_2), half1, full1, half2, full2);\n    HAL_Delay(1);';
const FIELD=SHOW.replace('HAL_DAC_GetState(&hdac)','hdac.State');
/** A project with both outputs; `out1`/`out2` are the Pinout settings of the channels, `tims` the timers. */
const dac=(init,{out1={},out2={},tims={},mode,loop=FIELD}={})=>()=>halProject({pins:{PA4:pin('DAC_OUT1'),PA5:pin('DAC_OUT2')},
 peripherals:{DAC:{enabled:true,channels:{OUT1:out1,OUT2:out2}},...Object.fromEntries(Object.entries(tims).map(([id,t])=>[id,{enabled:true,...TIM,...t}]))},
 ...(mode?{dma:{DAC1:{stream:'DMA1_Stream5',channel:7,mode,priority:'low'},DAC2:{stream:'DMA1_Stream6',channel:7,mode,priority:'low'}},nvic:{DMA1_Stream5_IRQn:{enabled:true,priority:0},DMA1_Stream6_IRQn:{enabled:true,priority:0}}}:{}),
 globals:'const uint16_t table[4] = {0, 1365, 2730, 4095};\nconst uint8_t bytes[4] = {0, 85, 170, 255};\nconst uint16_t left[3] = {0x1230, 0xABC0, 0xFFF0};\nvolatile uint32_t half1, full1, half2, full2;\nDAC_ChannelConfTypeDef again;',init,loop,extra:CALLBACKS});
const T6={trigger:'T6_TRGO'},T7={trigger:'T7_TRGO'},GO='  HAL_TIM_Base_Start(&htim6);',GO7='  HAL_TIM_Base_Start(&htim7);';
/** [[id, () => project, ms]] */
export function dacPrograms(){
 const list=[];const add=(id,make,ms=30)=>list.push([id,make,ms]);
 const S1='  HAL_DAC_Start(&hdac, DAC_CHANNEL_1);\n',S2='  HAL_DAC_Start(&hdac, DAC_CHANNEL_2);\n',set=(ch,align,v)=>`  HAL_DAC_SetValue(&hdac, DAC_CHANNEL_${ch}, ${align}, ${v});\n`;
 add('set value',dac(S1+set(1,'DAC_ALIGN_12B_R',1241)));add('set before start',dac(set(1,'DAC_ALIGN_12B_R',3000)+S1));add('set without start',dac(set(1,'DAC_ALIGN_12B_R',3000)));
 add('left aligned',dac(S1+set(1,'DAC_ALIGN_12B_L','0x8010')));add('eight bits',dac(S1+set(1,'DAC_ALIGN_8B_R',200)));add('over the range',dac(S1+set(1,'DAC_ALIGN_12B_R',5000)+S2+set(2,'DAC_ALIGN_8B_R',300)));
 add('both channels',dac(S1+S2+set(1,'DAC_ALIGN_12B_R',100)+set(2,'DAC_ALIGN_12B_R',4000)));add('start twice',dac('  printf("%d %d\\n", (int)HAL_DAC_Start(&hdac, DAC_CHANNEL_1), (int)HAL_DAC_Start(&hdac, DAC_CHANNEL_1));'));
 add('stop',dac(S1+set(1,'DAC_ALIGN_12B_R',2000)+'  HAL_Delay(3);\n  HAL_DAC_Stop(&hdac, DAC_CHANNEL_1);\n  HAL_Delay(3);\n'+S1));
 add('ramp in the loop',dac(S1,{loop:'    static uint32_t v;\n    HAL_DAC_SetValue(&hdac, DAC_CHANNEL_1, DAC_ALIGN_12B_R, v);\n    v = (v + 400) % 4096;\n'+FIELD}));
 add('software trigger',dac(set(1,'DAC_ALIGN_12B_R',1500)+S1+set(1,'DAC_ALIGN_12B_R',2500),{out1:{trigger:'SOFTWARE'}}));
 add('timer trigger',dac(S1+GO,{out1:T6,tims:{TIM6:{}},loop:'    static uint32_t v;\n    HAL_DAC_SetValue(&hdac, DAC_CHANNEL_1, DAC_ALIGN_12B_R, v += 50);\n'+FIELD}));
 add('timer started late',dac(S1+set(1,'DAC_ALIGN_12B_R',900)+'  HAL_Delay(5);\n'+GO,{out1:T6,tims:{TIM6:{}}}));add('timer never started',dac(S1+set(1,'DAC_ALIGN_12B_R',900),{out1:T6,tims:{TIM6:{}}}));
 add('timer stopped and started',dac(S1+GO+'\n'+set(1,'DAC_ALIGN_12B_R',700)+'  HAL_Delay(6);\n  HAL_TIM_Base_Stop(&htim6);\n'+set(1,'DAC_ALIGN_12B_R',1700)+'  HAL_Delay(6);\n'+GO,{out1:T6,tims:{TIM6:{}}}));
 for(const amplitude of [0,3,11])add('triangle '+amplitude,dac(S2+set(2,'DAC_ALIGN_12B_R',100)+GO7,{out2:{...T7,wave:'TRIANGLE',amplitude},tims:{TIM7:{}}}),80);
 add('triangle over the top',dac(S2+set(2,'DAC_ALIGN_12B_R',4090)+GO7,{out2:{...T7,wave:'TRIANGLE',amplitude:4},tims:{TIM7:{}}}),80);
 for(const amplitude of [0,5,11])add('noise '+amplitude,dac(S1+set(1,'DAC_ALIGN_12B_R',500)+GO,{out1:{...T6,wave:'NOISE',amplitude},tims:{TIM6:{}}}),80);
 add('wave on software trigger',dac(set(1,'DAC_ALIGN_12B_R',500)+S1+'  HAL_DAC_Stop(&hdac, DAC_CHANNEL_1);\n'+S1,{out1:{trigger:'SOFTWARE',wave:'NOISE',amplitude:6}}));
 const D=(ch,buf,n,align)=>`  printf("dma %d\\n", (int)HAL_DAC_Start_DMA(&hdac, DAC_CHANNEL_${ch}, (uint32_t *)${buf}, ${n}, ${align}));\n`;
 add('dma circular',dac(D(1,'table',4,'DAC_ALIGN_12B_R')+GO,{out1:T6,tims:{TIM6:{}},mode:'circular'}),60);add('dma normal',dac(D(1,'table',4,'DAC_ALIGN_12B_R')+GO,{out1:T6,tims:{TIM6:{}},mode:'normal'}),40);
 add('dma channel 2',dac(D(2,'table',4,'DAC_ALIGN_12B_R')+GO7,{out2:T7,tims:{TIM7:{}},mode:'circular'}),60);add('dma left aligned',dac(D(1,'left',3,'DAC_ALIGN_12B_L')+GO,{out1:T6,tims:{TIM6:{}},mode:'circular'}),40);
 add('dma with noise',dac(D(1,'table',4,'DAC_ALIGN_12B_R')+GO,{out1:{...T6,wave:'NOISE',amplitude:4},tims:{TIM6:{}},mode:'circular'}),60);
 add('dma normal, again',dac(D(1,'table',4,'DAC_ALIGN_12B_R')+GO+'\n  HAL_Delay(15);\n  HAL_DAC_Stop_DMA(&hdac, DAC_CHANNEL_1);\n'+D(1,'table',3,'DAC_ALIGN_12B_R'),{out1:T6,tims:{TIM6:{}},mode:'normal'}),50);
 add('dma stopped in the middle',dac(D(1,'table',4,'DAC_ALIGN_12B_R')+GO+'\n  HAL_Delay(9);\n  HAL_DAC_Stop_DMA(&hdac, DAC_CHANNEL_1);',{out1:T6,tims:{TIM6:{}},mode:'circular'}),40);
 add('dma, timer late',dac(D(1,'table',4,'DAC_ALIGN_12B_R')+'  HAL_Delay(7);\n'+GO,{out1:T6,tims:{TIM6:{}},mode:'circular'}),50);
 add('dma on both',dac(D(1,'table',4,'DAC_ALIGN_12B_R')+D(2,'table',3,'DAC_ALIGN_12B_R')+GO+'\n'+GO7,{out1:T6,out2:T7,tims:{TIM6:{},TIM7:{period:2}},mode:'circular'}),60);
 const CFG=(trigger,ch='DAC_CHANNEL_1')=>`  again.DAC_Trigger = ${trigger};\n  again.DAC_OutputBuffer = DAC_OUTPUTBUFFER_ENABLE;\n  printf("cfg %d\\n", (int)HAL_DAC_ConfigChannel(&hdac, &again, ${ch}));\n`;
 add('configured again',dac(CFG('DAC_TRIGGER_SOFTWARE')+set(1,'DAC_ALIGN_12B_R',800)+S1));add('irq handler',dac('  HAL_DAC_IRQHandler(&hdac);\n'+S1));
 const bad=(id,init,more)=>add('bad '+id,dac(init,more),20);
 bad('channel','  HAL_DAC_Start(&hdac, 5);');bad('get channel','  HAL_DAC_GetValue(&hdac, 1);');bad('alignment',S1+set(1,'12',5));bad('handle','  HAL_DAC_Start((DAC_HandleTypeDef *)&again, DAC_CHANNEL_1);');
 bad('configure while running',S1+CFG('DAC_TRIGGER_NONE'));bad('trigger value',CFG('0x99'));bad('trigger T8',CFG('DAC_TRIGGER_T8_TRGO'));bad('trigger EXTI',CFG('DAC_TRIGGER_EXT_IT9'));
 bad('wave amplitude','  HAL_DACEx_TriangleWaveGenerate(&hdac, DAC_CHANNEL_1, 0x55);',{out1:{trigger:'SOFTWARE'}});bad('wave without trigger','  HAL_DACEx_NoiseWaveGenerate(&hdac, DAC_CHANNEL_1, DAC_LFSRUNMASK_BITS3_0);');
 bad('dma without trigger',D(1,'table',4,'DAC_ALIGN_12B_R'),{mode:'circular'});bad('dma without link',D(1,'table',4,'DAC_ALIGN_12B_R'),{out1:T6,tims:{TIM6:{}}});
 bad('dma length',D(1,'table',0,'DAC_ALIGN_12B_R'),{out1:T6,tims:{TIM6:{}},mode:'circular'});bad('dma buffer',D(1,'table',5,'DAC_ALIGN_12B_R'),{out1:T6,tims:{TIM6:{}},mode:'circular'});
 bad('dma alignment',D(1,'table',4,'3')+GO,{out1:T6,tims:{TIM6:{}},mode:'circular'});bad('timer without trgo',S1+GO,{out1:T6,tims:{TIM6:{trgo:undefined}}});bad('too fast',S1+GO,{out1:T6,tims:{TIM6:{prescaler:0,period:99}}});
 bad('no such function','',{loop:SHOW});bad('unknown call','  HAL_DACEx_DualSetValue(&hdac, DAC_ALIGN_12B_R, 1, 2);');
 return list;
}
if(process.argv[2]&&/dac-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of dacPrograms())traces[id]=dmaTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript DAC adapter (src/hal-dac.js of 1.63.70).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
