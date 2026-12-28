// Names and small fields the Pinout & Configuration window shows in several places.
import {familyProfile} from '../mcu-family.js';

export const PULL_NAMES={NOPULL:'No pull-up and no pull-down',PULLUP:'Pull-up',PULLDOWN:'Pull-down'};
export const EDGE_NAMES={RISING:'External Interrupt Mode with Rising edge trigger detection',FALLING:'External Interrupt Mode with Falling edge trigger detection',CHANGE:'External Interrupt Mode with Rising/Falling edge trigger detection'};
export const MODE_NAMES={OUTPUT_PP:'Output Push Pull',OUTPUT_OD:'Output Open Drain',INPUT:'Input mode',ANALOG:'Analog mode',AF_PP:'Alternate Function Push Pull',AF_OD:'Alternate Function Open Drain'};
export const RESET_PIN={function:'Reset',pull:'NOPULL',edge:'RISING',label:'',initial:0};
// System Core › SYS: the NUCLEO's ST-LINK talks SWD, so Debug is Serial Wire (PA13/PA14) and the HAL time base is SysTick.
const SYS_PINS={PA13:'SYS_JTMS-SWDIO',PA14:'SYS_JTCK-SWCLK'};
export const sysSignal=(config,pin)=>SYS_PINS[pin]&&['Reset','Reserved',undefined].includes(config.pins[pin]?.function)?SYS_PINS[pin]:null;
export const DEBUG_MODES=['No Debug','Trace Asynchronous Sw','JTAG (4 pins)','JTAG (5 pins)','Serial Wire'];
// F1: TX and RX of a USART move together with its AFIO remap, so choosing one moves the other to the same group.
export function alignSerialRemap(config,id,pin){
  const option=familyProfile(config.family).remaps?.[id]?.find(o=>Object.values(o.pins).includes(pin));if(!option)return;
  for(const [signal,target]of Object.entries(option.pins)){
    if(target===pin)continue;const fn=`${id}_${signal}`,current=Object.keys(config.pins).find(p=>config.pins[p].function===fn),free=!config.pins[target]||config.pins[target].function==='Reset';
    // CK only follows when it is in use (synchronous mode); TX/RX partners are moved, or added when missing.
    if(signal==='CK'&&!current)continue;
    if(current&&current!==target&&free){config.pins[target]={...config.pins[current]};config.pins[current]={...config.pins[current],function:'Reset',label:''};}
    else if(!current&&free)config.pins[target]={function:fn,pull:'NOPULL',edge:'FALLING',initial:0,label:''};
  }
}
export const numberInput=el=>el.value.trim()===''?NaN:Number(el.value);
export const numberText=value=>Number.isFinite(value)?value:'';
