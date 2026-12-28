import {rustTable} from './rust-core.js';
// STM32F446 DMA1/DMA2 streams and the peripheral DMA paths of the HAL interpreter.
// The streams, the checks of a handle, the transfer engine and the peripheral paths are in Rust
// (rust/stm-core/src/interp/haldma.rs, halbus.rs, halcore.rs, halpwm.rs; feature 62).
// Transfers take peripheral time (UART byte frames, ADC conversions, SPI/I2C clocks, timer periods)
// and move data into / out of the user's C arrays item by item.
// RM0390 tables 28/29: request -> [stream, channel] options.
export const DMA_REQUESTS=rustTable('hal_dma_requests');
export class HalDma{
 constructor(hal){this.hal=hal;this.bound=null;}
 // The streams of this adapter on the Rust side of the runtime.
 bind(r){const hal=this.hal;if(this.bound===r)return;this.bound=r;r._list(100,0,0,String(hal.config.family),!!hal.f1,hal.clocks?.hclk??hal.config.timerClockHz);}
 invoke(name,args,r){
  if(name==='HAL_DMA_IRQHandler')return this.hal.drain(r,r._one(103,0,0,args[0]));
  if(name==='HAL_DMA_PollForTransfer')return r._drive(()=>r._spawn(102,...args));
  return null;
 }
 call(name,args,r){
  if(!/^(__)?HAL_DMA_|^__HAL_RCC_DMA[12]_CLK_ENABLE$/.test(name))return undefined;
  const answer=r._list(101,0,0,name,...args);return answer.length?answer[0]:undefined;
 }
 // UART reception through DMA is fed by arriving bytes (halbus.rs).
 poll(r){if(this.hal.serials.size)r._list(184,0,0);}
}
