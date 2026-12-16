// The FSP stand-in header and compileFsp on the Rust side (rust/stm-core/src/fspc.rs) against the JavaScript they were
// (helpers/fsp-prelude-before-move.js): the same text for random configurations, the same program, the same refusal.
import test from 'node:test';
import assert from 'node:assert/strict';
import {compileFsp,fspPrelude,FSP_ALIASES} from '../../src/fsp-interp.js';
import * as before from './helpers/fsp-prelude-before-move.js';
import {validateRaMcu,raDefaultMcu,RA_LPM_WAKE_BITS,RA_LPM_CANCEL_BITS,RA_ELC_EVENTS,RA_ELC_PERIPHERALS} from '../../src/ra-config.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';
import {rustFn} from '../../src/rust-core.js';
import {prepProbe} from '../../src/hal-source.js';

const run=f=>{try{return {value:f()};}catch(error){return {message:error.message,location:error.location??null};}};
function same(source,files,mcu,label){
 const now=run(()=>compileFsp(source,files,mcu)),was=run(()=>before.compileFsp(source,files,mcu));
 assert.deepEqual(now,was,label);return 'value' in was;
}
function rng(seed){let s=seed>>>0;return ()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}

test('the examples compile to the same program',{timeout:300000},()=>{
 let good=0;
 for(const e of RA_EXAMPLES)if(same(e.code,e.files?.()??[],e.mcu(),e.id??e.title))good++;
 assert.ok(good>=RA_EXAMPLES.length-1,`${good} of ${RA_EXAMPLES.length}`);
 assert.deepEqual(FSP_ALIASES,before.FSP_ALIASES);
});

