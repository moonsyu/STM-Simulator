// FSP examples for the FPB-RA6E1 (Renesas RA6E1): hal_entry.c code with the pin settings it needs, as e² studio
// projects for the board are written (hal_data.h instances, R_IOPORT_*, R_ICU_*, R_BSP_SoftwareDelay). The examples are
// in Rust (rust/stm-core/src/data/examples/ra.json; feature 62 stage 8); settings and circuits are handed out as copies.
import {rustTable} from './rust-core.js';
import {RA_USB_DESCRIPTOR_FILE,RA_USB_DESCRIPTOR_C} from './ra-usb-descriptor.js';

const SOURCES={[RA_USB_DESCRIPTOR_FILE]:RA_USB_DESCRIPTOR_C};
export const RA_EXAMPLES=Object.freeze(rustTable('ra_examples').map(({mcu,circuit,files,...e})=>Object.freeze({...e,
 mcu:()=>structuredClone(mcu),
 ...(circuit?{circuit:()=>structuredClone(circuit)}:{}),
 ...(files?{files:()=>files.map(name=>({name,text:SOURCES[name]}))}:{})})));
export const raExample=id=>RA_EXAMPLES.find(e=>e.id===id);
