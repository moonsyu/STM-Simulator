// The JavaScript side of the emulator core. The state of the CPU, the NVIC, the system control space and the memory
// is on the Rust side (rust/stm-core/src/emu, feature 62 stage 5), in the WebAssembly memory; the classes `Cpu`,
// `Scs`, `Nvic` and `Bus` keep their fields and methods: a field reads and writes that memory, a method calls an
// export. This file has what they share: the views of the memory, the fields, and what the Rust side asks back.
import {rustExports as wasm,rustTable,emuHost} from '../rust-core.js';

export {wasm};
export const LAYOUT=rustTable('emu_layout');

// The WebAssembly memory may grow (any call can allocate): a typed array over it is made again when it has.
let views=null;
function mem(){
 const buffer=wasm.memory.buffer;
 if(!views||views.buffer!==buffer)views={buffer,u8:new Uint8Array(buffer),i16:new Int16Array(buffer),i32:new Int32Array(buffer),u32:new Uint32Array(buffer),f64:new Float64Array(buffer)};
 return views;
}
const ARRAYS={u8:Uint8Array,i16:Int16Array,i32:Int32Array,u32:Uint32Array,f64:Float64Array};
/** A typed array (or DataView) over `count` items at `address`, kept by `owner` under `key` until the memory grows. */
export function viewOf(owner,key,Type,address,count){
 const buffer=wasm.memory.buffer,kept=owner._views??=new Map(),had=kept.get(key);
 if(had&&had.buffer===buffer)return had;
 const view=new Type(buffer,address,count);kept.set(key,view);return view;
}
/** Gives `proto` the fields of a layout (`{name: [offset, type, count]}`): each reads and writes the Rust state at
 *  `this._ptr + offset`. A field of more than one item is a typed array over them. */
export function defineFields(proto,fields){
 for(const [name,spec]of Object.entries(fields)){
  if(!Array.isArray(spec))continue;
  const [offset,type,count]=spec;
  if(count>1){Object.defineProperty(proto,name,{configurable:true,get(){return viewOf(this,name,ARRAYS[type],this._ptr+offset,count);}});continue;}
  const shift=type==='f64'?3:type==='i16'?1:type==='u8'?0:2,kind=type==='bool'?'u32':type;
  Object.defineProperty(proto,name,{configurable:true,
   get:type==='bool'?function(){return mem().u32[(this._ptr+offset)>>>2]!==0;}:function(){return mem()[kind][(this._ptr+offset)>>>shift];},
   set:type==='bool'?function(v){mem().u32[(this._ptr+offset)>>>2]=v?1:0;}:function(v){mem()[kind][(this._ptr+offset)>>>shift]=v;}});
 }
}
/** The Rust object at `ptr` is freed (by the export `free`) when `owner` is collected. */
const registry=typeof FinalizationRegistry==='function'?new FinalizationRegistry(([free,ptr])=>wasm[free](ptr)):null;
export function owns(owner,free,ptr){registry?.register(owner,[free,ptr]);return ptr;}

// What the Rust side asks back while one of its calls is under way: `current` is whose call it is — {bus, cpu,
// machine} of a machine (or of a Scs alone). Calls nest (a device read from inside a run may write an SCS register).
let current=null;
/** Runs `call` as a call of `host` (the answers below come from it). */
export function hosted(host,call){const before=current;current=host;try{return call();}finally{current=before;}}
let BusFault=null,CoreFault=null;
/** The fault classes of bus.js and cpu.js (those files import this one). */
export function faultClasses(bus,core){if(bus)BusFault=bus;if(core)CoreFault=core;}
// A fault a device access ends in goes back as a mark (the Rust side takes it as the result of the access); any
// other error leaves through the Rust call as it is.
export function faulted(e){
 if(BusFault&&e instanceof BusFault){wasm.stm_emu_fault(0,0,0,e.address>>>0,e.ifetch?1:0);return;}
 if(CoreFault&&e instanceof CoreFault){wasm.stm_emu_fault(1,e.exc,e.bits>>>0,e.addr===undefined||e.addr===null?0:e.addr>>>0,e.addr===undefined||e.addr===null?0:1);return;}
 throw e;
}
emuHost.read=(a,size)=>{try{return current.bus.slowRead(a,size)>>>0;}catch(e){faulted(e);return 0;}};
emuHost.write=(a,v,size)=>{try{current.bus.slowWrite(a,v,size);}catch(e){faulted(e);}};
// What a debugger reads outside flash and SRAM, without changing anything (-1: nothing can be read there).
emuHost.peek=(a,size)=>current?.bus?.peek(a,size,{allowSideEffects:false})??-1;
emuHost.bkpt=imm=>{const cpu=current?.cpu;return cpu&&cpu.onBkpt&&cpu.onBkpt(imm)?1:0;};
emuHost.wake=n=>{const cpu=current?.cpu;if(cpu&&cpu.onWake)cpu.onWake(n);};
emuHost.itm=(port,byte)=>{const m=current?.machine;if(m&&typeof m.onItm==='function')m.onItm(port,byte);};
emuHost.reset_request=()=>{const m=current?.machine;if(m&&m.requestReset)m.requestReset('SYSRESETREQ');};
emuHost.hclk=()=>{const m=current?.machine;return (m&&m.clock&&m.clock.hclk)||16e6;};
// The core reads or writes a register of a model on the Rust side by itself (bus.attach): the chip's timed events that
// are due run first, as its `sync()` did at the start of every access.
// A fault a timed event ends in is left for the core, as the fault of the access itself is.
emuHost.sync=()=>{try{current?.sync?.();}catch(e){faulted(e);}};
// The same at the end of a slice of `cpu.runSlices` (the tick of the chip's device): an error leaves as it is.
emuHost.tick=()=>{current?.sync?.();};
