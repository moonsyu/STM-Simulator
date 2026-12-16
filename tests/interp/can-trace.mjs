// HAL_CAN programs on the built-in interpreter and what a run of each looks like (what is printed and warned, what the
// virtual CAN node heard, the pins and the step count, the error it stops with). Recorded with the JavaScript adapter
// before it moved to Rust (tests/fixtures/moved-interp/can-traces-*.json), compared by can-moved.test.js.
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/can-trace.mjs tests/fixtures/moved-interp/can-traces-<version>.json
import fs from 'node:fs';
import {halProject,run,advance,pin} from './helpers.js';
import {applyHalExample} from '../../src/hal-examples.js';
import {blankProject} from '../../src/project.js';
import {boardPin} from '../../src/pins.js';

const TIMING={prescaler:2,bs1:13,bs2:2,sjw:1}; // 16 MHz / (2 × 16 tq) = 500 kbit/s
const part=(id,tx,rx,x=0)=>{
 const demo=applyHalExample(blankProject(),'ref_can_transceiver_6').components.find(c=>c.id==='demo'),t=n=>`part:${id}:p${n}`;
 return {component:{...structuredClone(demo),id,x:demo.x+x,attachments:{}},wires:[[boardPin('3V3'),t(1)],[boardPin('GND'),t(2)],[boardPin(tx),t(3)],[boardPin(rx),t(4)]].map(([from,to],i)=>({id:`${id}w${i}`,from,to,color:'#23a68a'}))};
};
const CALLBACKS=[...[0,1,2].flatMap(n=>[`TxMailbox${n}Complete`,`TxMailbox${n}Abort`]),'RxFifo0Full','RxFifo1Full','Sleep','WakeUpFromRxMsg'].map(k=>`void HAL_CAN_${k}Callback(CAN_HandleTypeDef *h) { (void)h; printf("${k}\\n"); }`).join('\n')
 +'\nvoid HAL_CAN_ErrorCallback(CAN_HandleTypeDef *h) { printf("Error %lx\\n", (unsigned long)h->ErrorCode); }';
