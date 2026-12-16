// The C library of a running program: printf formatting, <string.h>, the text-to-number functions of <stdlib.h>,
// <ctype.h>, and memory as bytes. The code is in Rust (rust/stm-core/src/interp/stdio.rs; feature 62): this file is
// what the JavaScript callers import. `r` is the runtime (src/runtime.js).
import {rustFn,rustExact} from './rust-core.js';

/** Writes text and its terminating 0 into a char buffer (each cell checked against the array, as C would overrun it). */
export function writeCString(r,buffer,text){r._list(65,0,0,buffer,String(text));}
// The memory of a numeric buffer as bytes: each element little-endian in its own size (a float as its IEEE 754 bits).
export const numberBytes=(value,size,float)=>{const view=new DataView(new ArrayBuffer(8));if(float){if(size===4)view.setFloat32(0,value,true);else view.setFloat64(0,value,true);}else{view.setUint32(0,value>>>0,true);}return Array.from({length:size},(_,i)=>view.getUint8(i));};
/** The number an element of `size` bytes holds for these little-endian bytes (before the cell's own type is applied). */
export function bytesNumber(bytes,size,float){const view=new DataView(new Uint8Array([...bytes.slice(0,size),0,0,0,0,0,0,0,0]).buffer);return float?(size===4?view.getFloat32(0,true):view.getFloat64(0,true)):view.getUint32(0,true);}
/** The bytes of a number of `type` or of a structure value, as the C program has them in memory (little-endian). */
export function valueBytes(r,value,type,name='memcpy'){return r._list(62,0,0,value,type===undefined?'':String(type),name);}
/**
 * The value of `type` (a number, or a structure owned by `owner`) these bytes hold. `unsignedChar`: a char is read as
 * ARM GCC has it (unsigned) — the RA data flash read path (fsp-flash.js); elsewhere the interpreter's char is unchanged.
 */
export function bytesValue(r,bytes,type,owner,name='memcpy',unsignedChar=false){return r._one(63,0,0,String(type),owner,name,!!unsignedChar,...bytes);}
/** `n` bytes of the memory a pointer points at: numbers of any element size, or structures (R_FLASH_HP_Write's source). */
export const memoryBytes=(r,buffer,n,name)=>r._list(64,n,0,buffer,name);
const NAMES=new Set(['sprintf','snprintf','strcpy','strncpy','strcat','memset','memcpy','memmove','memcmp','sscanf','strchr','strrchr','strstr','strtol','strtoul','atof','strtod','strtof',
 'isdigit','isalpha','isalnum','isspace','isupper','islower','isxdigit','ispunct','isprint','toupper','tolower']);
/** sprintf / snprintf, <string.h>, the text-to-number functions of <stdlib.h> and <ctype.h>; undefined for other names. */
export function stringCall(name,args,r){
 if(!NAMES.has(name))return undefined;
 const answer=r._list(60,0,0,name,...args);return answer.length?answer[0]:undefined;
}
// %f / %e digits as C prints them: a value exactly between two digits rounds to the even one (2.5 → "2", 0.25 → "0.2"),
// where Number.prototype.toFixed picks the larger.
export function cFixed(v,precision){return Number.isFinite(v)?rustFn('c_fixed',v,precision):v.toFixed(precision);}
/** Like toExponential: "1.5e+4" (the caller pads the exponent to two digits). */
export function cExponential(v,precision){return Number.isFinite(v)?rustFn('c_exponential',v,precision):v.toExponential(precision);}
/** The text of a printf call: `args` are the format and its values. */
/** How a program's printf leaves it: 1 through its own _write, 2 through its own __io_putchar, 0 straight to the console
 *  (the generated __io_putchar that only calls ITM_SendChar: the same text, without a call per character). */
export function stdoutHook(program){const f=program.functions;return f._write?1:f.__io_putchar&&!JSON.stringify(f.__io_putchar).includes('ITM_SendChar')?2:0;}
export function formatPrintf(args,r){
 // Without a running program (a format and plain values): the same formatting, asked for by itself.
 if(typeof r?._one!=='function')return rustExact('c_printf',...args.map(value=>typeof value==='string'||typeof value==='number'||value===undefined||value===null||typeof value==='boolean'?value:r.format([value])));
 return r._one(61,0,0,...args);
}
