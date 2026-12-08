// Feature 65: bxCAN of the STM32 boards. The Pinout's CAN card (pins, mode, bit timing with the bit rate it gives, the
// error of a rate the bus cannot carry), the generated MX_CAN1_Init, a loopback run, and the example with a transceiver
// where the serial monitor's "CAN 가상 노드" shows the board's frames and sends one to it.
import test from 'node:test';
import assert from 'node:assert/strict';
import {launch,applyExample} from './harness.mjs';

const consoleText=win=>win.textContent('#console-output');
const set=async(win,selector,value)=>{await win.fill(selector,String(value));await win.dispatchEvent(selector,'change');};

test('Pinout CAN1: pins, Loopback, 500 kbit/s; too fast a rate is an error; the generated init runs a loopback',{timeout:180000},async()=>{
 const s=await launch();
 try{
  const {win}=s,code=()=>win.evaluate(()=>document.getElementById('code').value);
  await win.evaluate(()=>document.getElementById('board-open').click());await win.click('#board-results [data-board-id="nucleo-f446re"]');
  if(await win.locator('#board-change-dialog').isVisible())await win.click('#board-change-confirm');
  await win.waitForFunction(()=>/F446RE/.test(document.getElementById('current-board-name').textContent));
  await win.evaluate(()=>document.getElementById('pinout-open').click());await win.waitForSelector('#pinout-dialog[open]');await win.setChecked('#pinout-couple',false);
  // Turning CAN1 on takes its first free pins; the card shows the settings.
  await win.check('[data-peripheral="CAN1"]');await win.waitForSelector('[data-can="CAN1"][data-key="mode"]');
  const pins=()=>win.evaluate(()=>['RX','TX'].map(role=>document.querySelector(`[data-can-route="CAN1"][data-role="${role}"]`).value));
  assert.deepEqual(await pins(),['PA11','PA12']);
  assert.ok(await win.locator('[data-peripheral="CAN2"]').count(),'the F446 has CAN2 too');
  // The pins of the Arduino header instead (the F446 picks RX and TX apart).
  await win.selectOption('[data-can-route="CAN1"][data-role="RX"]','PB8');await win.selectOption('[data-can-route="CAN1"][data-role="TX"]','PB9');
  assert.deepEqual(await pins(),['PB8','PB9']);
  await win.selectOption('[data-can="CAN1"][data-key="mode"]','LOOPBACK');
  await set(win,'[data-can="CAN1"][data-key="prescaler"]',2);await set(win,'[data-can="CAN1"][data-key="bs1"]',13);await set(win,'[data-can="CAN1"][data-key="bs2"]',2);
  const note=()=>win.textContent('[data-can-note="CAN1"]');
  assert.match(await note(),/비트 속도 500 kbit\/s · 1비트 = 16 tq · 샘플 위치 87\.5 % · PCLK1 16 MHz · Loopback/);
  assert.equal(await win.textContent('#pinout-errors'),'');
  // A rate above 1 Mbit/s is refused with the reason.
  await set(win,'[data-can="CAN1"][data-key="prescaler"]',1);await set(win,'[data-can="CAN1"][data-key="bs1"]',4);
  assert.match(await win.textContent('#pinout-errors'),/CAN1: 비트 속도 2\.286 Mbit\/s는 CAN의 최대 1 Mbit\/s를 넘습니다/);
  await set(win,'[data-can="CAN1"][data-key="prescaler"]',2);await set(win,'[data-can="CAN1"][data-key="bs1"]',13);
  assert.equal(await win.textContent('#pinout-errors'),'');
  await win.evaluate(()=>document.getElementById('hal-generate').click());
  if(await win.evaluate(()=>document.getElementById('hal-replace-dialog').open))await win.click('#hal-replace-confirm');
  await win.waitForFunction(()=>/hcan1\.Instance = CAN1;\n\s*hcan1\.Init\.Prescaler = 2;\n\s*hcan1\.Init\.Mode = CAN_MODE_LOOPBACK;\n\s*hcan1\.Init\.SyncJumpWidth = CAN_SJW_1TQ;\n\s*hcan1\.Init\.TimeSeg1 = CAN_BS1_13TQ;\n\s*hcan1\.Init\.TimeSeg2 = CAN_BS2_2TQ;/.test(document.getElementById('code').value),null,{timeout:10000})
   .catch(async e=>{throw new Error(e.message+'\n'+(await code()).split('\n').filter(l=>/can|CAN/.test(l)).join('\n'));});
  assert.match(await code(),/GPIO_InitStruct\.Pin = GPIO_PIN_8;[\s\S]*?GPIO_InitStruct\.Alternate = GPIO_AF9_CAN1;/);
  // The project's own code: every frame into FIFO 0, send one, read it back.
  await win.evaluate(()=>{const c=document.getElementById('code');c.value=c.value.replace(/\/\* USER CODE BEGIN 2 \*\/\n/,m=>m+'    CAN_FilterTypeDef filter = {0};\n    filter.FilterScale = CAN_FILTERSCALE_32BIT;\n    filter.FilterFIFOAssignment = CAN_RX_FIFO0;\n    filter.FilterActivation = ENABLE;\n    filter.SlaveStartFilterBank = 14;\n    HAL_CAN_ConfigFilter(&hcan1, &filter);\n    HAL_CAN_Start(&hcan1);\n    CAN_TxHeaderTypeDef header = {0};\n    header.StdId = 0x321;\n    header.DLC = 2;\n    uint8_t tx[2] = {0xAB, 0xCD};\n    uint32_t mailbox;\n    HAL_CAN_AddTxMessage(&hcan1, &header, tx, &mailbox);\n    HAL_Delay(5);\n    CAN_RxHeaderTypeDef rx = {0};\n    uint8_t data[8] = {0};\n    if (HAL_CAN_GetRxMessage(&hcan1, CAN_RX_FIFO0, &rx, data) == HAL_OK) printf("CAN id=%lx %02x %02x\\n", rx.StdId, data[0], data[1]);\n');c.dispatchEvent(new Event('input',{bubbles:true}));});
  await win.keyboard.press('Control+F5');
  await win.waitForFunction(()=>/CAN id=321 ab cd/.test(document.getElementById('console-output').textContent),null,{timeout:25000})
   .catch(async e=>{throw new Error(e.message+'\n'+await consoleText(win));});
  await win.click('#run');
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();}
});

