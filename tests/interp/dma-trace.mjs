// DMA programs on the built-in interpreter and what a run of each looks like (what is printed and warned, the pins and
// the step count every 5 ms, the error it stops with). Recorded with the JavaScript DMA adapter before its transfer
// engine moved to Rust (tests/fixtures/moved-interp/dma-traces-*.json) and compared by tests/interp/dma-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/dma-trace.mjs tests/fixtures/moved-interp/dma-traces-<version>.json
import fs from 'node:fs';
import {halProject,run,advance,pin} from './helpers.js';

const HEAD=`#include "main.h"
#include <stdio.h>
DMA_HandleTypeDef hd;
uint8_t src[16];
uint8_t dst[16];
uint32_t wide[4];
uint16_t mid[8];
volatile uint32_t done, half, aborts;
void cplt(DMA_HandleTypeDef *h) { (void)h; done++; }
void halfcb(DMA_HandleTypeDef *h) { (void)h; half++; }
void abortcb(DMA_HandleTypeDef *h) { (void)h; aborts++; }
`;
const SHOW='    printf("st=%d err=%d cnt=%d done=%lu half=%lu ab=%lu dst=%d,%d,%d wide=%lx mid=%x\\n", (int)HAL_DMA_GetState(&hd), (int)HAL_DMA_GetError(&hd), (int)__HAL_DMA_GET_COUNTER(&hd), done, half, aborts, dst[0], dst[7], dst[15], (unsigned long)wide[0], mid[1]);\n';
const init=({stream='DMA2_Stream0',channel='DMA_CHANNEL_0',dir='DMA_MEMORY_TO_MEMORY',pinc='DMA_PINC_ENABLE',minc='DMA_MINC_ENABLE',pa='DMA_PDATAALIGN_BYTE',ma='DMA_MDATAALIGN_BYTE',mode='DMA_NORMAL'}={})=>
 `  hd.Instance = ${stream};\n  hd.Init.Channel = ${channel};\n  hd.Init.Direction = ${dir};\n  hd.Init.PeriphInc = ${pinc};\n  hd.Init.MemInc = ${minc};\n  hd.Init.PeriphDataAlignment = ${pa};\n  hd.Init.MemDataAlignment = ${ma};\n  hd.Init.Mode = ${mode};\n  hd.Init.Priority = DMA_PRIORITY_LOW;\n  hd.Init.FIFOMode = DMA_FIFOMODE_DISABLE;\n  printf("init %d\\n", (int)HAL_DMA_Init(&hd));\n`;
const REG='  HAL_DMA_RegisterCallback(&hd, HAL_DMA_XFER_CPLT_CB_ID, cplt);\n  HAL_DMA_RegisterCallback(&hd, HAL_DMA_XFER_HALFCPLT_CB_ID, halfcb);\n  HAL_DMA_RegisterCallback(&hd, HAL_DMA_XFER_ABORT_CB_ID, abortcb);\n';
const prog=(body,{options,extra='',nvic=true,irq='DMA2_Stream0_IRQn'}={})=>()=>halProject({nvic:nvic?{[irq]:{enabled:true,priority:1}}:{},
 code:`${HEAD}${extra}\nint main(void) {\n  HAL_Init();\n  __HAL_RCC_DMA2_CLK_ENABLE();\n${nvic?`  HAL_NVIC_SetPriority(${irq}, 1, 0);\n  HAL_NVIC_EnableIRQ(${irq});\n`:''}  for (int i = 0; i < 16; i++) src[i] = i + 1;\n${init(options)}${body}\n  while (1) {\n${SHOW}    HAL_Delay(5);\n  }\n}\n`});
