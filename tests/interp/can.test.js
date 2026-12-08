// bxCAN on the built-in interpreter with the MX_CANx_Init the Pinout generates (feature 65): loopback without a
// transceiver, normal mode with and without one (the virtual CAN node acknowledges), CAN1 ⇄ CAN2 of the F446 through two
// transceivers on one bus, the filters, the receive interrupt with its callback, and the F103's single instance.
import test from 'node:test';
import assert from 'node:assert/strict';
import {halProject,run,advance,pin} from './helpers.js';
import {applyHalExample} from '../../src/hal-examples.js';
import {blankProject} from '../../src/project.js';
import {boardPin} from '../../src/pins.js';
import {generateHal} from '../../src/mcu-config.js';

const TIMING={prescaler:2,bs1:13,bs2:2,sjw:1}; // 16 MHz / (2 × 16 tq) = 500 kbit/s
// A transceiver part as the catalog example has it (off the example's breadboard), with its wires: 3V3, GND, CAN-TX
// (pin 3) and CAN-RX (pin 4).
const part=(id,tx,rx,x=0)=>{
 const demo=applyHalExample(blankProject(),'ref_can_transceiver_6').components.find(c=>c.id==='demo'),t=n=>`part:${id}:p${n}`;
 return {component:{...structuredClone(demo),id,x:demo.x+x,attachments:{}},wires:[[boardPin('3V3'),t(1)],[boardPin('GND'),t(2)],[boardPin(tx),t(3)],[boardPin(rx),t(4)]].map(([from,to],i)=>({id:`${id}w${i}`,from,to,color:'#23a68a'}))};
};
const FILTER=h=>`  {\n  CAN_FilterTypeDef filter = {0};\n  filter.FilterBank = ${h==='hcan2'?14:0};\n  filter.FilterMode = CAN_FILTERMODE_IDMASK;\n  filter.FilterScale = CAN_FILTERSCALE_32BIT;\n  filter.FilterFIFOAssignment = CAN_RX_FIFO0;\n  filter.FilterActivation = ENABLE;\n  filter.SlaveStartFilterBank = 14;\n  HAL_CAN_ConfigFilter(&${h}, &filter);\n  HAL_CAN_Start(&${h});\n  }\n`;
const SEND=(h,id='0x123')=>`    CAN_TxHeaderTypeDef header = {0};\n    header.StdId = ${id};\n    header.IDE = CAN_ID_STD;\n    header.RTR = CAN_RTR_DATA;\n    header.DLC = 3;\n    uint8_t tx[3] = {0x11, 0x22, (uint8_t)count};\n    uint32_t mailbox = 0;\n    if (HAL_CAN_GetTxMailboxesFreeLevel(&${h}) > 0) HAL_CAN_AddTxMessage(&${h}, &header, tx, &mailbox);\n    count++;\n`;

test('loopback: the frame comes back into FIFO 0 without a transceiver; the generated init carries the settings',()=>{
 const p=halProject({pins:{PB8:pin('CAN1_RX'),PB9:pin('CAN1_TX')},peripherals:{CAN1:{enabled:true,mode:'LOOPBACK',...TIMING}},globals:'uint32_t count;',
  init:FILTER('hcan1'),
  loop:SEND('hcan1')+'    HAL_Delay(5);\n    if (HAL_CAN_GetRxFifoFillLevel(&hcan1, CAN_RX_FIFO0) > 0) {\n      CAN_RxHeaderTypeDef rx = {0};\n      uint8_t data[8] = {0};\n      HAL_CAN_GetRxMessage(&hcan1, CAN_RX_FIFO0, &rx, data);\n      printf("rx id=%lx dlc=%lu %02x %02x %02x fmi=%lu state=%d err=%lu\\n", rx.StdId, rx.DLC, data[0], data[1], data[2], rx.FilterMatchIndex, HAL_CAN_GetState(&hcan1), HAL_CAN_GetError(&hcan1));\n    }\n    HAL_Delay(95);'});
 assert.match(p.code,/hcan1\.Init\.Prescaler = 2;\n\s*hcan1\.Init\.Mode = CAN_MODE_LOOPBACK;\n\s*hcan1\.Init\.SyncJumpWidth = CAN_SJW_1TQ;\n\s*hcan1\.Init\.TimeSeg1 = CAN_BS1_13TQ;\n\s*hcan1\.Init\.TimeSeg2 = CAN_BS2_2TQ;/);
 assert.match(p.code,/GPIO_InitStruct\.Alternate = GPIO_AF9_CAN1;/);
 const {s,output}=run(p);advance(s,350,5);
 assert.deepEqual(output.filter(l=>l.startsWith('rx')).slice(0,3),['rx id=123 dlc=3 11 22 00 fmi=0 state=2 err=0','rx id=123 dlc=3 11 22 01 fmi=0 state=2 err=0','rx id=123 dlc=3 11 22 02 fmi=0 state=2 err=0']);
 assert.deepEqual(s.canOutput,[],'a looped frame does not go on the bus');
});

