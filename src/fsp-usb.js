// The USB device port of an FSP project on the built-in interpreter (feature 41): the emulator's USBFS model with its PC
// (src/emu/ra6e1/usbfs.js), with the interpreter's clock and events behind it. The driver, R_USB_* function by function as
// FSP r_usb_basic.c and the peripheral driver under it have them, is on the Rust side
// (rust/stm-core/src/interp/fsp/usb.rs, feature 62): it reaches the model through the functions of `usbHost`.
import {UsbFs} from './emu/ra6e1/usbfs.js';

// The number the driver has for the event USBFS_INT.
const INTERRUPT=3;

/** Methods of FspAdapter (fsp-interp.js) for the USB device port. */
export const USB_METHODS={
 // The USBFS model and its PC; module stop (MSTPCRB b11) is the adapter's `usbStopped`.
 usbDev(r){
  if(!this.usbFs){
   const self=this,soc={r,mstp:{peek:()=>self.usbStopped===false?0:1<<11},nowUs:()=>soc.r?.microTime??0,
    after:(us,fn)=>{soc.r.event((soc.r.microTime+us)/1000,fn);return null;},raiseEvent:()=>{soc.r._list(217,INTERRUPT);}};
   this.usbFs=new UsbFs(soc);if(this.usbKeep)this.usbFs.host.output=this.usbKeep;
  }
  if(r)this.usbFs.soc.r=r;return this.usbFs;
 },
 /** What the driver on the Rust side asks of the model. */
 usbHost(r){return {'usbfs.read':(off,size)=>this.usbDev(r).read(off,size)>>>0,'usbfs.write':(off,v,size)=>{this.usbDev(r).write(off,v,size);},'usbfs.stop':on=>{this.usbStopped=!!on;}};},
 /** The bytes the serial monitor sends to the device (session.js inject). */
 usbSend(bytes,r){return this.config.peripherals?.USB?.enabled?this.usbDev(r).host.send(bytes):0;},
 usbOutput(){return this.usbFs?.host.output??this.usbKeep??[];}
};
