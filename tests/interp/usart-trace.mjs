// Synchronous USART (HAL_USART) programs on the built-in interpreter and what a run of each looks like (the trace of
// dma-trace.mjs, and the edges of CK, TX and RX). Recorded with the JavaScript adapter before it moved to Rust
// (tests/fixtures/moved-interp/usart-traces-*.json), compared by usart-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/usart-trace.mjs tests/fixtures/moved-interp/usart-traces-<version>.json
import fs from 'node:fs';
import {halProject,run,advance,pin} from './helpers.js';
import {boardPin} from '../../src/pins.js';

const CALLBACKS=['Tx','Rx','TxRx','TxHalf','RxHalf'].map(k=>`void HAL_USART_${k}CpltCallback(USART_HandleTypeDef *h) { printf("${k} st=%d\\n", (int)h->State); }`).join('\n');
const LOOP='    printf("st=%d err=%d %u,%u,%u,%u\\n", (int)HAL_USART_GetState(&husart1), (int)HAL_USART_GetError(&husart1), b[0], b[1], b[2], b[3]);\n    HAL_Delay(1);';
const usart=(init,{port={},loopback=true,dma,nvic=true,loop=LOOP,raw}={})=>()=>{
 const p=halProject({pins:{PA9:pin('USART1_TX'),PA10:pin('USART1_RX'),PA8:pin('USART1_CK')},peripherals:{USART1:{enabled:true,baud:100000,mode:'synchronous',cpol:0,cpha:0,lastBit:1,...port}},
  wires:loopback?[{id:'loop',from:boardPin('PA9'),to:boardPin('PA10'),color:'#102030'}]:[],...(dma?{dma}:{}),nvic:nvic?{USART1_IRQn:{enabled:true,priority:0},...(dma?{DMA2_Stream2_IRQn:{enabled:true,priority:0},DMA2_Stream7_IRQn:{enabled:true,priority:0}}:{})}:{},
  globals:'uint8_t a[16] = {1, 0x82, 0x5A, 0xFF, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15};\nuint8_t b[16];',init,loop,extra:CALLBACKS});
 if(raw)p.code=raw(p.code);return p;
};
const DMA=mode=>({USART1_TX:{stream:'DMA2_Stream7',channel:4,mode},USART1_RX:{stream:'DMA2_Stream2',channel:4,mode}});
const CALL=(name,args)=>`  printf("${name} %d\\n", (int)HAL_USART_${name}(&husart1, ${args}));\n`;
/** [[id, () => project, ms]] */
export function usartPrograms(){
 const list=[];const add=(id,make,ms=12)=>list.push([id,make,ms]);
 const TX=CALL('Transmit','a, 4, 10'),RX=CALL('Receive','b, 4, 10'),BOTH=CALL('TransmitReceive','a, b, 4, 10');
 add('transmit',usart(TX));add('receive, loopback',usart(RX));add('receive, open',usart(RX,{loopback:false}));add('both, loopback',usart(BOTH));add('both, open',usart(BOTH,{loopback:false}));
 for(const cpol of [0,1])for(const cpha of [0,1])for(const lastBit of [0,1])add(`clock ${cpol}${cpha}${lastBit}`,usart(BOTH,{port:{cpol,cpha,lastBit}}));
 add('slow',usart(CALL('TransmitReceive','a, b, 2, 20'),{port:{baud:9600}}));add('timeout',usart(CALL('Transmit','a, 4, 2')+CALL('Transmit','a, 4, 0')+CALL('Transmit','a, 4, 0xFFFFFFFF'),{port:{baud:9600}}));add('no time',usart(CALL('Transmit','a, 4, 0')));
 add('it transmit',usart(CALL('Transmit_IT','a, 4')));add('it receive',usart(CALL('Receive_IT','b, 4')));add('it both',usart(CALL('TransmitReceive_IT','a, b, 4')));add('it twice',usart(CALL('Transmit_IT','a, 4')+CALL('Transmit_IT','a, 2')+TX));
 add('it abort',usart(CALL('TransmitReceive_IT','a, b, 16')+'  HAL_Delay(1);\n  printf("abort %d\\n", (int)HAL_USART_Abort(&husart1));'));add('it, line off',usart(CALL('Transmit_IT','a, 4'),{nvic:false}));
 add('it chained',usart(CALL('Transmit_IT','a, 2')+'  HAL_Delay(2);\n'+CALL('Receive_IT','b, 2')+'  HAL_Delay(2);\n'+BOTH));
 for(const mode of ['normal','circular']){const dma=DMA(mode);add('dma transmit '+mode,usart(CALL('Transmit_DMA','a, 8'),{dma}));add('dma receive '+mode,usart(CALL('Receive_DMA','b, 8'),{dma}));add('dma both '+mode,usart(CALL('TransmitReceive_DMA','a, b, 8'),{dma}));}
 add('dma abort',usart(CALL('Transmit_DMA','a, 16')+'  HAL_Delay(1);\n  printf("abort %d\\n", (int)HAL_USART_Abort(&husart1));\n'+TX,{dma:DMA('normal')}));add('dma twice',usart(CALL('Transmit_DMA','a, 8')+CALL('Transmit_DMA','a, 8'),{dma:DMA('normal')}));
 add('init again',usart(TX+'  printf("init %d\\n", (int)HAL_USART_Init(&husart1));\n'+TX));add('settings not of the Pinout',usart(TX,{raw:c=>c.replace('USART_POLARITY_LOW','USART_POLARITY_HIGH')}));
 const bad=(id,init,more)=>add('bad '+id,usart(init,more),6);
 bad('deinit','  HAL_USART_DeInit(&husart1);\n'+TX);bad('handle','  HAL_USART_Transmit((USART_HandleTypeDef *)a, a, 1, 1);');bad('length 0',CALL('Transmit','a, 0, 10'));bad('timeout value',CALL('Transmit','a, 1, -1'));
 bad('buffer',CALL('Transmit','a, 17, 10'));bad('receive buffer',CALL('Receive','b, 17, 10'));bad('it length',CALL('Transmit_IT','a, 0'));bad('it buffer',CALL('TransmitReceive_IT','a, b, 17'));bad('dma without link',CALL('Transmit_DMA','a, 4'));
 bad('baud',TX,{raw:c=>c.replace('BaudRate = 100000','BaudRate = 9600')});bad('nine bits',TX,{raw:c=>c.replace('USART_WORDLENGTH_8B','USART_WORDLENGTH_9B')});bad('mode',TX,{raw:c=>c.replace('USART_MODE_TX_RX','1')});bad('unknown call','  HAL_USART_DMAPause(&husart1);');
 return list;
}
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
export function usartTrace(make,ms){
 let r,error=null,hash=2166136261;const marks=[];
 try{r=run(make());for(let t=1;t<=ms;t++){advance(r.s,t,1);hash=mix(hash,JSON.stringify(r.s.runtime.gpio)+'|'+r.s.runtime.steps);if(t%3===0)marks.push([r.output.length,r.warnings.length,hash]);}}
 catch(e){error=String(e?.message??e);}
 const edges={};if(r)for(const line of ['CK','TX','RX']){const e=r.s.signals.samples('USART1.SYNC.'+line,0,1e6)??[];edges[line]=[e.length,mix(2166136261,JSON.stringify(e))];}
 return {error,output:r?.output??null,warnings:r?.warnings??null,marks,edges};
}
if(process.argv[2]&&/usart-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of usartPrograms())traces[id]=usartTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript USART adapter (src/hal-usart.js of 1.63.70).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
