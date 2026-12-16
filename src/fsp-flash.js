// The data flash of an FSP project on the built-in interpreter (feature 39): the emulator's flash sequencer model
// (src/emu/ra6e1/flash.js) with the interpreter's clock and events behind it, and the flash as the program reads it
// through a pointer. The driver, R_FLASH_HP_* function by function as FSP r_flash_hp.c has them, is on the Rust side
// (rust/stm-core/src/interp/fsp/flash.rs, feature 62): it reaches the model through the functions of `flashHost`.
import {RaDataFlash,RA_DF_BASE,RA_DF_SIZE,RA_DF_WINDOW,dataFlashOutside} from './ra-data-flash.js';
import {Faci} from './emu/ra6e1/flash.js';
import {bytesValue} from './hal-stdio.js';

/** Methods of FspAdapter (fsp-interp.js): the adapter keeps the data flash (`dataFlash`) across resets. */
export const FLASH_METHODS={
 /** The data flash of this run: the project's saved contents at the start (session.js), kept across MCU resets. */
 flashStore(saved){return new RaDataFlash().apply(saved);},
 // The sequencer model, with the interpreter's clock, events and interrupts behind it.
 flashDev(r){
  if(!this.faciDev){
   const self=this,soc={r,dataFlash:this.dataFlash,nowUs:()=>soc.r?.microTime??0,sync(){},after:(us,fn)=>{soc.r.event((soc.r.microTime+us)/1000,fn);return null;},
    raiseEvent:ev=>{soc.r._list(217,ev);},flashWriteEnabled:()=>!!self.flashFwe,env:{warn:m=>soc.r?.warn(m)}};
   this.faciDev=new Faci(soc);this.faciDev.blankNoted=!!this.flashBlankNoted;
  }
  if(r)this.faciDev.soc.r=r;return this.faciDev;
 },
 /** What the driver on the Rust side asks of the model. */
 flashHost(r){
  const dev=()=>this.flashDev(r);
  return {'faci.read':(off,size)=>dev().read(off,size)>>>0,'faci.write':(off,v,size)=>{dev().write(off,v,size);},'faci.command':(v,size)=>{dev().command(v,size);},
   'faci.busy':()=>dev().busyUs(),'faci.finish':()=>{dev().finish();},'faci.enable':()=>{this.flashFwe=true;},'faci.dataRead':(at,size)=>{dev().dataRead(at,size);},
   'faci.bytes':(at,size)=>({kind:'initializer',values:[...this.dataFlash.bytes.subarray(at,at+size)]})};
 },
 // ---- (type *) address: the data flash as the program reads it through a pointer (session.js → runtime cast).
 // The cells are views of the contents (a store into one is ignored), one array per element type and phase; any other
 // address is left to the runtime.
 // An address in the 64 KB around the data flash gives a pointer too: an element there that is not all inside the data
 // flash (past its end, or crossing it) is a bus error on the chip — said as the emulator says it, then the run stops.
 memory(address,type,r){
  const at=(address>>>0)-RA_DF_BASE;if(!(at>=0&&at<RA_DF_WINDOW))return null;
  const elem=type==='void'?'uint8_t':type,size=r.typeSize(elem),phase=at%size,key=elem+'@'+phase;
  this.flashViews??=new Map();
  if(!this.flashViews.has(key)){
   const self=this,owner={alive:true},cells=[];
   // A store through the pointer (*p = v) goes nowhere, as on the chip: said once, and the program goes on.
   for(let o=phase;o+size<=RA_DF_SIZE;o+=size)cells.push({get value(){return self.flashRead(o,size,elem);},set value(v){void v;self.flashDev(self.runtime).assigned();},owner,dataType:elem});
   // `memory`: where the view's elements lie, so a pointer into it has an address (runtime.js memoryAddress).
   const base=RA_DF_BASE+phase;
   this.flashViews.set(key,{kind:'array',cells,memory:{base,size},outside:index=>{const message=dataFlashOutside(base+index*size,size);self.warnOnce(self.runtime,'flash-outside','[FLASH] '+message);return message;}});
  }
  return {kind:'pointer',array:this.flashViews.get(key),index:(at-phase)/size};
 },
 flashRead(at,size,type){
  const r=this.runtime,dev=this.flashDev(r);dev.dataRead(at,size);this.flashBlankNoted=!!dev.blankNoted;
  // A char (or a char member) read as ARM GCC has it: unsigned.
  return bytesValue(r,[...this.dataFlash.bytes.subarray(at,at+size)],type,r.globals,'memcpy',true);
 }
};
