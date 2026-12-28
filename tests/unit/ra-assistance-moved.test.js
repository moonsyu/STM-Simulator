// The Developer Assistance list of an FSP project moved to Rust in 1.63.82 (feature 62 stage 8). Compared here with the
// JavaScript it replaces (helpers/ra-assistance-before-move.js): every FSP example and configurations put together at random.
import test from 'node:test';
import assert from 'node:assert/strict';
import {raAssistance} from '../../src/ra-assistance.js';
import {raAssistance as before} from './helpers/ra-assistance-before-move.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';
import {validateRaMcu} from '../../src/ra-config.js';

const same=(mcu,label)=>assert.equal(JSON.stringify(raAssistance(mcu)),JSON.stringify(before(mcu)),label);
test('every FSP example',()=>{for(const e of RA_EXAMPLES){same(e.mcu(),e.id);same(validateRaMcu(e.mcu()),e.id+' validated');}});
test('configurations put together at random',()=>{
 let seed=5;const below=n=>{seed=(seed*1103515245+12345)&0x7fffffff;return (seed>>8)%n;},pick=list=>list[below(list.length)];
 const ids=['SCI0','SCI3','SCI9','GPT0','GPT1','AGT0','ADC0','IIC0','IIC1','SPI0','SPI1','WDT','IWDT','RTC','FLASH','LPM','ELC','USB','CAN0','TRANSFER10','TRANSFER2','TRANSFER0','TRANSFER1','DAC'];
 for(let i=0;i<400;i++){
  const mcu={pins:{},peripherals:{}};
  for(const pin of ['P205','P408','P400','P111','P015','P914'])if(below(2))mcu.pins[pin]={function:pick(['IRQ','GPIO_Output','GPIO_Input']),label:pick(['LED','',undefined]),callback:pick(['cb','',undefined])};
  for(const id of ids)if(below(2))mcu.peripherals[id]={enabled:below(5)>0,mode:pick(['SPI','PWM','SLAVE','DEEP',undefined]),callback:pick(['cb','',undefined]),reset:pick(['NMI','RESET']),bgo:!!below(2),ioKeep:!!below(2),driver:pick(['DMAC','DTC']),activation:pick(['SOFTWARE','ADC0_SCAN_END','IRQ1']),transferTx:pick(['TRANSFER0','TRANSFER2','']),transferRx:pick(['TRANSFER1','TRANSFER0',null])};
  same(mcu,'#'+i);
 }
 same(undefined,'no configuration');same({},'an empty one');
});