test('the CAN example with a transceiver: the virtual node shows the frames, and a frame typed for it reaches the board',{timeout:180000},async()=>{
 const s=await launch();
 try{
  const {win}=s,timeout=30000;
  await win.evaluate(()=>document.getElementById('board-open').click());await win.click('#board-results [data-board-id="nucleo-f446re"]');
  if(await win.locator('#board-change-dialog').isVisible())await win.click('#board-change-confirm');
  await win.waitForFunction(()=>/F446RE/.test(document.getElementById('current-board-name').textContent));
  await win.click('[data-activity="examples"]');if(!await win.locator('#view-examples').isVisible())await win.click('[data-activity="examples"]');
  // The F446's list has the two-controller example too.
  assert.deepEqual(await win.evaluate(()=>[...document.querySelectorAll('#hal-example option')].map(o=>o.value).filter(v=>/^can_/.test(v))),['can_loopback','can_node','can_dual']);
  await win.selectOption('#hal-example','can_node');
  await win.waitForFunction(()=>/HAL_CAN_RxFifo0MsgPendingCallback/.test(document.getElementById('code').value));
  await win.waitForFunction(()=>[...document.querySelectorAll('#serial-target option')].some(o=>o.value==='can:node'));
  await win.keyboard.press('Control+F5');
  await win.waitForFunction(()=>/CAN1 normal mode/.test(document.getElementById('console-output').textContent),null,{timeout});
  await win.click('[data-monitor="bus"]');
  await win.selectOption('#serial-target','can:node');
  await win.waitForFunction(()=>!document.getElementById('serial-send').disabled,null,{timeout});
  await win.waitForFunction(()=>/^CAN 가상 노드\n100 \[1\] 00/.test(document.getElementById('uart-output').textContent),null,{timeout})
   .catch(async e=>{throw new Error(`${e.message}\n출력: ${(await consoleText(win)).slice(-1200)}\nCAN: ${await win.textContent('#uart-output')}`);});
  // A frame from the node: the board prints it and answers with ID + 1, which the node hears.
  await win.uncheck('#serial-newline');await win.fill('#serial-input','123 AB CD');await win.click('#serial-send');
  await win.waitForFunction(()=>/RX id=0x123 dlc=2 first=AB/.test(document.getElementById('console-output').textContent),null,{timeout})
   .catch(async e=>{throw new Error(`${e.message}\n출력: ${(await consoleText(win)).slice(-1200)}`);});
  await win.waitForFunction(()=>/\n124 \[2\] AB CD/.test(document.getElementById('uart-output').textContent),null,{timeout});
  assert.doesNotMatch(await consoleText(win),/no ACK|TX error/);
  await win.click('#run');
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();}
});

// Feature 66: two boards of one circuit on a CAN bus.
test('STM32·STM32 CAN: one run starts the F446 and the F103; the command is answered and the node shows both boards',{timeout:180000},async()=>{
 const s=await launch();
 try{
  const {win}=s,timeout=40000;
  await applyExample(win,'STM32·STM32 CAN');
  await win.waitForFunction(()=>document.querySelectorAll('#part-layer [data-part]').length>=2);
  assert.match(await win.textContent('#current-board-name'),/F446RE/);
  if(process.env.CAN_SHOT){await win.waitForTimeout(600);await win.screenshot({path:process.env.CAN_SHOT});}
  await win.keyboard.press('Control+F5');
  const log=pattern=>win.waitForFunction(source=>new RegExp(source).test(document.getElementById('console-output').textContent),pattern,{timeout})
   .catch(async e=>{throw new Error(`${e.message}\n출력: ${(await consoleText(win)).slice(-1500)}`);});
  await log('\\[STM32-2\\].*LED ON');await log('\\[STM32-2\\].*LED OFF');
  await win.click('[data-monitor="bus"]');
  // The main board's own serial output: sent, then the answer.
  await win.waitForFunction(()=>/sent ON[\s\S]*ack/.test(document.getElementById('uart-output').textContent),null,{timeout})
   .catch(async e=>{throw new Error(`${e.message}\nUART: ${await win.textContent('#uart-output')}\n출력: ${(await consoleText(win)).slice(-800)}`);});
  assert.doesNotMatch(await win.textContent('#uart-output'),/no answer/);
  await win.selectOption('#serial-target','can:node');
  await win.waitForFunction(()=>/^CAN 가상 노드\n101 \[1\] 01\n102 \[1\] 11\n101 \[1\] 00\n102 \[1\] 10/.test(document.getElementById('uart-output').textContent),null,{timeout})
   .catch(async e=>{throw new Error(`${e.message}\nCAN: ${await win.textContent('#uart-output')}`);});
  if(process.env.CAN_SHOT)await win.screenshot({path:process.env.CAN_SHOT.replace('.png','-run.png')});
  await win.click('#run');
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();}
});
