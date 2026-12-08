// Feature 66: CAN between the STM32 boards of one circuit (built-in interpreter). The example has a NUCLEO-F446RE and a
// NUCLEO-F103RB, each with a transceiver on its CAN1, CANH with CANH and CANL with CANL: the F446 sends a command, the
// F103 sets its LD2 and answers. Without the bus wires the boards do not hear each other.
import {test,describe} from 'node:test';
import assert from 'node:assert/strict';
import {SimulationSession} from '../../src/session.js';
import {createStm32Drivers,connectStm32Drivers} from '../../src/stm32-boards.js';
import {applyLectureExample} from '../../src/lecture-examples.js';
import {validateProject} from '../../src/project.js';

function run(project,ms,during=()=>{}){
 const out=[],session=new SimulationSession(project,{print:t=>out.push('main: '+t),uart:e=>{if(e.direction==='TX')out.push('main tx: '+String.fromCharCode(...e.bytes));}});
 session.circuit.drivers=createStm32Drivers(project,{log:t=>out.push(t)});session.buses.boards=()=>session.circuit.drivers;connectStm32Drivers(session);let result=session.tick(0);
 for(let t=50;t<=ms;t+=50){result=session.tick(t);during(session,t);}
 return {session,result,out,other:session.circuit.drivers[0]};
}
const text=out=>out.join('');

describe('boards on a CAN bus',()=>{
 test('the example: an F446 and an F103 at 500 kbit/s — command, LD2 and the answer',()=>{
  const {project}=applyLectureExample('wired-can-stm32');
  assert.doesNotThrow(()=>validateProject(project));
  assert.equal(project.mcu.family,'STM32F446RE');assert.equal(project.components.find(p=>p.id==='stm2').mcu.family,'STM32F103RB');
  assert.equal(project.mcu.peripherals.CAN1.prescaler,2);assert.equal(project.components.find(p=>p.id==='stm2').mcu.peripherals.CAN1.prescaler,1);
  const {result,out,session,other}=run(project,1700);
  assert.ok(!result.fault,result.warnings?.join());
  assert.match(text(out),/sent ON/);assert.match(text(out),/sent OFF/);assert.match(text(out),/ack/);assert.doesNotMatch(text(out),/no answer/);
  assert.match(text(out),/\[STM32-2\] \[USART2 TX\] LED ON/);assert.match(text(out),/\[STM32-2\] \[USART2 TX\] LED OFF/);
  assert.ok(other.session.runtime.gpio.PA5,'the F103 drove its LD2 pin');
  // The virtual node of the bus heard both boards (the serial monitor's list is the main board's).
  const heard=session.canOutput;
  assert.deepEqual(heard.slice(0,4),['101 [1] 01','102 [1] 11','101 [1] 00','102 [1] 10']);
  // The F103's controller counted what it took and what it sent.
  const f103=other.session.hal.can.devs.get('CAN1').can.stats,f446=session.hal.can.devs.get('CAN1').can.stats;
  assert.ok(f103.rx>=3&&f103.tx>=3&&f103.ackErrors===0,JSON.stringify(f103));assert.ok(f446.rx>=3&&f446.ackErrors===0,JSON.stringify(f446));
 });
 test('without the CANH / CANL wires between the transceivers the boards do not hear each other',()=>{
  const {project}=applyLectureExample('wired-can-stm32');
  project.wires=project.wires.filter(w=>!(/part:can1:p[56]/.test(w.from)&&/part:can2:p[56]/.test(w.to)));
  const {out,session,other}=run(project,1200);
  assert.match(text(out),/sent ON/);assert.match(text(out),/no answer/);assert.doesNotMatch(text(out),/ack|LED O/);
  assert.equal(other.session.hal.can.devs.get('CAN1').can.stats.rx,0);
  // Each bus still has the virtual node: the F446's frames are acknowledged and shown.
  assert.equal(session.hal.can.devs.get('CAN1').can.stats.ackErrors,0);assert.ok(session.canOutput.every(l=>l.startsWith('101 ')));
 });
 test('without the other board\'s transceiver power, its controller is off the bus',()=>{
  const {project}=applyLectureExample('wired-can-stm32');
  project.wires=project.wires.filter(w=>!/part:can2:p1$/.test(w.to)&&!/part:can2:p1$/.test(w.from));
  const {out}=run(project,1200);
  assert.match(text(out),/no answer/);assert.doesNotMatch(text(out),/LED O/);
 });
 test('a frame typed for the virtual node reaches both boards; a reset board joins the bus again',()=>{
  const {project}=applyLectureExample('wired-can-stm32');
  const {out,session,other}=run(project,2200,(s,t)=>{
   if(t===600)assert.equal(s.inject('101 01','can:node'),6);
   if(t===1000)s.circuit.drivers[0].reset();
  });
  // The F103 took the node's 0x101 as a command too (an extra LED ON), and after its reset it answers again.
  assert.ok((text(out).match(/LED ON/g)||[]).length>=2);
  const after=out.slice(out.findIndex(l=>/HAL 프로그램을 시작했습니다/.test(l))+1).join('');
  assert.match(text(out),/ack/);assert.ok(other.session.hal.can.devs.get('CAN1'),'the reset board started its CAN again');
  assert.ok(session.canOutput.filter(l=>l.startsWith('102 ')).length>=3,after);
 });
});
