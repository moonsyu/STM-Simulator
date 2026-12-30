// The serial monitor keeps what was received: it piles up instead of only the last few lines staying, on every port the
// monitor shows; when it gets very long the oldest lines go, whole lines at a time.
import test from 'node:test';
import assert from 'node:assert/strict';
import {SimulationSession} from '../../src/session.js';
import {blankProject,validateProject} from '../../src/project.js';
import {generateHal,validateMcu,defaultMcu} from '../../src/mcu-config.js';
import {applyHalExample} from '../../src/hal-examples.js';
import {createStm32Drivers,connectStm32Drivers,newStm32Fields} from '../../src/stm32-boards.js';
import {bytesText,keepSerial,SERIAL_LIMIT} from '../../src/uart-text.js';

const pin=fn=>({function:fn,pull:'NOPULL',edge:'FALLING',label:'',initial:0});
const line=n=>`line ${String(n).padStart(4,'0')}: 0123456789012345678901234567\r\n`;
/** main.c that sends `line(0)`, `line(1)`, … on USART2, one each 5 ms. */
function program(){
 const p=blankProject();p.mcu=validateMcu({...defaultMcu(),pins:{PA2:pin('USART2_TX'),PA3:pin('USART2_RX')},peripherals:{USART2:{enabled:true,baud:115200}},nvic:{}});
 p.code=generateHal(p.mcu).replace(/ *uint8_t message\[\] = "HAL ready\\r\\n";\n *HAL_UART_Transmit\(&huart2, message, sizeof\(message\)-1, 100\);\n/,'')
  .replace(/    \/\* USER CODE BEGIN 3 \*\/\n[\s\S]*?    \/\* USER CODE END 3 \*\//,'    /* USER CODE BEGIN 3 */\n    static int n = 0;\n    printf("line %04d: 0123456789012345678901234567\\r\\n", n++);\n    HAL_Delay(5);\n    /* USER CODE END 3 */');
 return validateProject(p);
}

test('USART2 on the virtual COM port: the first line is still there after many',()=>{
 const s=new SimulationSession(program(),{print(){}});s.tick(0);for(let t=10;t<=500;t+=10)s.tick(t);
 const got=s.buses.vcpOutput,count=got.split('\r\n').length-1;
 assert.ok(count>=40,`${count} lines`);
 assert.equal(got.startsWith(Array.from({length:count},(_,i)=>line(i)).join('')),true,got.slice(0,80));
});

test('a USB-TTL part keeps what it received too',()=>{
 const p=applyHalExample(blankProject(),'uart_external'),s=new SimulationSession(p,{print(){}});let t=0;
 const run=ms=>{for(const end=t+ms;t<end;)s.tick(t+=10);};s.tick(0);run(30);
 const sent=Array.from({length:14},(_,i)=>line(i).replace('\r\n','.')).join('');
 for(const c of sent){assert.equal(s.inject(c,'USART1'),1);run(10);}
 assert.match(s.buses.received.get('demo'),/HAL UART ready/);assert.ok(s.buses.received.get('demo').endsWith(sent),s.buses.received.get('demo').slice(0,80));
});

test('another STM32 board keeps what it printed',()=>{
 const project=blankProject(),mine=program();project.surfaces.board={...project.surfaces.board,hidden:false};
 project.components.push({id:'stm2',type:'devboard',x:900,y:40,...newStm32Fields(project,'nucleo-f446re'),mcu:mine.mcu,code:mine.code});
 const s=new SimulationSession(validateProject(project),{print(){}});s.circuit.drivers=createStm32Drivers(s.project,{});s.buses.boards=()=>s.circuit.drivers;connectStm32Drivers(s);
 s.tick(0);for(let t=50;t<=2500;t+=50)s.tick(t);
 const got=s.circuit.drivers[0].output;assert.ok(got.length>8000,`${got.length} characters`);assert.match(got,/^\[USART2 TX\] line 0000: /);
});

test('the log has an end: the oldest lines go, never part of a line',()=>{
 let text='',sent=0;while(sent<6000){text=keepSerial(text+line(sent));sent++;assert.ok(text.length<=SERIAL_LIMIT);}
 assert.ok(text.length>=90000,`${text.length} characters stay`);
 assert.match(text,/^line \d{4}: /);assert.ok(text.endsWith(line(5999)));
 const first=Number(text.slice(5,9));assert.equal(text,Array.from({length:6000-first},(_,i)=>line(first+i)).join(''));
 // One line longer than all of it still ends with what came last; Korean text (UTF-8 bytes) counts by character code.
 const long=keepSerial('x'.repeat(SERIAL_LIMIT)+'end');assert.ok(long.length<SERIAL_LIMIT&&long.endsWith('end'));
 assert.equal(keepSerial('짧은 글'),'짧은 글');
});

test('bytes to text: any number of them',()=>{
 assert.equal(bytesText([72,105,0xff]),'Hi\xff');assert.equal(bytesText([]),'');
 assert.equal(bytesText(new Array(300000).fill(65)).length,300000);
});