test('normal mode: without a transceiver nobody acknowledges; with one the virtual node hears the frame and its lines come in',()=>{
 const code={pins:{PB8:pin('CAN1_RX'),PB9:pin('CAN1_TX')},peripherals:{CAN1:{enabled:true,...TIMING}},globals:'uint32_t count;',init:FILTER('hcan1'),
  loop:SEND('hcan1')+'    HAL_Delay(20);\n    printf("free=%lu err=%lx fill=%lu\\n", HAL_CAN_GetTxMailboxesFreeLevel(&hcan1), HAL_CAN_GetError(&hcan1), HAL_CAN_GetRxFifoFillLevel(&hcan1, CAN_RX_FIFO0));\n    while (HAL_CAN_GetRxFifoFillLevel(&hcan1, CAN_RX_FIFO0) > 0) {\n      CAN_RxHeaderTypeDef rx = {0};\n      uint8_t data[8] = {0};\n      HAL_CAN_GetRxMessage(&hcan1, CAN_RX_FIFO0, &rx, data);\n      printf("node id=%lx ext=%lu rtr=%lu dlc=%lu %02x %02x\\n", rx.IDE ? rx.ExtId : rx.StdId, rx.IDE, rx.RTR, rx.DLC, data[0], data[1]);\n    }\n    HAL_Delay(80);'};
 // No transceiver: the frame is never acknowledged (AutoRetransmission DISABLE: one try, the mailbox is free again).
 const bare=run(halProject(code));advance(bare.s,250,5);
 assert.deepEqual(bare.s.canOutput,[]);
 assert.equal(bare.s.hal.can.devs.get('CAN1').can.stats.ackErrors>0,true,'ACK errors are counted');
 assert.ok(bare.output.some(l=>/^free=3 err=0 fill=0/.test(l)),bare.output.join('|'));
 // With a transceiver on PB9 / PB8 the virtual node is on the bus.
 const t=part('can',  'PB9','PB8'),wired=run(halProject({...code,components:[t.component],wires:t.wires}));advance(wired.s,250,5);
 assert.deepEqual(wired.s.canOutput.slice(0,2),['123 [3] 11 22 00','123 [3] 11 22 01']);
 assert.equal(wired.s.hal.can.devs.get('CAN1').can.stats.ackErrors,0);
 // A line typed for the node: a standard frame, an extended one and a remote request reach FIFO 0.
 assert.equal(wired.s.inject('321 AA BB','can:node'),9);assert.equal(wired.s.inject('1ABCDEF0 01','can:node'),11);assert.equal(wired.s.inject('7FF R 4','can:node'),7);
 assert.equal(wired.s.inject('not a frame','can:node'),0);
 advance(wired.s,400,5);
 const heard=wired.output.filter(l=>l.startsWith('node'));
 assert.deepEqual(heard,['node id=321 ext=0 rtr=0 dlc=2 aa bb','node id=1abcdef0 ext=4 rtr=0 dlc=1 01 00','node id=7ff ext=0 rtr=2 dlc=4 00 00']);
});

