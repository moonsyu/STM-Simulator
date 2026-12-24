// The I2C / SPI devices of a circuit by part: what a program writes and reads reaches the device's model in Rust
// (rust/stm-core/src/devices.rs, feature 62 stage 7), whose state object here is `state(p)`.
import {resetCatalogBus,writeCatalogI2c,readCatalogI2c,transferCatalogSpi,deviceState,writeDevice,readDevice,did,KIND} from './catalog-buses.js';
import {rustExports as wasm} from './rust-core.js';
import {I2C_DEVICES,SPI_DEVICES} from './device-defs.js';
import {modulePowered,deviceTerminal} from './device-motion.js';

export class DeviceBuses{
 constructor(){this.states=new Map();this.revision=0;}
 state(p){
  if(!this.states.has(p.id))this.reset(p);
  return this.states.get(p.id);
 }
 reset(p){
  const s={version:++this.revision,powered:false};
  if(p.type.startsWith('catalog_')){resetCatalogBus(p,s);s.version=0;}else if(KIND[p.type]!==undefined)deviceState(s,KIND[p.type]);if(p.type==='matrix')s.selected=false;
  this.states.set(p.id,s);return s;
 }
 touch(s){s.version=++this.revision;}
 // What a call did to the device: it starts again, or its screen changed.
 applied(p,s,flags){if(flags&4)this.reset(p).powered=true;else if(flags&2)this.touch(s);return (flags&1)!==0;}
 writeI2c(p,bytes,micros,result,address=p.address){
  const s=this.state(p);if(!bytes.length)return true;if(p.type==='catalog_i2c')return writeCatalogI2c(p,s,bytes,micros,result,address);
  if(!['sht31','mpu6050','oled'].includes(p.type))return false;
  return this.applied(p,s,writeDevice(s,bytes,micros,[p.temperature,p.humidity]));
 }
 readI2c(p,count,micros,address=p.address){
  const s=this.state(p);
  if(p.type==='catalog_i2c')return readCatalogI2c(p,s,count,micros,address);
  if(!['sht31','mpu6050'].includes(p.type))return null;
  return readDevice(s,count,micros,[p.ax,p.ay,p.az,p.gx,p.gy,p.gz]);
 }
 transfer(p,value,result){
  const s=this.state(p),high=n=>(result.voltage(deviceTerminal(p,n))??0)>=2;
  if(p.type==='catalog_spi'){if(p.catalogVariant.startsWith('oled-configurable')){if(high(7))this.writeI2c({...p,type:'oled'},[high(6)?0x40:0,value],0);return 255;}return transferCatalogSpi(p,s,value);}
  if(p.type==='matrix')s.selected=true;else if(p.type!=='tft'||!high(7))return 255;
  this.applied(p,s,did(wasm.stm_dev_transfer(s._ptr,value,p.type==='tft'&&high(6)?1:0,-1)));return 255;
 }
 latchMatrix(s){if(did(wasm.stm_dev_latch(s._ptr,1))&2)this.touch(s);}
 update(project,result){
  for(const p of project.components){if(![...I2C_DEVICES,...SPI_DEVICES].includes(p.type))continue;
   const powered=modulePowered(p,result)&&(p.catalogVariant!=='ov2640-camera'||(result.voltage(deviceTerminal(p,5))??0)>2&&(result.voltage(deviceTerminal(p,6))??3.3)<.8);let s=this.state(p);
   if(!powered&&s.powered)s=this.reset(p);s.powered=powered;
   if(p.type==='tft'){
    const reset=(result.voltage(deviceTerminal(p,7))??0)<2;
    if(reset&&!s.resetHeld){s=this.reset(p);s.powered=powered;}s.resetHeld=reset;
   }
   if(p.type==='matrix'){
    const load=result.voltage(deviceTerminal(p,3));
    if(s.selected&&load!=null&&load>=2){if(powered)this.latchMatrix(s);s.selected=false;}
    if(load==null){wasm.stm_dev_latch(s._ptr,0);s.selected=false;}
   }
   const visible=powered&&(p.type==='matrix'?(s.display||s.test):s.display&&!s.sleep);
   Object.assign(result.parts[p.id]??={voltage:0,current:0,power:0},{powered,on:visible,device:s,visible,...(s.lcd?{lcd:s.lcd.snapshot(true)}:{})});
  }
 }
}
