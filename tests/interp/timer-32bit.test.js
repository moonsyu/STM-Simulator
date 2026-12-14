// The 32-bit timers (TIM2, TIM5 of the STM32F446RE) on the built-in interpreter with a period, counter or compare value
// that has its top bit set. The firmware emulator took such a value as negative (fixed in 1.63.53); this is the same
// check for the interpreter's own timer model.
import test from 'node:test';
import assert from 'node:assert/strict';
import {blankProject} from '../../src/project.js';
import {generateHal,validateMcu} from '../../src/mcu-config.js';
import {SimulationSession} from '../../src/session.js';

function run(tim,body,loop='',ms=400,nvic=false){
 const p=blankProject();
 p.mcu.pins={};p.mcu.peripherals={TIM2:{enabled:true,prescaler:15999,...tim}};if(nvic)p.mcu.nvic.TIM2_IRQn={enabled:true,priority:0};p.mcu=validateMcu(p.mcu);
 p.code=generateHal(p.mcu,{minimal:true}).replace('/* USER CODE BEGIN 0 */','/* USER CODE BEGIN 0 */\nstatic int ticks;').replace('  /* USER CODE BEGIN 2 */','  /* USER CODE BEGIN 2 */\n  '+body).replace('    /* USER CODE BEGIN 3 */','    /* USER CODE BEGIN 3 */\n    '+loop);
 const out=[],s=new SimulationSession(p,{print:x=>out.push(x),warn:()=>{}});s.tick(0);for(let t=10;t<=ms;t+=10)s.tick(t);return out;
}
const r=String.raw;

test('TIM2 with the full 32-bit period counts up, with and without the update interrupt',()=>{
 // 1 kHz counter: 250 ms is 250 counts.
 assert.deepEqual(run({period:4294967295},r`HAL_TIM_Base_Start(&htim2); HAL_Delay(250); printf("%lu %lu %d\n", __HAL_TIM_GET_AUTORELOAD(&htim2), __HAL_TIM_GET_COUNTER(&htim2), __HAL_TIM_GET_FLAG(&htim2, TIM_FLAG_UPDATE) != RESET);`),['4294967295 250 0']);
 // With the interrupt on, at the full timer clock (16 MHz: the period is 268 s) — the case that hung the emulator.
 assert.deepEqual(run({period:4294967295,prescaler:0},r`HAL_TIM_Base_Start_IT(&htim2); HAL_Delay(250); printf("%lu %d\n", __HAL_TIM_GET_COUNTER(&htim2), ticks);`,'',400,true),['4000000 0']);
 // The interpreter's own limit — an interrupt period of an hour at most — is an error message, not a hang.
 assert.throws(()=>run({period:4294967295},r`HAL_TIM_Base_Start_IT(&htim2);`,'',50,true),/인터럽트 주기 범위/);
});

test('a counter and a period with the top bit set keep their value; the update comes at the wrap',()=>{
 assert.deepEqual(run({period:4294967295},r`HAL_TIM_Base_Start(&htim2); __HAL_TIM_SET_COUNTER(&htim2, 0x90000000); HAL_Delay(100); printf("%lu\n", __HAL_TIM_GET_COUNTER(&htim2) - 0x90000000);`),['100']);
 assert.deepEqual(run({period:4294967295},r`HAL_TIM_Base_Start(&htim2); __HAL_TIM_SET_AUTORELOAD(&htim2, 0x80000000); __HAL_TIM_SET_COUNTER(&htim2, 0x7fffff00); HAL_Delay(100); printf("%lu %lu\n", __HAL_TIM_GET_AUTORELOAD(&htim2), __HAL_TIM_GET_COUNTER(&htim2) - 0x7fffff00);`),['2147483648 100']);
 // 100 counts below the top: after 250 ms the counter has wrapped once.
 assert.deepEqual(run({period:4294967295},r`HAL_TIM_Base_Start(&htim2); __HAL_TIM_SET_COUNTER(&htim2, 0xffffff9c); HAL_Delay(250); printf("%lu %d\n", __HAL_TIM_GET_COUNTER(&htim2), __HAL_TIM_GET_FLAG(&htim2, TIM_FLAG_UPDATE) != RESET);`),['150 1']);
});