const START='  printf("start %d\\n", (int)HAL_DMA_Start(&hd, (uint32_t)src, (uint32_t)dst, 16));\n',START_IT='  printf("start %d\\n", (int)HAL_DMA_Start_IT(&hd, (uint32_t)src, (uint32_t)dst, 16));\n';
const uart=(mode,init,extra='',more={})=>()=>halProject({pins:{PA2:pin('USART2_TX'),PA3:pin('USART2_RX')},peripherals:{USART2:{enabled:true,baud:115200}},nvic:{USART2_IRQn:{enabled:true,priority:1}},
 dma:{USART2_RX:{mode},USART2_TX:{}},globals:"uint8_t rx[8];\nuint8_t tx[8]={'a','b','c','d','e','f','g','h'};\nvolatile uint32_t txdone, txhalf;",init,loop:'    printf("tx %lu %lu cnt=%d\\n", txdone, txhalf, (int)__HAL_DMA_GET_COUNTER(&hdma_usart2_tx));\n    HAL_Delay(1);',
 extra:'void HAL_UART_TxCpltCallback(UART_HandleTypeDef *h) { (void)h; txdone++; }\nvoid HAL_UART_TxHalfCpltCallback(UART_HandleTypeDef *h) { (void)h; txhalf++; }\n'+extra,...more});
