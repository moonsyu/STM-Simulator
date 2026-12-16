// DCMI (camera capture) programs on the built-in interpreter and what a run of each looks like: what is printed and
// warned, the frame buffer and the step count every 10 ms, the error it stops with. Recorded with the JavaScript adapter
// before it moved to Rust (tests/fixtures/moved-interp/dcmi-traces-*.json), compared by dcmi-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/dcmi-trace.mjs tests/fixtures/moved-interp/dcmi-traces-<version>.json
import fs from 'node:fs';
import {run,advance} from './helpers.js';
import {halExample} from '../../src/hal-examples.js';

const START=/HAL_DCMI_Start_DMA\(&hdcmi, DCMI_MODE_SNAPSHOT, \(uint32_t\)frame, 9600\);/;
const CALLBACKS='\nvolatile uint32_t lines = 0, vsyncs = 0, errors = 0;\nvoid HAL_DCMI_LineEventCallback(DCMI_HandleTypeDef *h) { (void)h; lines++; }\nvoid HAL_DCMI_VsyncEventCallback(DCMI_HandleTypeDef *h) { (void)h; vsyncs++; }\nvoid HAL_DCMI_ErrorCallback(DCMI_HandleTypeDef *h) { errors++; printf("error %lu\\n", HAL_DCMI_GetError(h)); }\n';
const SHOW='    printf("st=%d err=%d dma=%d f=%lu l=%lu v=%lu e=%lu cnt=%d\\n", (int)HAL_DCMI_GetState(&hdcmi), (int)HAL_DCMI_GetError(&hdcmi), (int)HAL_DMA_GetState(hdcmi.DMA_Handle), frames, lines, vsyncs, errors, (int)__HAL_DMA_GET_COUNTER(hdcmi.DMA_Handle));\n    HAL_Delay(20);\n';
/** The camera example with its loop replaced by a status line; `start` in place of the capture's start. */
const camera=(start,{change=c=>c,pattern}={})=>()=>{
 const p=halExample('camera_tft');if(!START.test(p.code))throw new Error('the example starts its capture another way');
 p.code=change(p.code.replace(START,()=>start).replace(/\/\* USER CODE BEGIN 3 \*\/[\s\S]*?\/\* USER CODE END 3 \*\//,()=>`/* USER CODE BEGIN 3 */\n${SHOW}    /* USER CODE END 3 */`).replace('int main(void) {',()=>'extern volatile uint32_t lines, vsyncs, errors;\nint main(void) {'))+CALLBACKS;
 p.code=p.code.replace(CALLBACKS,'').replace('extern volatile uint32_t lines, vsyncs, errors;\n',()=>CALLBACKS.trimStart());
 if(pattern)p.components.find(c=>c.id==='cam').pattern=pattern;return p;
};
const go=(mode='SNAPSHOT',words=9600)=>`HAL_DCMI_Start_DMA(&hdcmi, DCMI_MODE_${mode}, (uint32_t)frame, ${words});`,IT=mask=>`__HAL_DCMI_ENABLE_IT(&hdcmi, ${mask});\n  `;
/** [[id, () => project, ms]] */
export function dcmiPrograms(){
 const list=[];const add=(id,make,ms=700)=>list.push([id,make,ms]);
 add('snapshot',camera(go()));add('snapshot, gradient',camera(go(),{pattern:'gradient'}));add('snapshot, short buffer',camera(go('SNAPSHOT',2400)));add('snapshot twice',camera(`${go()}\n  printf("again %d\\n", (int)HAL_DCMI_Start_DMA(&hdcmi, DCMI_MODE_SNAPSHOT, (uint32_t)frame, 9600));`));
 add('continuous',camera(go('CONTINUOUS'),{pattern:'ball'}),800);add('continuous, lines and vsync',camera(IT('DCMI_IT_VSYNC | DCMI_IT_LINE')+go('CONTINUOUS')),700);add('frame interrupt off',camera(go('CONTINUOUS')+'\n  __HAL_DCMI_DISABLE_IT(&hdcmi, DCMI_IT_FRAME);'));
 add('stop in the middle',camera(go()+'\n  HAL_Delay(90);\n  printf("stop %d\\n", (int)HAL_DCMI_Stop(&hdcmi));'));add('stop, start',camera(go('CONTINUOUS')+'\n  HAL_Delay(300);\n  HAL_DCMI_Stop(&hdcmi);\n  '+go()),900);
 add('suspend, resume',camera(go('CONTINUOUS')+'\n  printf("suspend %d\\n", (int)HAL_DCMI_Suspend(&hdcmi));\n  HAL_Delay(250);\n  printf("resume %d\\n", (int)HAL_DCMI_Resume(&hdcmi));'),900);add('nothing started',camera(''),400);
 add('no clock',camera(go(),{change:c=>c.replace('HAL_RCC_MCOConfig(RCC_MCO1, RCC_MCO1SOURCE_HSI, RCC_MCODIV_1);','')}),500);add('jpeg expected',camera(go(),{change:c=>c.replace('DCMI_JPEG_DISABLE','DCMI_JPEG_ENABLE')}));
 add('crop calls',camera('printf("%d %d\\n", (int)HAL_DCMI_ConfigCrop(&hdcmi, 0, 0, 10, 10), (int)HAL_DCMI_EnableCrop(&hdcmi));'),400);add('buffer smaller than asked',camera('HAL_DCMI_Start_DMA(&hdcmi, DCMI_MODE_SNAPSHOT, (uint32_t)frame, 20000);'));
 const bad=(id,start,more)=>add('bad '+id,camera(start,more),400);
 bad('mode','HAL_DCMI_Start_DMA(&hdcmi, 1, (uint32_t)frame, 9600);');bad('length',go('SNAPSHOT',0));bad('handle','HAL_DCMI_Stop((DCMI_HandleTypeDef *)frame);');bad('deinit','HAL_DCMI_DeInit(&hdcmi);\n  HAL_DCMI_Nothing(&hdcmi);');
 bad('synchro',go(),{change:c=>c.replace('DCMI_SYNCHRO_HARDWARE','DCMI_SYNCHRO_EMBEDDED')});bad('instance',go(),{change:c=>c.replace('hdcmi.Instance = DCMI;','hdcmi.Instance = 0;')});
 return list;
}
const mix=(hash,bytes)=>{for(const b of bytes){hash^=b&255;hash=Math.imul(hash,16777619)>>>0;hash^=(b>>>8)&0xffffff;hash=Math.imul(hash,16777619)>>>0;}return hash;};
export function dcmiTrace(make,ms){
 let r,error=null;const marks=[];
 try{r=run(make());for(let t=2;t<=ms;t+=2){advance(r.s,t,2);if(t%10===0){const f=r.s.runtime.vars.frame?.cells;marks.push([r.output.length,r.s.runtime.steps,t%50===0&&f?mix(2166136261,f.filter((_,i)=>i%7===0).map(c=>c.value)):0]);}}}
 catch(e){error=String(e?.message??e);}
 return {error,output:r?.output??null,warnings:r?.warnings??null,marks,last:r?.s.hal.camera.lastCaptured??null};
}
if(process.argv[2]&&/dcmi-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of dcmiPrograms())traces[id]=dcmiTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript DCMI adapter (src/hal-dcmi.js of 1.63.71).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
