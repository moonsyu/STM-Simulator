// Feature 73: the .ioc the app exports is one STM32CubeMX keeps. CubeMX loads the exported Pinout in its script mode
// (no window) and generates an STM32CubeIDE project; the generated sources must hold the init functions of every
// peripheral of the Pinout and its settings (baud rate, timer prescaler and period, clock source and PLL).
// Needs STM_CUBEMX — the folder of an installed STM32CubeMX (with STM32CubeMX.exe and jre/) — and the STM32Cube FW_F1
// package in CubeMX's repository; skipped otherwise (CI has neither). CubeMX can still open a warning window for a file
// it has a remark about; the run is given up when its output stops (a window waits for a click).
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import {existsSync,openSync,closeSync,statSync} from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {spawn} from 'node:child_process';
import {blankProject} from '../../src/project.js';
import {applyHalExample} from '../../src/hal-examples.js';
import {exportProjectIoc} from '../../src/ioc-export.js';
import {validateMcu} from '../../src/mcu-config.js';

const mx=process.env.STM_CUBEMX,ready=!!mx&&existsSync(path.join(mx,'STM32CubeMX.exe'))&&existsSync(path.join(mx,'jre/bin/java.exe'));
const blank=()=>({...blankProject('STM32F103RB'),boardId:'nucleo-f103rb'});
const tree=(hz,clock)=>{const p=blank();p.mcu=validateMcu({...p.mcu,timerClockHz:hz,clock});return p.mcu;};
const pin=fn=>({function:fn,pull:'NOPULL',edge:'FALLING',label:'',initial:0});
const sync=family=>{const p=blankProject(family);Object.assign(p.mcu.pins,{PA9:pin('USART1_TX'),PA10:pin('USART1_RX'),PA8:pin('USART1_CK')});p.mcu.peripherals.USART1={enabled:true,baud:115200,mode:'synchronous',cpol:1,cpha:1,lastBit:1};return validateMcu(p.mcu);};
// CubeMX with its own Java and a script; ended when its log stops growing (a warning window would wait for a click).
async function cubemx(file,log){
 const out=openSync(log,'w'),child=spawn(path.join(mx,'jre/bin/java.exe'),['-jar','STM32CubeMX.exe','-q',file],{cwd:mx,stdio:['ignore',out,out],windowsHide:true});
 let done=false,size=0,since=Date.now();child.on('exit',()=>{done=true;});
 while(!done){await new Promise(r=>setTimeout(r,1000));const now=statSync(log).size;if(now!==size){size=now;since=Date.now();}if(Date.now()-since>120000){child.kill();break;}}
 closeSync(out);
 assert.ok(done,'CubeMX stopped answering: '+(await fs.readFile(log,'utf8')).split(/\r?\n/).filter(l=>/^config load/.test(l)).at(-1));
}
// name → [Pinout, what the generated sources must match]
const CASES={
 uart:[()=>applyHalExample(blank(),'uart').mcu,[/MX_USART2_UART_Init\(\);/,/huart2\.Init\.BaudRate = 9600;/,/PLLSource = RCC_PLLSOURCE_HSI_DIV2;/,/PLLMUL = RCC_PLL_MUL16;/,/SYSCLKSource = RCC_SYSCLKSOURCE_PLLCLK;/]],
 servo:[()=>applyHalExample(blank(),'ref_servo_3').mcu,[/MX_TIM2_Init\(\);/,/htim2\.Init\.Prescaler = 63;/,/htim2\.Init\.Period = 19999;/,/HAL_TIM_PWM_Init\(&htim2\)/]],
 i2c:[()=>applyHalExample(blank(),'ref_lcd_i2c_4').mcu,[/MX_I2C1_Init\(\);/,/hi2c1\.Init\.ClockSpeed = 100000;/]],
 adc_dma:[()=>applyHalExample(blank(),'adc_dma_scan').mcu,[/MX_ADC1_Init\(\);/,/MX_DMA_Init\(\);/,/SamplingTime = ADC_SAMPLETIME_239CYCLES_5;/,/hdma_adc1\.Init\.Mode = DMA_CIRCULAR;/]],
 encoder:[()=>applyHalExample(blank(),'ref_encoder_module_5').mcu,[/MX_TIM4_Init\(\);/,/HAL_TIM_Encoder_Init\(&htim4/]],
 exti:[()=>applyHalExample(blank(),'exti').mcu,[/GPIO_InitStruct\.Mode = GPIO_MODE_IT_FALLING;/,/HAL_NVIC_EnableIRQ\(EXTI15_10_IRQn\);/]],
 // A synchronous USART: its clock settings (CubeMX drops them when the list of the block names them after VirtualMode).
 sync:[()=>sync('STM32F103RB'),[/MX_USART1_Init\(\);/,/husart1\.Init\.CLKPolarity = USART_POLARITY_HIGH;/,/husart1\.Init\.CLKPhase = USART_PHASE_2EDGE;/,/husart1\.Init\.CLKLastBit = USART_LASTBIT_ENABLE;/]],
 hse72:[()=>tree(72e6,{sysclkSource:'PLLCLK',pllSource:'HSE',hsePrediv:1,pllMul:9,ahb:1,apb1:2,apb2:1,adcPrescaler:6}),[/HSEState = RCC_HSE_BYPASS;/,/PLLSource = RCC_PLLSOURCE_HSE;/,/PLLMUL = RCC_PLL_MUL9;/,/APB1CLKDivider = RCC_HCLK_DIV2;/]],
};

test('STM32CubeMX generates the init code of the exported Pinouts (F103RB)',{skip:ready?false:'STM_CUBEMX is not set to an STM32CubeMX folder',timeout:580000},async()=>{
 const base=await fs.mkdtemp(path.join(os.tmpdir(),'stm-mx-')),script=[];
 try{
  for(const [name,[mcu]] of Object.entries(CASES)){
   await fs.mkdir(path.join(base,name));const ioc=path.join(base,name,name+'.ioc');
   await fs.writeFile(ioc,exportProjectIoc(mcu(),name));script.push('config load '+ioc,'project generate');
  }
  const file=path.join(base,'run.mx'),log=path.join(base,'run.log');await fs.writeFile(file,script.join('\n')+'\nexit\n');
  await cubemx(file,log);
  for(const [name,[,wanted]] of Object.entries(CASES)){
   const src=path.join(base,name,'Core/Src');assert.ok(existsSync(path.join(src,'main.c')),name+': CubeMX generated no code');
   const all=(await Promise.all((await fs.readdir(src)).filter(n=>n.endsWith('.c')).map(n=>fs.readFile(path.join(src,n),'utf8')))).join('\n');
   for(const re of wanted)assert.match(all,re,name);
   // An STM32CubeIDE project beside the .ioc.
   assert.ok(existsSync(path.join(base,name,'.project'))&&existsSync(path.join(base,name,'.cproject')),name+': no CubeIDE project');
  }
 }finally{await fs.rm(base,{recursive:true,force:true}).catch(()=>{});}
});

// Loading and saving needs no firmware package, so the STM32F446RE is checked this way: what CubeMX writes back still
// has the block and its settings (1.63.54: the clock settings of a synchronous USART, and the DCMI of the camera
// example — its eleven lines are in the Pinout since then).
test('STM32CubeMX keeps the synchronous USART settings and the DCMI when it loads and saves the .ioc (F446RE)',{skip:ready?false:'STM_CUBEMX is not set to an STM32CubeMX folder',timeout:580000},async()=>{
 const base=await fs.mkdtemp(path.join(os.tmpdir(),'stm-mx-')),script=[];
 const cases={sync:sync('STM32F446RE'),camera:applyHalExample({...blankProject('STM32F446RE'),boardId:'nucleo-f446re'},'camera_tft').mcu};
 try{
  for(const [name,mcu] of Object.entries(cases)){await fs.writeFile(path.join(base,name+'.ioc'),exportProjectIoc(mcu,name));script.push('config load '+path.join(base,name+'.ioc'),'config saveas '+path.join(base,name+'-saved.ioc'));}
  const file=path.join(base,'run.mx');await fs.writeFile(file,script.join('\n')+'\nexit\n');
  await cubemx(file,path.join(base,'run.log'));
  const saved=async name=>(await fs.readFile(path.join(base,name+'-saved.ioc'),'utf8')).replace(/\\/g,'');
  const usart=(await saved('sync')).split(/\r?\n/);
  for(const line of ['USART1.VirtualMode=VM_SYNC','USART1.CLKPolarity=USART_POLARITY_HIGH','USART1.CLKPhase=USART_PHASE_2EDGE','USART1.CLKLastBit=USART_LASTBIT_ENABLE','PA8.Mode=Synchronous'])assert.ok(usart.includes(line),'sync: '+line);
  const camera=await saved('camera');
  assert.match(camera,/^Mcu\.IP\d+=DCMI$/m,'the DCMI is a block of the saved file');
  assert.match(camera,/^NVIC\.DCMI_IRQn=true:2:0/m);assert.match(camera,/MX_DCMI_Init-DCMI/,'its init function is in the list of functions');
  for(const [name,signal] of [['PA9','DCMI_D0'],['PC8','DCMI_D2'],['PB9','DCMI_D7'],['PB7','DCMI_VSYNC'],['PA4','DCMI_HSYNC'],['PA6','DCMI_PIXCLK']]){assert.ok(camera.includes(name+'.Signal='+signal),name);assert.ok(camera.includes(name+'.Mode=Slave_8_bits_External_Synchro'),name+' mode');}
  assert.match(camera,/^Mcu\.IP\d+=I2C2$/m);assert.match(camera,/^Mcu\.IP\d+=SPI1$/m);
 }finally{await fs.rm(base,{recursive:true,force:true}).catch(()=>{});}
});