/** [[id, () => project, ms]] */
export function dmaPrograms(){
 const list=[];const add=(id,make,ms=40)=>list.push([id,make,ms]);
 add('start, poll full',prog(START+'  printf("poll %d\\n", (int)HAL_DMA_PollForTransfer(&hd, HAL_DMA_FULL_TRANSFER, 100));\n'));
 add('start, poll half',prog(START+'  printf("poll %d\\n", (int)HAL_DMA_PollForTransfer(&hd, HAL_DMA_HALF_TRANSFER, 100));\n  printf("cnt %d\\n", (int)__HAL_DMA_GET_COUNTER(&hd));\n'));
 add('start, no poll',prog(START));add('poll without transfer',prog('  printf("poll %d\\n", (int)HAL_DMA_PollForTransfer(&hd, HAL_DMA_FULL_TRANSFER, 10));\n'));
 add('poll forever',prog(START+'  printf("poll %d\\n", (int)HAL_DMA_PollForTransfer(&hd, HAL_DMA_FULL_TRANSFER, 0xFFFFFFFF));\n'));
 add('start it, callbacks',prog(REG+START_IT));add('start it, handler',prog(REG+START_IT,{extra:'void DMA2_Stream0_IRQHandler(void) { HAL_DMA_IRQHandler(&hd); }'}));
 add('start it, nvic off',prog(REG+START_IT,{nvic:false}));add('start it, no callbacks',prog(START_IT));
 add('start it, half off',prog(REG+'  __HAL_DMA_DISABLE_IT(&hd, DMA_IT_HT);\n'+START_IT));add('start it, tc off then on',prog(REG+START_IT+'  __HAL_DMA_DISABLE_IT(&hd, DMA_IT_TC);\n  __HAL_DMA_ENABLE_IT(&hd, DMA_IT_TC);\n'));
 add('unregister one',prog(REG+'  HAL_DMA_UnRegisterCallback(&hd, HAL_DMA_XFER_HALFCPLT_CB_ID);\n'+START_IT));add('unregister all',prog(REG+'  HAL_DMA_UnRegisterCallback(&hd, HAL_DMA_XFER_ALL_CB_ID);\n'+START_IT));
 add('start twice',prog(START+START));add('abort',prog(START+'  printf("abort %d %d\\n", (int)HAL_DMA_Abort(&hd), (int)HAL_DMA_Abort(&hd));\n'));
 add('abort it',prog(REG+START_IT+'  printf("abort %d %d\\n", (int)HAL_DMA_Abort_IT(&hd), (int)HAL_DMA_Abort_IT(&hd));\n'));add('disable',prog(START+'  __HAL_DMA_DISABLE(&hd);\n  __HAL_DMA_ENABLE(&hd);\n'));
 add('deinit, start',prog('  HAL_DMA_DeInit(&hd);\n  printf("state %d\\n", (int)HAL_DMA_GetState(&hd));\n'+init()+START));add('second transfer',prog(START+'  HAL_Delay(2);\n'+START));
 add('reinit while busy',prog(START+'  printf("init %d\\n", (int)HAL_DMA_Init(&hd));\n'));
 add('bytes to words',prog('  printf("start %d\\n", (int)HAL_DMA_Start(&hd, (uint32_t)src, (uint32_t)wide, 4));\n',{options:{ma:'DMA_MDATAALIGN_WORD'}}));
 add('words to bytes',prog('  wide[0] = 0x11223344; wide[1] = 0xAABBCCDD;\n  printf("start %d\\n", (int)HAL_DMA_Start(&hd, (uint32_t)wide, (uint32_t)dst, 2));\n',{options:{pa:'DMA_PDATAALIGN_WORD'}}));
 add('halfwords',prog('  mid[0] = 0x1234; mid[1] = 0xABCD;\n  printf("start %d\\n", (int)HAL_DMA_Start(&hd, (uint32_t)mid, (uint32_t)wide, 2));\n',{options:{pa:'DMA_PDATAALIGN_HALFWORD',ma:'DMA_MDATAALIGN_WORD'}}));
 add('no increment',prog(START,{options:{pinc:'DMA_PINC_DISABLE'}}));add('no memory increment',prog(START,{options:{minc:'DMA_MINC_DISABLE'}}));
 add('other stream',prog(REG+START_IT,{options:{stream:'DMA2_Stream3'},irq:'DMA2_Stream3_IRQn'}));
 add('uart tx normal',uart('normal','  HAL_UART_Transmit_DMA(&huart2, tx, 8);'),8);add('uart tx twice',uart('normal','  printf("%d %d\\n", (int)HAL_UART_Transmit_DMA(&huart2, tx, 8), (int)HAL_UART_Transmit_DMA(&huart2, tx, 8));'),8);
 add('uart tx, stop',uart('normal','  HAL_UART_Transmit_DMA(&huart2, tx, 8);\n  HAL_UART_DMAStop(&huart2);'),8);add('uart tx, pause, resume',uart('normal','  HAL_UART_Transmit_DMA(&huart2, tx, 8);\n  HAL_UART_DMAPause(&huart2);\n  HAL_Delay(2);\n  HAL_UART_DMAResume(&huart2);'),10);
 add('uart rx armed',uart('circular','  HAL_UART_Receive_DMA(&huart2, rx, 8);\n  printf("cnt %d\\n", (int)__HAL_DMA_GET_COUNTER(&hdma_usart2_rx));'),8);
 // Long enough for the time of an item to show in HAL_GetTick, and stopped in the middle.
 add('long transfer',prog('  uint32_t t = HAL_GetTick();\n  printf("start %d\\n", (int)HAL_DMA_Start(&hd, (uint32_t)bigsrc, (uint32_t)bigdst, 60000));\n  HAL_Delay(1);\n  printf("cnt %d\\n", (int)__HAL_DMA_GET_COUNTER(&hd));\n  printf("poll %d\\n", (int)HAL_DMA_PollForTransfer(&hd, HAL_DMA_FULL_TRANSFER, 100));\n  printf("ms %lu\\n", HAL_GetTick() - t);\n',{extra:'uint8_t bigsrc[60000];\nuint8_t bigdst[60000];\n'}));
 add('long transfer, poll timeout',prog('  HAL_DMA_Start(&hd, (uint32_t)bigsrc, (uint32_t)bigdst, 60000);\n  printf("poll %d\\n", (int)HAL_DMA_PollForTransfer(&hd, HAL_DMA_FULL_TRANSFER, 1));\n  printf("err %d cnt %d\\n", (int)HAL_DMA_GetError(&hd), (int)__HAL_DMA_GET_COUNTER(&hd));\n',{extra:'uint8_t bigsrc[60000];\nuint8_t bigdst[60000];\n'}));
 add('uart tx, pause in the middle',uart('normal','  HAL_UART_Transmit_DMA(&huart2, longtx, 80);\n  HAL_Delay(3);\n  HAL_UART_DMAPause(&huart2);\n  printf("cnt %d\\n", (int)__HAL_DMA_GET_COUNTER(&hdma_usart2_tx));\n  HAL_Delay(4);\n  printf("cnt %d\\n", (int)__HAL_DMA_GET_COUNTER(&hdma_usart2_tx));\n  HAL_UART_DMAResume(&huart2);','',{globals:"uint8_t rx[8];\nuint8_t longtx[80]={'p','q','r'};\nvolatile uint32_t txdone, txhalf;"}),20);
 const bad=(id,make)=>add('bad '+id,make,20);
 bad('stream name',prog('',{options:{stream:'TIM2'}}));bad('channel',prog('',{options:{channel:'5'}}));bad('direction',prog('',{options:{dir:'0x20'}}));
 bad('memory to memory on DMA1',prog('',{options:{stream:'DMA1_Stream0'},irq:'DMA1_Stream0_IRQn'}));bad('circular memory to memory',prog('',{options:{mode:'DMA_CIRCULAR'}}));
 bad('alignment',prog('',{options:{pa:'0x1800'}}));bad('mode',prog('',{options:{mode:'0x20'}}));bad('wrong handle',prog('  HAL_DMA_Start((DMA_HandleTypeDef *)src, 0, 0, 1);\n'));
 bad('not initialized',prog('  HAL_DMA_DeInit(&hd);\n'+START));bad('length 0',prog('  HAL_DMA_Start(&hd, (uint32_t)src, (uint32_t)dst, 0);\n'));bad('source too small',prog('  HAL_DMA_Start(&hd, (uint32_t)src, (uint32_t)dst, 17);\n'));
 bad('target too small',prog('  HAL_DMA_Start(&hd, (uint32_t)src, (uint32_t)wide, 16);\n',{options:{ma:'DMA_MDATAALIGN_WORD'}}));bad('wrong direction',prog(START,{options:{dir:'DMA_PERIPH_TO_MEMORY'}}));
 bad('register a number',prog('  HAL_DMA_RegisterCallback(&hd, HAL_DMA_XFER_CPLT_CB_ID, 5);\n'));bad('callback id',prog('  HAL_DMA_RegisterCallback(&hd, 9, cplt);\n'));bad('unregister id',prog('  HAL_DMA_UnRegisterCallback(&hd, 7);\n'));
 bad('poll circular',uart('circular','  HAL_UART_Receive_DMA(&huart2, rx, 8);\n  HAL_DMA_PollForTransfer(&hdma_usart2_rx, HAL_DMA_FULL_TRANSFER, 5);'));
 bad('uart length',uart('normal','  HAL_UART_Transmit_DMA(&huart2, tx, 0);'));bad('uart buffer',uart('normal','  HAL_UART_Transmit_DMA(&huart2, tx, 9);'));
 return list;
}
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
/** A run in 1 ms steps: the output, the warnings, the error, and a mark every 5 ms (lines so far, the pins and the steps). */
export function dmaTrace(make,ms){
 let r,error=null,hash=2166136261;const marks=[];
 try{r=run(make());for(let t=1;t<=ms;t++){advance(r.s,t,1);hash=mix(hash,JSON.stringify(r.s.runtime.gpio)+'|'+r.s.runtime.steps+'|'+(r.s.buses.vcpOutput??''));if(t%5===0)marks.push([r.output.length,r.warnings.length,hash]);}}
 catch(e){error=String(e?.message??e);}
 return {error,output:r?.output??null,warnings:r?.warnings??null,marks,sent:r?.s.buses.vcpOutput??null};
}
if(process.argv[2]&&/dma-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of dmaPrograms())traces[id]=dmaTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript DMA adapter (src/hal-dma.js of 1.63.69).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