test('CAN1 ⇄ CAN2 of the F446 through two transceivers on one bus; apart they do not hear each other; a filter keeps an ID out',()=>{
 const a=part('t1','PB9','PB8'),b=part('t2','PB13','PB12',120),bus=[['part:t1:p5','part:t2:p5'],['part:t1:p6','part:t2:p6']].map(([from,to],i)=>({id:'bus'+i,from,to,color:'#e0a020'}));
 const make=(wires,extraInit='')=>halProject({pins:{PB8:pin('CAN1_RX'),PB9:pin('CAN1_TX'),PB12:pin('CAN2_RX'),PB13:pin('CAN2_TX')},
  peripherals:{CAN1:{enabled:true,...TIMING},CAN2:{enabled:true,...TIMING}},globals:'uint32_t count;',components:[a.component,b.component],wires,
  init:FILTER('hcan1')+FILTER('hcan2')+extraInit,
  loop:SEND('hcan1','(count & 1) ? 0x123 : 0x456')+'    HAL_Delay(10);\n    while (HAL_CAN_GetRxFifoFillLevel(&hcan2, CAN_RX_FIFO0) > 0) {\n      CAN_RxHeaderTypeDef rx = {0};\n      uint8_t data[8] = {0};\n      HAL_CAN_GetRxMessage(&hcan2, CAN_RX_FIFO0, &rx, data);\n      printf("can2 id=%lx %02x\\n", rx.StdId, data[2]);\n    }\n    HAL_Delay(90);'});
 const joined=run(make([...a.wires,...b.wires,...bus]));advance(joined.s,450,5);
 assert.match(joined.s.project.code,/__HAL_RCC_CAN1_CLK_ENABLE\(\);\n\s*__HAL_RCC_CAN2_CLK_ENABLE\(\);\n\s*hcan2\.Instance = CAN2;/);
 assert.deepEqual(joined.output.filter(l=>l.startsWith('can2')).slice(0,4),['can2 id=456 00','can2 id=123 01','can2 id=456 02','can2 id=123 03']);
 // The buses apart (CANH / CANL not joined): CAN1's frames are still acknowledged by the node, CAN2 hears nothing.
 const apart=run(make([...a.wires,...b.wires]));advance(apart.s,450,5);
 assert.deepEqual(apart.output.filter(l=>l.startsWith('can2')),[]);assert.ok(apart.s.canOutput.length>=3);
 // CAN2's filter bank 14 as an ID list of 0x123 only: 0x456 stays out.
 const listed=run(make([...a.wires,...b.wires,...bus],'  {\n  CAN_FilterTypeDef only = {0};\n  only.FilterBank = 14;\n  only.FilterMode = CAN_FILTERMODE_IDLIST;\n  only.FilterScale = CAN_FILTERSCALE_32BIT;\n  only.FilterFIFOAssignment = CAN_RX_FIFO0;\n  only.FilterActivation = ENABLE;\n  only.SlaveStartFilterBank = 14;\n  only.FilterIdHigh = 0x123 << 5;\n  only.FilterIdLow = 0;\n  only.FilterMaskIdHigh = 0x123 << 5;\n  only.FilterMaskIdLow = 0;\n  HAL_CAN_ConfigFilter(&hcan2, &only);\n  }\n'));advance(listed.s,450,5);
 assert.deepEqual(listed.output.filter(l=>l.startsWith('can2')).slice(0,2),['can2 id=123 01','can2 id=123 03']);
});