test('the stand-in header is the same text for changed settings of the examples',{timeout:300000},()=>{
 const r=rng(7501),pick=list=>list[Math.floor(r()*list.length)],configs=[raDefaultMcu(),...RA_EXAMPLES.map(e=>e.mcu())];
 // What no example sets up: SPI on an SCI channel beside the RSPI, and an I²C slave.
 const own=(pins,peripherals)=>{const m=raDefaultMcu();Object.assign(m.pins,Object.fromEntries(Object.entries(pins).map(([pin,signal])=>[pin,{function:'Peripheral',signal}])));return {...m,peripherals};};
 const iicPins=Object.fromEntries(Object.entries(RA_EXAMPLES.map(e=>e.mcu()).find(m=>m.peripherals?.IIC0).pins).filter(([,p])=>/^IIC0/.test(p.signal??'')).map(([pin,p])=>[pin,p.signal]));
 const spi=own({P109:'SCI9_TXD',P110:'SCI9_RXD',P111:'SCI9_SCK'},{SCI9:{enabled:true,mode:'SPI',bitrate:2000000,cpol:1,cpha:1,bitOrder:'MSB',callback:'sci_spi9_callback',priority:10}});
 const slave=own(iicPins,{IIC0:{enabled:true,mode:'SLAVE',rate:'STANDARD',slave:0x30,callback:'i2c_slave0_callback',priority:9}});
 for(let i=0;i<4;i++)configs.push(spi,slave);
 // Each setting takes another value of its kind; a configuration the checks refuse is left out (the checks have their
 // own comparison), so what is left goes through every branch of the text.
 const TEXTS={mode:['PERIODIC','PWM','SINGLE','CONTINUOUS','SLEEP','DEEP_SLEEP','STANDBY','DEEP','NORMAL','REPEAT','BLOCK','REPEAT_BLOCK'],trigger:['RISING','FALLING','BOTH','LOW'],rate:['STANDARD','FAST','FASTPLUS'],
  bitOrder:['MSB','LSB'],ssl:['SSL0','SOFT','NONE'],clockSource:['LOCO','SUBCLOCK'],idMode:['STANDARD','EXTENDED'],type:['RECEIVE','TRANSMIT'],driver:['DTC','DMAC'],srcMode:['FIXED','INCREMENTED','DECREMENTED','OFFSET'],destMode:['FIXED','INCREMENTED','DECREMENTED','OFFSET'],repeatArea:['SOURCE','DESTINATION'],irq:['END','EACH'],reset:['NMI','RESET'],power:['DEEPCUT0','DEEPCUT1','DEEPCUT3']};
 const change=(v,key,depth=0)=>{
  if(Array.isArray(v)){
   if(key==='wake')return Object.keys(RA_LPM_WAKE_BITS).filter(()=>r()<.2);
   if(/^cancel/.test(key))return Object.keys(RA_LPM_CANCEL_BITS).filter(()=>r()<.2);
   return v.map(x=>r()<.3?change(x,key,depth+1):x);
  }
  if(v&&typeof v==='object'){const out={...v};for(const k of Object.keys(out))if(k==='callback'&&r()<.4)out[k]=out[k]?'':'some_callback';else if(k==='trigger'&&r()<.5)out[k]='SOFTWARE';else if(r()<(depth<2?.3:.25))out[k]=change(out[k],k,depth+1);return out;}
  if(typeof v==='boolean')return r()<.5;
  if(typeof v==='number')return pick([v,v+1,v*2,Math.max(0,v-1),Math.floor(r()*16)]);
  if(typeof v==='string'&&TEXTS[key])return pick(TEXTS[key]);
  return v;
 };
 const seen=new Set(),lines=new Set();
 for(let i=0;i<9000;i++){
  const base=pick(configs),mcu={...base,peripherals:{}};
  // Stacks of two examples together, a few settings of one stack changed at a time.
  const all={...base.peripherals,...(r()<.5?pick(configs).peripherals:{})};
  for(const [k,v]of Object.entries(all))if(r()<.8)mcu.peripherals[k]=r()<.5?change(v,k,1):v;
  if(mcu.peripherals.ADC0&&r()<.3)mcu.peripherals.ADC0={...mcu.peripherals.ADC0,mode:'CONTINUOUS',trigger:'SOFTWARE'};
  let config;try{config=validateRaMcu(mcu);}catch{continue;}
  const was=run(()=>before.fspPrelude(config)),now=run(()=>fspPrelude(config));
  if(was.value!==now.value){const a=was.value?.split('\n')??[was.message],b=now.value?.split('\n')??[now.message],n=a.findIndex((l,k)=>l!==b[k]);assert.equal(b[n],a[n],`configuration ${i}, line ${n+1}`);}
  seen.add(was.value);for(const l of was.value?.split('\n').slice(0)??[])lines.add(l);
 }
 const text=[...lines].join('\n');
 assert.ok(seen.size>400,`${seen.size} different texts`);
 const missing=Object.entries({dtc:/dtc_extended_cfg_t \w+ =/,dmac:/dmac_extended_cfg_t \w+ =/,elc:/elc_cfg_t g_elc_cfg = /,pwm:/mode = TIMER_MODE_PWM/,agt:/agt_instance_ctrl_t \w+;/,continuous:/mode = ADC_MODE_CONTINUOUS/,slave:/i2c_slave_cfg_t \w+ =/,spi:/spi_extended_cfg_t \w+ = \{ \.spi_clksyn/,sciSpi:/sci_spi_extended_cfg_t \w+ =/,wdt:/wdt_cfg_t \w+ =/,rtc:/rtc_cfg_t \w+ =/,lpm:/lpm_cfg_t \w+ =/,flash:/flash_cfg_t \w+ =/,usb:/usb_cfg_t \w+ =/,can:/can_cfg_t \w+ =/,noCallback:/cycle_end_ipl = \(BSP_IRQ_DISABLED\)/}).filter(([,pattern])=>!pattern.test(text)).map(([what])=>what);
 assert.deepEqual(missing,[],'parts of the text no configuration reached');
 assert.ok(Object.keys(RA_ELC_EVENTS).length&&Object.keys(RA_ELC_PERIPHERALS).length);
});

const H=(name,text)=>({name,text});
test('project text: aliases, shadowed headers, folders that are not read, and refusals',()=>{
 const mcu=raDefaultMcu(),ok=[
  ['#include "hal_data.h"\nFSP_CPP_HEADER\nvoid R_BSP_WarmStart(bsp_warm_start_event_t event);\nFSP_CPP_FOOTER\n/* FSP_HEADER */ // FSP_FOOTER\nconst char *s = "FSP_HEADER \\" IOPORT_CFG_CTRL";char c = \'"\';\nvoid hal_entry(void) { IOPORT_CFG_OPEN(&IOPORT_CFG_CTRL, &IOPORT_CFG_NAME); }\nBSP_CMSE_NONSECURE_ENTRY void f(void);void f(void) { }\n',[]],
  ['#include "hal_data.h"\n#include "board.h"\nint x = BOARD;\nvoid hal_entry(void) { R_PORT4->PODR = 1; x = R_PORT4->PIDR + R_ADC0 ->ADDR[0]; }\n',[H('src/board.h','#define BOARD 3\nint board_var;\n'),H('ra/fsp/x.c','#error'),H('ra_gen/main.c','int main(void) { }'),H('ra_cfg/y.h','#error'),H('script/z.c','#error'),H('src/r_usb_pcdc_descriptor.c','#error not read')]],
  ['/* 한글 주석 😀 */ #include "hal_data.h"\nvoid hal_entry(void) { }',[]],
  ['#include "hal_data.h"\r\nint R_LOCAL;\r\nvoid R_FN(void) { }\r\nvoid hal_entry(void) { R_LOCAL = 1; }\r\n',[H('src/a.c','#include "a.h"\nint fa(void) { return A; }\n'),H('src/a.h','#define A 1\n')]],
  // A header in the project's root: its globals are the project's, not the stand-in's.
  ['#include "hal_data.h"\n#include "board.h"\nvoid hal_entry(void) { board_var = 1; }\n',[H('board.h','int board_var;\n')]]
 ],bad=[
  ['#include "hal_data.h"\nint main(void) { return 0; }\nvoid hal_entry(void) { }\n',[]],
  ['#include "hal_data.h"\nvoid hal_entry(void) { int a = ; }\n',[]],
  ['#include "none.h"\nvoid hal_entry(void) { }\n',[]],
  ['void other(void) { }\n',[]],
  ['/* open',[]],
  ['#include "hal_data.h"\nvoid hal_entry(void) { @ }\n',[]],
  ['"open FSP_HEADER',[]],
  ['#include "a.h"\nvoid hal_entry(void) { }\n',[H('src/a.h','int a;\n\n# bad\n/* open')]],
  ['x'.repeat(300001),[]],
  ['void hal_entry(void) { }\n',Array.from({length:400},(_,i)=>H(`src/f${i}.c`,'int x;'))]
 ];
 for(const [i,[s,f]]of ok.entries())assert.ok(same(s,f,mcu,'good '+i),'good '+i);
 for(const [i,[s,f]]of bad.entries())assert.ok(!same(s,f,mcu,'bad '+i),'bad '+i);
 assert.ok(!same('void hal_entry(void) { }\n',[],{...mcu,pins:{P999:{mode:'input'}}},'a configuration the checks refuse'));
});

test('cut and changed sources reach the preprocessor as the same text',()=>{
 const r=rng(7502),e=RA_EXAMPLES.find(x=>(x.files?.()??[]).some(f=>/^src\//.test(f.name)))??RA_EXAMPLES[0],mcu=e.mcu(),files=e.files?.()??[];
 const bits=['"','\'','/*','*/','//','\\','\n','FSP_HEADER','_FSP_HEADER','FSP_HEADER2','IOPORT_CFG_CTRL','한','😀','R_X->','a.b','0x1FSP_FOOTER'];
 let seen=null;prepProbe.seen=(...args)=>{seen=args;};
 try{
  for(let i=0;i<300;i++){
   let text='';if(i%3===0){const a=Math.floor(r()*e.code.length);text=e.code.slice(a,a+Math.floor(r()*900));}
   for(let k=0;k<12;k++)text+=bits[Math.floor(r()*bits.length)]+(r()<.5?' ':'');
   if(!text.isWellFormed())continue;
   seen=null;run(()=>before.compileFsp(text,files,mcu));
   const [source,own,options]=seen,now=rustFn('fsp_sources',text,files,mcu);
   assert.equal(now[0],source,`text ${i}`);
   if(i<5)assert.deepEqual(now,[source,own,{...options,headers:[...options.headers]}]);
  }
 }finally{prepProbe.seen=null;}
});
