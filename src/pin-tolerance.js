// Input voltage limits of the STM32 pins on the NUCLEO headers, by I/O structure in the datasheet pin tables. The
// tables, the limits and the messages are on the Rust side (rust/stm-core/src/tolerance.rs, feature 62).
import {rustTable,rustPure,rustFn,rustExact} from './rust-core.js';

export const {VDD,TT_MAX,FT_MAX,VIN_MIN}=rustTable('pin_tolerance_tables');
const structure=rustPure('pin_structure');
/** I/O structure of a port pin: 'FT' (5 V tolerant), 'TTa' (3.3 V, analog) or 'TT' (3.3 V); null for a non-STM32 part. */
export const pinStructure=(family,pin)=>structure(family,pin);
/** The highest input voltage the pin takes as configured, with the reason for the message. */
export const pinLimit=(mcu,pin)=>rustFn('pin_limit',mcu?.family,mcu?.pins?.[pin]?.function,pin);
/** [{pin, label, endpoint, voltage, max, message}]: header pins whose solved voltage is outside the pin's rating. */
export function overVoltagePins(project,pins,voltageOf){
 const mcu=project?.mcu;if(!mcu)return [];
 // The voltage is asked for the pins that have a rating only, each pin once.
 const rows=[],seen=new Set();
 for(const p of pins){const pin=p.signal;if(seen.has(pin)||!structure(mcu.family,pin))continue;seen.add(pin);rows.push([p.id,pin,mcu.pins?.[pin]?.function,voltageOf(`signal:${pin}`)]);}
 return rows.length?rustExact('over_voltage_pins',mcu.family,rows):[];
}