test('the receive interrupt: CAN1_RX0_IRQHandler → HAL_CAN_IRQHandler → HAL_CAN_RxFifo0MsgPendingCallback; without the NVIC line nothing runs',()=>{
 const base={pins:{PB8:pin('CAN1_RX'),PB9:pin('CAN1_TX')},peripherals:{CAN1:{enabled:true,mode:'LOOPBACK',...TIMING}},globals:'uint32_t count;\nvolatile uint32_t got, last;',
  init:FILTER('hcan1')+'  HAL_CAN_ActivateNotification(&hcan1, CAN_IT_RX_FIFO0_MSG_PENDING | CAN_IT_TX_MAILBOX_EMPTY);\n',
  loop:SEND('hcan1')+'    HAL_Delay(50);\n    printf("got=%lu last=%lx sent=%lu\\n", got, last, sent);\n    HAL_Delay(50);',
  extra:'void HAL_CAN_RxFifo0MsgPendingCallback(CAN_HandleTypeDef *hcan) {\n  CAN_RxHeaderTypeDef rx = {0};\n  uint8_t data[8] = {0};\n  if (HAL_CAN_GetRxMessage(hcan, CAN_RX_FIFO0, &rx, data) == HAL_OK) { got++; last = rx.StdId; }\n}\nvoid HAL_CAN_TxMailbox0CompleteCallback(CAN_HandleTypeDef *hcan) { (void)hcan; sent++; }\n'};
 base.globals+='\nvolatile uint32_t sent;';
 const on=halProject({...base,nvic:{CAN1_RX0_IRQn:{enabled:true,priority:1},CAN1_TX_IRQn:{enabled:true,priority:1}}});
 // The full main.c has the handlers and the callback; the test's short one leaves them to the HAL (the same path).
 assert.match(generateHal(on.mcu),/void CAN1_RX0_IRQHandler\(void\) \{[\s\S]*?HAL_CAN_IRQHandler\(&hcan1\);[\s\S]*void HAL_CAN_RxFifo0MsgPendingCallback\(CAN_HandleTypeDef \*hcan\) \{/);
 const a=run(on);advance(a.s,360,5);
 assert.deepEqual(a.output.filter(l=>l.startsWith('got')).slice(0,3),['got=1 last=123 sent=1','got=2 last=123 sent=2','got=3 last=123 sent=3']);
 const off=run(halProject(base));advance(off.s,260,5);
 assert.deepEqual(off.output.filter(l=>l.startsWith('got')).slice(0,2),['got=0 last=0 sent=0','got=0 last=0 sent=0']);
 assert.ok(off.warnings.some(w=>/CAN1_RX0_IRQn/.test(w)),off.warnings.join('|'));
});

test('the F103: CAN1 on the remapped PB8 / PB9 with the shared USB vectors; an instance that is off is refused',()=>{
 const q=blankProject('STM32F103RB');
 Object.assign(q.mcu.pins,{PB8:pin('CAN1_RX'),PB9:pin('CAN1_TX')});q.mcu.peripherals.CAN1={enabled:true,mode:'LOOPBACK',prescaler:1,bs1:13,bs2:2,sjw:1};q.mcu.nvic.USB_LP_CAN1_RX0_IRQn={enabled:true,priority:0};
 const callback='\nvoid HAL_CAN_RxFifo0MsgPendingCallback(CAN_HandleTypeDef *hcan) {\n  CAN_RxHeaderTypeDef rx = {0};\n  uint8_t data[8] = {0};\n  if (HAL_CAN_GetRxMessage(hcan, CAN_RX_FIFO0, &rx, data) == HAL_OK) got++;\n}\n';
 q.code=generateHal(q.mcu,{minimal:true}).replace('int main(void) {','uint32_t count;\nvolatile uint32_t got;\nint main(void) {').replace('  /* USER CODE BEGIN 2 */','  /* USER CODE BEGIN 2 */\n'+FILTER('hcan1')+'  HAL_CAN_ActivateNotification(&hcan1, CAN_IT_RX_FIFO0_MSG_PENDING);\n').replace('    /* USER CODE BEGIN 3 */','    /* USER CODE BEGIN 3 */\n'+SEND('hcan1')+'    HAL_Delay(50);\n    printf("got=%lu\\n", got);\n    HAL_Delay(50);')+callback;
 assert.match(q.code,/__HAL_AFIO_REMAP_CAN1_2\(\);/);assert.match(q.code,/hcan1\.Instance = CAN1;/);
 assert.match(generateHal(q.mcu),/void USB_LP_CAN1_RX0_IRQHandler\(void\) \{[\s\S]*?HAL_CAN_IRQHandler\(&hcan1\);/);
 const {s,output}=run(q);advance(s,260,5);
 assert.deepEqual(output.filter(l=>l.startsWith('got')).slice(0,2),['got=1','got=2']);
 // An instance the Pinout has off is refused by name (CAN2 on the F446 here).
 const bad=halProject({pins:{PB8:pin('CAN1_RX'),PB9:pin('CAN1_TX')},peripherals:{CAN1:{enabled:true,mode:'LOOPBACK',...TIMING}},globals:'CAN_HandleTypeDef other;',init:'  other.Instance = CAN2;\n  HAL_CAN_Init(&other);\n'});
 assert.throws(()=>{const r=run(bad);advance(r.s,20,5);},/CAN2: Pinout & Configuration에서 주변장치를 활성화하세요/);
});
