// DS3231 RTC (Analog Devices/Maxim DS3231 datasheet) and the AT24C32 EEPROM of the ZS-042 module (32 Kbit, 2-byte word
// address, 32-byte page). The clock keeps its registers as written and adds the seconds counted since; a module with its
// backup battery starts at the PC's local time. The state is in Rust (rust/stm-core/src/devices.rs, feature 62 stage 7).
import {rustExports as wasm} from './rust-core.js';
import {owns} from './emu/core.js';
import {input,output} from './rust-lists.js';

/** Register file and clock of one DS3231. `now`: the wall clock (ms) the run starts at. */
export function resetDs3231(now=Date.now()){
 const d=new Date(now),s={};
 Object.defineProperty(s,'_ptr',{value:owns(s,'stm_rtcdev_free',wasm.stm_rtcdev_new(d.getSeconds(),d.getMinutes(),d.getHours(),d.getDate(),d.getMonth()+1,d.getFullYear(),d.getDay()+1))});return s;
}
/** Clock time in seconds (local time written as UTC) at `micros` of the run. */
export const ds3231Time=(s,micros)=>wasm.stm_rtcdev_time(s._ptr,micros);
/** A burst write: the register pointer, then registers from it on (00h-12h, wrapping). */
export function writeDs3231(s,bytes,micros){input(bytes);return wasm.stm_rtcdev_write(s._ptr,bytes.length,micros)!==0;}
export function readDs3231(s,count,micros,temperature){wasm.stm_rtcdev_read(s._ptr,count,micros,Number(temperature)||0);return [...output()];}

// AT24C32: 4096 bytes, erased to FFh. A write sets the 12-bit word address, then fills one 32-byte page (wrapping).
export function resetEeprom(){const e={};Object.defineProperty(e,'_ptr',{value:owns(e,'stm_eeprom_free',wasm.stm_eeprom_new())});return e;}
export function writeEeprom(e,bytes){input(bytes);return wasm.stm_eeprom_write(e._ptr,bytes.length)!==0;}
export function readEeprom(e,count){wasm.stm_eeprom_read(e._ptr,count);return [...output()];}