const TAKE=[0,1].map(n=>`void HAL_CAN_RxFifo${n}MsgPendingCallback(CAN_HandleTypeDef *h) { printf("pending${n}\\n"); take(h, ${n}); }`).join('\n');
const GLOBALS=`uint32_t count, mailbox;
CAN_TxHeaderTypeDef header;
CAN_FilterTypeDef filter;
uint8_t tx[8] = {1, 2, 3, 4, 5, 6, 7, 8};
void take(CAN_HandleTypeDef *h, uint32_t fifo) {
  CAN_RxHeaderTypeDef rx = {0};
  uint8_t d[8] = {0};
  int ok = HAL_CAN_GetRxMessage(h, fifo, &rx, d);
  printf("rx%lu %d id=%lx/%lx ide=%lu rtr=%lu dlc=%lu fmi=%lu %02x%02x%02x%02x%02x%02x%02x%02x\\n", fifo, ok, rx.StdId, rx.ExtId, rx.IDE, rx.RTR, rx.DLC, rx.FilterMatchIndex, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]);
}
int send(CAN_HandleTypeDef *h, uint32_t id, uint32_t ide, uint32_t rtr, uint32_t dlc) {
  header.StdId = ide ? 0 : id; header.ExtId = ide ? id : 0; header.IDE = ide; header.RTR = rtr; header.DLC = dlc;
  tx[0]++;
  return HAL_CAN_AddTxMessage(h, &header, tx, &mailbox);
}
void accept(CAN_HandleTypeDef *h, uint32_t bank, uint32_t mode, uint32_t scale, uint32_t fifo, uint32_t idh, uint32_t idl, uint32_t mh, uint32_t ml) {
  filter.FilterBank = bank; filter.FilterMode = mode; filter.FilterScale = scale; filter.FilterFIFOAssignment = fifo;
  filter.FilterIdHigh = idh; filter.FilterIdLow = idl; filter.FilterMaskIdHigh = mh; filter.FilterMaskIdLow = ml;
  filter.FilterActivation = ENABLE; filter.SlaveStartFilterBank = 14;
  printf("filter %d\\n", (int)HAL_CAN_ConfigFilter(h, &filter));
}
`;
const ALL='  accept(&hcan1, 0, CAN_FILTERMODE_IDMASK, CAN_FILTERSCALE_32BIT, CAN_RX_FIFO0, 0, 0, 0, 0);\n',START='  printf("start %d\\n", (int)HAL_CAN_Start(&hcan1));\n';
const SHOW='    printf("st=%d err=%lx free=%lu fill=%lu,%lu mb=%lu pend=%lu\\n", (int)HAL_CAN_GetState(&hcan1), (unsigned long)HAL_CAN_GetError(&hcan1), HAL_CAN_GetTxMailboxesFreeLevel(&hcan1), HAL_CAN_GetRxFifoFillLevel(&hcan1, 0), HAL_CAN_GetRxFifoFillLevel(&hcan1, 1), mailbox, HAL_CAN_IsTxMessagePending(&hcan1, 7));\n';
const DRAIN='    while (HAL_CAN_GetRxFifoFillLevel(&hcan1, 0) > 0) take(&hcan1, 0);\n    while (HAL_CAN_GetRxFifoFillLevel(&hcan1, 1) > 0) take(&hcan1, 1);\n',WAIT='    HAL_Delay(5);\n';
const can=(init,{mode='LOOPBACK',more={},loop=SHOW+DRAIN+WAIT,parts=[],wires=[],two=false,irqs=true,takes=false,raw}={})=>()=>{
 const ids=two?['CAN1','CAN2']:['CAN1'];
 const p=halProject({pins:{PB8:pin('CAN1_RX'),PB9:pin('CAN1_TX'),...(two?{PB12:pin('CAN2_RX'),PB13:pin('CAN2_TX')}:{})},peripherals:Object.fromEntries(ids.map(id=>[id,{enabled:true,mode,...TIMING,...more}])),
  nvic:irqs?Object.fromEntries(ids.flatMap(id=>['TX','RX0','RX1','SCE'].map(k=>[`${id}_${k}_IRQn`,{enabled:true,priority:1}]))):{},
  components:parts.map(x=>x.component),wires:[...parts.flatMap(x=>x.wires),...wires],globals:GLOBALS,init,loop,extra:CALLBACKS+(takes?'\n'+TAKE:'')});
 if(raw)p.code=raw(p.code);return p;
};
const SET=(...names)=>({raw:c=>names.reduce((text,k)=>text.replace(`Init.${k} = DISABLE`,`Init.${k} = ENABLE`),c)});
const IT=mask=>`  printf("it %d\\n", (int)HAL_CAN_ActivateNotification(&hcan1, ${mask}));\n`,SEND=(id='0x123',ide=0,rtr=0,dlc=3)=>`  printf("send %d\\n", send(&hcan1, ${id}, ${ide}, ${rtr}, ${dlc}));\n`;
/** [[id, () => project, ms, {ms: line for the virtual node}]] */
export function canPrograms(){
 const list=[];const add=(id,make,ms=30,typed={})=>list.push([id,make,ms,typed]);
 const one=()=>part('can','PB9','PB8');
 add('loopback',can(ALL+START+SEND()+SEND('0x1ABCDEF0','CAN_ID_EXT',0,8)+SEND('0x7FF',0,'CAN_RTR_REMOTE',4)));add('silent loopback',can(ALL+START+SEND(),{mode:'SILENT_LOOPBACK'}));
 add('no filter',can(START+SEND()));add('mailboxes full',can(ALL+START+SEND()+SEND()+SEND()+SEND()+SHOW));
 add('abort',can(ALL+START+SEND()+SEND()+'  printf("abort %d\\n", (int)HAL_CAN_AbortTxRequest(&hcan1, CAN_TX_MAILBOX1));\n'+SHOW+IT('CAN_IT_TX_MAILBOX_EMPTY')));
 add('fifo overrun',can(ALL+START+IT('CAN_IT_RX_FIFO0_OVERRUN | CAN_IT_RX_FIFO0_FULL | CAN_IT_ERROR')+[1,2,3,4,5].map(i=>SEND('0x10'+i)+'  HAL_Delay(1);\n').join('')));
 add('fifo locked',can(ALL+START+[1,2,3,4,5].map(i=>SEND('0x10'+i)+'  HAL_Delay(1);\n').join(''),SET('ReceiveFifoLocked')));
 const F=(bank,mode,scale,fifo,...v)=>`  accept(&hcan1, ${bank}, CAN_FILTERMODE_${mode}, CAN_FILTERSCALE_${scale}BIT, ${fifo}, ${v.join(', ')});\n`,SEVERAL=SEND('0x100')+'  HAL_Delay(1);\n'+SEND('0x101')+'  HAL_Delay(1);\n'+SEND('0x200')+'  HAL_Delay(1);\n'+SEND('0x8000','CAN_ID_EXT');
 add('filter 32 mask',can(F(0,'IDMASK',32,0,'0x100 << 5',0,'0x7FF << 5',0)+START+SEVERAL));add('filter 32 list',can(F(3,'IDLIST',32,1,'0x101 << 5',0,'0x200 << 5',0)+START+SEVERAL));
 add('filter 16 mask',can(F(1,'IDMASK',16,0,'0x200 << 5','0x100 << 5','0x7FF << 5','0x7FE << 5')+START+SEVERAL));add('filter 16 list',can(F(2,'IDLIST',16,1,'0x100 << 5','0x101 << 5','0x200 << 5',0)+START+SEVERAL));
 add('two filters',can(F(0,'IDLIST',32,0,'0x100 << 5',0,0,0)+F(1,'IDMASK',32,1,0,0,0,0)+START+SEVERAL));add('filter off again',can(ALL+'  filter.FilterActivation = DISABLE;\n  HAL_CAN_ConfigFilter(&hcan1, &filter);\n'+START+SEND()));
 add('interrupts',can(ALL+START+IT('CAN_IT_TX_MAILBOX_EMPTY | CAN_IT_RX_FIFO0_MSG_PENDING')+SEND()+SEND('0x124')+'  HAL_Delay(2);\n'+SEND('0x125'),{takes:true,loop:SHOW+WAIT}));
 add('interrupts fifo 1',can(F(0,'IDMASK',32,1,0,0,0,0)+START+IT('CAN_IT_RX_FIFO1_MSG_PENDING | CAN_IT_RX_FIFO1_FULL')+SEND()+SEND('0x124')+SEND('0x125'),{takes:true,loop:SHOW+WAIT}));
 add('interrupts, line off',can(ALL+START+IT('CAN_IT_RX_FIFO0_MSG_PENDING')+SEND(),{takes:true,irqs:false}));
 add('notification off',can(ALL+START+IT('CAN_IT_RX_FIFO0_MSG_PENDING')+'  printf("off %d\\n", (int)HAL_CAN_DeactivateNotification(&hcan1, CAN_IT_RX_FIFO0_MSG_PENDING));\n'+SEND(),{takes:true}));
 add('sleep and wake',can(ALL+START+IT('CAN_IT_SLEEP_ACK | CAN_IT_WAKEUP')+'  printf("sleep %d\\n", (int)HAL_CAN_RequestSleep(&hcan1));\n  HAL_Delay(2);\n  printf("active %lu\\n", HAL_CAN_IsSleepActive(&hcan1));\n  printf("wake %d\\n", (int)HAL_CAN_WakeUp(&hcan1));\n  printf("active %lu\\n", HAL_CAN_IsSleepActive(&hcan1));\n'+SEND()));
 add('wake by a frame',can(ALL+START+IT('CAN_IT_SLEEP_ACK | CAN_IT_WAKEUP')+'  HAL_CAN_RequestSleep(&hcan1);\n',{mode:'NORMAL',...SET('AutoWakeUp'),parts:[one()]}),40,{15:'123 AA',25:'124 BB'});
 add('stop and start',can(ALL+START+SEND()+'  HAL_Delay(2);\n  printf("stop %d %d\\n", (int)HAL_CAN_Stop(&hcan1), (int)HAL_CAN_Stop(&hcan1));\n'+SHOW+SEND()+START+START+SHOW));
 add('not started',can(ALL+SEND()+SHOW));add('deinit',can(ALL+START+'  printf("deinit %d\\n", (int)HAL_CAN_DeInit(&hcan1));\n'+SHOW+START+SEND()+ALL+IT('1')+'  printf("%d %d %d\\n", (int)HAL_CAN_ResetError(&hcan1), (int)HAL_CAN_WakeUp(&hcan1), (int)HAL_CAN_RequestSleep(&hcan1));\n'));
 add('deinit, init',can(START+'  HAL_CAN_DeInit(&hcan1);\n  printf("init %d\\n", (int)HAL_CAN_Init(&hcan1));\n'+ALL+START+SEND()));add('reset error',can(ALL+START+START+SHOW+'  printf("%d\\n", (int)HAL_CAN_ResetError(&hcan1));\n'));
 add('empty fifo',can(ALL+START+'  take(&hcan1, 0);\n'+SHOW));add('priority by request',can(ALL+START+SEND('0x300')+SEND('0x200')+SEND('0x100'),SET('TransmitFifoPriority')));add('priority by identifier',can(ALL+START+SEND('0x300')+SEND('0x200')+SEND('0x100')));
 add('normal, no transceiver',can(ALL+START+IT('CAN_IT_TX_MAILBOX_EMPTY | CAN_IT_ERROR | CAN_IT_LAST_ERROR_CODE')+SEND()+'  HAL_Delay(3);\n'+SEND(),{mode:'NORMAL'}));
 add('normal, sent again until passive',can(ALL+START+IT('CAN_IT_ERROR | CAN_IT_ERROR_WARNING | CAN_IT_ERROR_PASSIVE')+SEND(),{mode:'NORMAL',...SET('AutoRetransmission')}),30);
 add('normal, node',can(ALL+START+IT('CAN_IT_RX_FIFO0_MSG_PENDING')+SEND()+SEND('0x1ABCDEF0','CAN_ID_EXT',0,0),{mode:'NORMAL',parts:[one()],takes:true}),40,{8:'321 AA BB',12:'1ABCDEF0 01',13:'7FF R 4',14:'none of it'});
 add('sent again, aborted',can(ALL+START+IT('CAN_IT_TX_MAILBOX_EMPTY')+SEND()+SEND('0x50')+'  HAL_Delay(2);\n  HAL_CAN_AbortTxRequest(&hcan1, CAN_TX_MAILBOX0 | CAN_TX_MAILBOX1);\n'+SHOW+'  HAL_Delay(1);\n'+SHOW,{mode:'NORMAL',...SET('AutoRetransmission')}),20);
 add('wake by hand',can(ALL+START+IT('CAN_IT_WAKEUP')+'  HAL_CAN_RequestSleep(&hcan1);\n',{mode:'NORMAL',parts:[one()],loop:SHOW+DRAIN+'    if (++count == 4) printf("active %lu wake %d\\n", HAL_CAN_IsSleepActive(&hcan1), (int)HAL_CAN_WakeUp(&hcan1));\n'+WAIT}),40,{8:'123 AA',25:'124 BB'});
 add('silent, node',can(ALL+START+SEND(),{mode:'SILENT',parts:[one()]}),30,{8:'321 AA BB'});
 const a=()=>part('t1','PB9','PB8'),b=()=>part('t2','PB13','PB12',120),bus=[['part:t1:p5','part:t2:p5'],['part:t1:p6','part:t2:p6']].map(([from,to],i)=>({id:'bus'+i,from,to,color:'#e0a020'}));
 const second='  accept(&hcan2, 14, CAN_FILTERMODE_IDMASK, CAN_FILTERSCALE_32BIT, CAN_RX_FIFO0, 0, 0, 0, 0);\n  HAL_CAN_Start(&hcan2);\n  HAL_CAN_ActivateNotification(&hcan2, CAN_IT_RX_FIFO0_MSG_PENDING);\n';
 for(const [name,wires]of [['joined',bus],['apart',[]]])add('two controllers '+name,can(ALL+START+IT('CAN_IT_RX_FIFO0_MSG_PENDING')+second+SEND()+'  printf("send2 %d\\n", send(&hcan2, 0x77, 0, 0, 2));\n',{two:true,mode:'NORMAL',parts:[a(),b()],wires,takes:true}),40,{20:'222 01'});
 const bad=(id,init,more)=>add('bad '+id,can(init,more),10);
 bad('handle','  HAL_CAN_Start((CAN_HandleTypeDef *)&filter);\n');bad('filter bank',F(28,'IDMASK',32,0,0,0,0,0));bad('slave start',ALL+'  filter.SlaveStartFilterBank = 29;\n  HAL_CAN_ConfigFilter(&hcan1, &filter);\n');
 bad('dlc',ALL+START+SEND('1',0,0,9));bad('standard id',ALL+START+SEND('0x800'));bad('extended id',ALL+START+SEND('0x20000000',4));bad('ide',ALL+START+SEND('1',3));bad('fifo','  HAL_CAN_GetRxFifoFillLevel(&hcan1, 2);\n');bad('receive fifo','  take(&hcan1, 2);\n');
 bad('prescaler','',{raw:c=>c.replace('Init.Prescaler = 2','Init.Prescaler = 0')});bad('mode','',{raw:c=>c.replace('Init.Mode = CAN_MODE_LOOPBACK','Init.Mode = 5')});bad('unknown call','  HAL_CAN_GetNothing(&hcan1);\n');
 return list;
}
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
export function canTrace(make,ms,typed){
 let r,error=null,hash=2166136261;const marks=[],took=[];
 try{r=run(make());for(let t=1;t<=ms;t++){if(typed[t])took.push(r.s.inject(typed[t],'can:node'));advance(r.s,t,1);hash=mix(hash,JSON.stringify(r.s.runtime.gpio)+'|'+r.s.runtime.steps);if(t%5===0)marks.push([r.output.length,r.warnings.length,hash]);}}
 catch(e){error=String(e?.message??e);}
 return {error,output:r?.output??null,warnings:r?.warnings??null,marks,took,heard:r?[...r.s.canOutput]:null,stats:r?Object.fromEntries([...r.s.hal.can.devs].map(([id,d])=>[id,d.can.stats])):null};
}
if(process.argv[2]&&/can-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms,typed]of canPrograms())traces[id]=canTrace(make,ms,typed);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript CAN adapter (src/hal-can.js of 1.63.71).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
