// The I2C and SPI devices of the parts catalog. Their registers, memories and screens are in Rust
// (rust/stm-core/src/devices.rs, feature 62 stage 7): the state objects here are faces of them, and these functions read
// the settings of the part and write what the circuit solver and the screen need (p.catalogState).
import {rustExports as wasm} from './rust-core.js';
import {owns} from './emu/core.js';
import {input,output} from './rust-lists.js';
import {LCDController} from './lcd.js';
import {sdCardFor} from './sdcard.js';
import {receiveWs2812} from './rgb-color.js';
import {resetDs3231,writeDs3231,readDs3231,resetEeprom,writeEeprom,readEeprom} from './ds3231.js';
// DS3231 parts: the Adafruit breakout and the ZS-042 module (with its AT24C32 EEPROM at 0x57).
export const DS3231_PARTS=new Set(['ds3231-8','ds3231-zs042-10']);

/** The device kinds of devices.rs. */
export const KIND={sht31:0,mpu6050:1,oled:2,tft:3,matrix:4,registers:5,ads1115:6,mcp4725:7,ov2640:8,hat:9,sd:10,ws2812:11,urm09:12};
const FIELDS=['display','invert','all','remap','flip','startLine','offset','contrast','sleep','test','intensity','scan','cameraBank'];
const FLAGS=new Set(['display','invert','all','remap','flip','sleep','test']);
const SCREENS={[KIND.oled]:['display','invert','all','remap','flip','startLine','offset','contrast'],[KIND.tft]:['display','invert','sleep'],[KIND.matrix]:['display','test','intensity','scan'],[KIND.ov2640]:['cameraBank']};
const RAM={[KIND.oled]:()=>[Uint8Array,1024],[KIND.tft]:()=>[Uint16Array,128*160],[KIND.matrix]:()=>[Uint8Array,8]};
/** Gives a state object its device on the Rust side and the fields the screen code reads of it. */
export function deviceState(s,kind){
 const ptr=owns(s,'stm_dev_free',wasm.stm_dev_new(kind));Object.defineProperty(s,'_ptr',{value:ptr});
 for(const name of SCREENS[kind]||[]){const what=FIELDS.indexOf(name);Object.defineProperty(s,name,{enumerable:true,get:FLAGS.has(name)?()=>wasm.stm_dev_get(ptr,what)!==0:()=>wasm.stm_dev_get(ptr,what)});}
 // The picture memory as it is now: read it before the program runs on.
 if(RAM[kind])Object.defineProperty(s,'ram',{enumerable:true,get(){const [Type,n]=RAM[kind]();return new Type(wasm.memory.buffer,wasm.stm_dev_ram(ptr,0),n);}});
 if(kind===KIND.ov2640)Object.defineProperty(s,'cameraBanks',{enumerable:true,get:()=>[0,1].map(b=>new Uint8Array(wasm.memory.buffer,wasm.stm_dev_ram(ptr,b),256).slice())});
 return s;
}
const decoder=new TextDecoder();
/** The flags of a call that did not fail: 1 taken, 2 the screen changed, 4 the device resets itself, 8 output. */
export function did(code){
 if(code!==-1)return code;
 const e=wasm.stm_dev_error();throw new Error(decoder.decode(new Uint8Array(wasm.memory.buffer,Number(e&0xffffffffn),Number(e>>32n))));
}
export function writeDevice(s,bytes,micros,p=[]){input(bytes);return did(wasm.stm_dev_write(s._ptr,bytes.length,micros,p[0]??0,p[1]??0,p[2]??0,p[3]??0));}
export function readDevice(s,count,micros,p=[]){return wasm.stm_dev_read(s._ptr,count,micros,...[0,1,2,3,4,5].map(i=>p[i]??0))<0?null:[...output()];}

const kindOf=id=>id==='ov2640-camera'?KIND.ov2640:id==='mcp4725-6'?KIND.mcp4725:id==='ads1115-10'?KIND.ads1115:id==='motor-driver-hat'?KIND.hat:id==='urm09-i2c-4'?KIND.urm09:id==='sd-storage-board'?KIND.sd:id?.startsWith('rgb-')?KIND.ws2812:id?.startsWith('oled-configurable')?KIND.oled:KIND.registers;
export function resetCatalogBus(p,s={}){
 const id=p.catalogVariant,kind=kindOf(id);s.version??=0;deviceState(s,kind);if(!('display' in s))s.display=false;
 if(id==='lcd-i2c-4'){s.lcd=new LCDController();s.lcd.powered=true;}
 if(DS3231_PARTS.has(id)){s.rtc=resetDs3231();if(p.eepromAddress)s.eeprom=resetEeprom();}
 p.catalogState??={};return s;
}
export function writeCatalogI2c(p,s,bytes,micros,result,address=p.address){
 const id=p.catalogVariant;if(!bytes.length)return true;s.version++;
 if(DS3231_PARTS.has(id))return s.eeprom&&address===p.eepromAddress?writeEeprom(s.eeprom,bytes):writeDs3231(s.rtc,bytes,micros);
 if(id==='lcd-i2c-4'){if(![0,0x40].includes(bytes[0]))return false;bytes.slice(1).forEach((value,i)=>s.lcd.receive(value,bytes[0]===0x40,micros+i*90));s.display=s.lcd.display;s.lcd.powered=true;return true;}
 const v=n=>result?.voltage(`part:${p.id}:p${n}`)??0,flags=writeDevice(s,bytes,micros,id==='ads1115-10'?[v(5),v(6),v(7),v(8)]:id==='motor-driver-hat'?[v(5)]:[]);
 if(flags&8){if(id==='mcp4725-6')p.catalogState.voltage=output()[0];else p.catalogState.outputs=[...output()];}
 return (flags&1)!==0;
}
export function readCatalogI2c(p,s,count,micros,address=p.address){
 if(DS3231_PARTS.has(p.catalogVariant))return s.eeprom&&address===p.eepromAddress?readEeprom(s.eeprom,count):readDs3231(s.rtc,count,micros,p.temperature??25);
 return readDevice(s,count,micros,[p.distance??100]);
}
// SPI-mode SD cards and WS2812 LEDs (three SPI bits a bit) answer here; other parts of the catalog give 0xFF.
export function transferCatalogSpi(p,s,value){
 const send=card=>did(wasm.stm_dev_transfer(s._ptr,value,0,card));
 // The card is opened when the device first needs it (-3: nothing was taken yet).
 let flags=send(p.catalogState?.sd?.disk.id??-1);if(flags===-3)flags=send(sdCardFor(p).disk.id);
 const [back,grb]=output();
 if(flags&8){if(p.catalogVariant==='sd-storage-board')sdCardFor(p).dirty=true;else receiveWs2812(s,grb);s.version++;}
 return back;
}
