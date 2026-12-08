// The CAN bus of an STM32 circuit and its virtual node (feature 65), for both engines (hal-can.js on the built-in
// interpreter, firmware-session.js on the emulator).
//
// A controller (CAN1 / CAN2) is on a bus when a powered CAN transceiver part has its CAN-TX (pin 3) on the controller's
// TX pin and its CAN-RX (pin 4) on the RX pin. Two controllers share a bus when their transceivers' CANH (pin 5) are one
// net and their CANL (pin 6) another. The virtual node is on every bus a transceiver makes: it acknowledges what it
// hears, keeps it as lines for the serial monitor ("CAN 가상 노드"), and puts the lines typed there on the bus. A
// controller without a transceiver reaches nobody.
import {parseCanLine,formatCanFrame} from './emu/ra6e1/can.js';

const OUTPUT_LINES=1000;
const word=(d,at)=>((d[at]??0)|((d[at+1]??0)<<8)|((d[at+2]??0)<<16)|((d[at+3]??0)<<24))>>>0;
/** A frame of the bxCAN model ({tir, ide, rtr, stid, exid, dlc, tdlr, tdhr}) as the node writes one ({id, extended,
 *  remote, dlc, data}). */
export function plainFrame(f){
 const data=[];for(let i=0;i<Math.min(8,f.dlc);i++)data.push(((i<4?f.tdlr:f.tdhr)>>>(8*(i&3)))&0xff);
 return {id:f.ide?((f.stid<<18)|f.exid)>>>0:f.stid,extended:!!f.ide,remote:!!f.rtr,dlc:f.dlc,data:f.rtr?[]:data};
}
/** The node's frame as the model takes one. */
export function modelFrame(f){
 const rtr=f.remote?2:0,tir=f.extended?(((f.id<<3)>>>0)|4|rtr)>>>0:(((f.id<<21)>>>0)|rtr)>>>0;
 return {tir,ide:f.extended?1:0,rtr:f.remote?1:0,stid:tir>>>21,exid:(tir>>>3)&0x3ffff,dlc:f.dlc,tdlr:word(f.data,0),tdhr:word(f.data,4)};
}

export class CanBus{
 /** `buses`: the circuit's BusDevices; `pinOf(id, role)`: the pin of an instance's RX or TX signal, or undefined. */
 constructor(buses,pinOf){this.buses=buses;this.pinOf=pinOf;this.output=[];this.sent=new Map();}
 /** The powered transceiver part wired to an instance's TX and RX pins, or undefined. */
 transceiver(id){
  const b=this.buses,tx=this.pinOf(id,'TX'),rx=this.pinOf(id,'RX');if(!tx||!rx)return undefined;
  return b.project.components.find(p=>p.type==='catalog_can'&&b.powered(p)&&b.same(b.terminal(p,3),b.pin(tx))&&b.same(b.terminal(p,4),b.pin(rx)));
 }
 /** Whether two transceivers are on one bus (CANH with CANH, CANL with CANL). */
 sameBus(a,c){const b=this.buses;return !!a&&!!c&&a!==c&&b.same(b.terminal(a,5),b.terminal(c,5))&&b.same(b.terminal(a,6),b.terminal(c,6));}
 /** Whether the controllers `a` and `b` hear each other. */
 linked(a,b){return this.sameBus(this.transceiver(a),this.transceiver(b));}
 /** A frame controller `id` put on its bus: the node hears it (and acknowledges). False without a transceiver. */
 hear(id,frame){
  const t=this.transceiver(id);if(!t)return false;
  const f=plainFrame(frame),n=(this.sent.get(id)??0)+1;this.sent.set(id,n);
  this.output.push(formatCanFrame(f));if(this.output.length>OUTPUT_LINES)this.output.splice(0,this.output.length-OUTPUT_LINES);
  Object.assign(t.catalogState??={},{transmitted:n,errors:0,lastId:f.id,lastData:f.data,loopback:false});
  return true;
 }
 text(frame){return formatCanFrame(plainFrame(frame));}
 /** A line typed for the node: its frame as the model takes one, or null when the line is not a frame. */
 parse(text){const f=parseCanLine(text);return f?{frame:modelFrame(f),text:formatCanFrame(f)}:null;}
}
