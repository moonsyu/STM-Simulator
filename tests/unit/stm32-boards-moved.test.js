// The board names, a board's parts, the HAL constants and the session's small questions that moved to Rust (feature 62
// stage 7: stm32-boards.js, hal.js, uart-text.js, session.js, firmware-session.js) against what the JavaScript did.
import test from 'node:test';
import assert from 'node:assert/strict';
import {rustFn,rustExports as wasm} from '../../src/rust-core.js';
import {input,output} from '../../src/rust-lists.js';
import {HAL_CONSTANTS,halConstantsFor} from '../../src/hal.js';
import {viewMapper} from '../../src/stm32-boards.js';

let seed=7;const next=n=>{seed=seed*48271%2147483647;return seed%n;},pick=list=>list[next(list.length)];
test('the constants of a family: the F103RB has none of the F4-only names',()=>{
 assert.equal(Object.keys(HAL_CONSTANTS).length,919);assert.equal(Object.keys(halConstantsFor('STM32F103RB')).length,700);
 assert.equal(HAL_CONSTANTS.GPIO_AF7_USART2,7);assert.equal(HAL_CONSTANTS.TIM_CHANNEL_3,8);assert.equal(HAL_CONSTANTS.SPI_BAUDRATEPRESCALER_64,5);assert.equal(HAL_CONSTANTS.EOF,-1);
 const f1=halConstantsFor('STM32F103RB');assert.equal(f1.GPIO_AF7_USART2,undefined);assert.equal(f1.DMA2_Stream0,undefined);assert.equal(f1.RCC_PLL_MUL9,7<<18);assert.equal(f1.GPIO_SPEED_FREQ_HIGH,3);
 assert.equal(halConstantsFor('STM32F446RE'),HAL_CONSTANTS);
});
test('LABEL_Pin names, except those the sources define',()=>{
 const defined=(sources,label)=>sources.some(text=>new RegExp(`^[ \\t]*#[ \\t]*define[ \\t]+${label}_(?:Pin|GPIO_Port)\\b`,'m').test(text)),labels=['LED','LED_2','BTN','A1'];
 for(let i=0;i<3000;i++){
  const line=()=>pick(['',' ','\t'])+pick(['#','# ','//#',''])+'define'+pick([' ','\t ',''])+pick(labels)+pick(['_Pin','_GPIO_Port','_Pin2','_pin','_Pin_x',''])+pick([' GPIO_PIN_5','(x)','','.']);
  const sources=Array.from({length:next(3)},()=>Array.from({length:next(4)},line).join(pick(['\n','\r\n','\r']))),pins={};for(const pin of ['PA5','PB12','PC13','PH0'])if(next(3))pins[pin]={function:'GPIO_Output',...(next(4)?{label:pick(labels)}:{})};
  const was=Object.fromEntries(Object.entries(pins).filter(([,p])=>p.label&&!defined(sources,p.label)).flatMap(([pin,p])=>[[p.label+'_Pin',1<<Number(pin.slice(2))],[p.label+'_GPIO_Port','GPIO'+pin[1]]]));
  assert.deepEqual(rustFn('hal_label_constants',pins,sources),was,JSON.stringify({sources,pins}));
 }
});
test('the parts a board drives and the pins that are wired',()=>{
 for(let i=0;i<1500;i++){
  const net=()=>'n'+next(14),nets=n=>Array.from({length:n},net),parts=Array.from({length:next(7)},(_,k)=>['p'+k,nets(next(4))]),supplies=nets(next(3)),own=nets(3),other=nets(next(5));
  const list=parts.map(([id,n])=>({id,nets:n.filter(x=>!supplies.includes(x))})),reach=pins=>{const all=new Set(pins),seen=new Set();let grew=true;while(grew){grew=false;for(const p of list)if(!seen.has(p.id)&&p.nets.some(n=>all.has(n))){seen.add(p.id);for(const n of p.nets)all.add(n);grew=true;}}return seen;};
  const mine=reach(own),theirs=reach(other);assert.deepEqual(new Set(rustFn('stm32_owned',{supplies,own,other,parts})),new Set([...mine].filter(id=>!theirs.has(id))));
  const pins=Array.from({length:8},(_,k)=>['P'+k,net()]),roots=nets(4),board=['P'+next(9)],count=new Map();for(const [,r]of pins)count.set(r,(count.get(r)||0)+1);
  assert.deepEqual(rustFn('connected_pins',{roots,pins,board}),pins.filter(([p,r])=>roots.includes(r)||count.get(r)>1||board.includes(p)).map(([p])=>p));
 }
});
test('the parity bit of a byte and what an I2S part hears',()=>{
 for(let i=0;i<4000;i++){const b=next(256),bits=pick([8,9]),odd=next(2),n=bits-1,payload=b&((1<<n)-1);let ones=0;for(let k=0;k<n;k++)ones+=(payload>>k)&1;assert.equal(wasm.stm_parity_frame(b,bits,odd),payload|((odd?(ones&1)^1:ones&1)<<n));}
 for(let i=0;i<300;i++){
  const raw=Array.from({length:next(200)},()=>pick([next(65536),0,65535,32768])),rate=pick([8000,16000,44100]),signed=n=>n&0x8000?n-65536:n,samples=[];
  for(let k=0;k+1<raw.length;k+=2)samples.push(Math.round((signed(raw[k])+signed(raw[k+1]))/2));
  const crossings=samples.reduce((n,v,k)=>n+(k>0&&Math.sign(v)!==Math.sign(samples[k-1])?1:0),0);
  input(raw);wasm.stm_i2s_heard(rate);const [frequency,rms,...heard]=output();
  assert.deepEqual(heard.map(v=>v+0),samples.map(v=>v+0));assert.equal(frequency,rate*crossings/2/samples.length);assert.equal(rms,Math.sqrt(samples.reduce((s,n)=>s+n*n,0)/samples.length)/32768);
 }
});
test('a net seen from another board and back',()=>{
 const map=viewMapper('d1');for(const name of ['board:CN7:1','signal:PA5','signal:GND','drive:PB3','part:r1:a','signal:d2.PA5'])assert.equal(map(map(name)),name);
 assert.equal(map('signal:PA5'),'signal:d1.PA5');assert.equal(map('board:CN7:1'),'devboard:d1:CN7:1');
});
