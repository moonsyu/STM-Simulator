// Byte-addressed view of interpreter arrays (little-endian, element size from the declared type),
// used by DMA/DCMI/SD so a uint32_t frame buffer can be filled byte by byte like real SRAM.
// The code is in Rust (rust/stm-core/src/interp/bytes.rs; feature 62): this file is what the JavaScript callers import.
// `r` is the runtime (src/runtime.js); a buffer is an array, a pointer or a text.
export function elementSize(r,ptr){return r._one(70,0,0,ptr);}
export function byteLength(r,ptr){return r._one(71,0,0,ptr);}
export function readBytes(r,ptr,offset,count){return r._list(72,offset,count,ptr);}
export function writeBytes(r,ptr,offset,bytes){r._numbers(73,offset,0,ptr,bytes);}
// Element access with a DMA data width (1/2/4 bytes).
export function readElement(r,ptr,index,width){return r._one(74,index,width,ptr);}
export function writeElement(r,ptr,index,width,value){r._list(75,index,width,ptr,value);}
export function checkRange(r,ptr,bytes,label){r._list(76,bytes,0,ptr,String(label));}
