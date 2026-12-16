// CAN0 of an FSP project on the built-in interpreter (feature 40): the emulator's CAN0 model with its virtual node
// (src/emu/ra6e1/can.js), with the interpreter's clock and events behind it. The driver, R_CAN_* function by function as
// FSP r_can.c has them, is on the Rust side (rust/stm-core/src/interp/fsp/can.rs, feature 62): it reaches the model
// through the functions of `canHost`.
import {Can,CAN_EVENT} from './emu/ra6e1/can.js';

// The events of the three interrupts the driver takes, by their number there.
const EVENTS=[CAN_EVENT.ERROR,CAN_EVENT.MAILBOX_RX,CAN_EVENT.MAILBOX_TX];

/** Methods of FspAdapter (fsp-interp.js) for CAN0. */
export const CAN_METHODS={
 // The CAN0 model and its node; module stop (MSTPCRB b2) is the adapter's `canStopped`.
 canDev(r){
  if(!this.canHw){
   const self=this,soc={r,mstp:{peek:()=>self.canStopped===false?0:1<<2},clock:{pclkb:this.pclkb},nowUs:()=>soc.r?.microTime??0,
    after:(us,fn)=>{soc.r.event((soc.r.microTime+us)/1000,fn);return null;},raiseEvent:ev=>{const n=EVENTS.indexOf(ev);if(n>=0)soc.r._list(217,n);}};
   this.canHw=new Can(soc);if(this.canKeep)this.canHw.node.output=this.canKeep;
  }
  if(r)this.canHw.soc.r=r;return this.canHw;
 },
 /** What the driver on the Rust side asks of the model. */
 canHost(r){return {'can0.read':(off,size)=>this.canDev(r).read(off,size)>>>0,'can0.write':(off,v,size)=>{this.canDev(r).write(off,v,size);},'can0.stop':on=>{this.canStopped=!!on;}};},
 /** A line the serial monitor sends to the virtual CAN node (session.js inject). */
 canSend(text,r){return this.config.peripherals?.CAN0?.enabled?this.canDev(r).node.send(text):0;},
 canOutput(){return this.canHw?.node.output??this.canKeep??[];}
};
