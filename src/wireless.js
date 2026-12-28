// Wireless UART modules: HC-05 / HC-06 Bluetooth SPP and the ESP-01 with ESP8266 AT firmware. A board talks to its module
// over a real UART (same net, same baud). The modules, the air between them and what is outside the circuit (a phone, a
// router with a PC on it, an MQTT broker and a web server behind it) are in Rust (rust/stm-core/src/air.rs, feature 62
// stage 7). Here: the modules' pins in the solved circuit, which TXD a line reaches, and handing what they send to the boards.
//
// Model terminals of every module: p1 VCC, p2 GND, p3 TXD, p4 RXD, then p5 EN / CH_PD, p6 STATE / RST.
import {CATALOG_TABLES} from './catalog-tables.js';
import {rustExports as wasm,rustFn,rustPure} from './rust-core.js';
import {input,output} from './rust-lists.js';
import {owns} from './emu/core.js';
// ROUTER, PC, INTERNET, WIRELESS_DEFAULTS and WIRELESS_BAUDS are rust/stm-core/src/data/wireless.json (feature 62).
export const {ROUTER,PC,INTERNET,WIRELESS_DEFAULTS,WIRELESS_BAUDS}=CATALOG_TABLES;
export const topicMatches=rustPure('wireless_topic_matches');

/** A module of the circuit: what the Rust side keeps of it, asked when it is read. */
class Module{
 constructor(hub,part,index){this.hub=hub;this.part=part;this.id=part.id;this.name=part.name||part.id;this.kind=part.catalogVariant==='esp01-wifi-8'?'wifi':'bluetooth';this.index=rustFn('wireless_module',hub._ptr,{id:this.id,name:this.name,variant:part.catalogVariant,index,baud:part.baud,role:part.role??'slave',btPin:String(part.btPin??'1234')});this.text='';}
 get uartBaud(){return wasm.stm_air_module(this.hub._ptr,this.index,0);}
 get powered(){return wasm.stm_air_module(this.hub._ptr,this.index,1)!==0;}
 get state(){return rustFn('wireless_describe',this.hub._ptr,this.index);}
 get input(){return this.state.input;}
 get role(){return this.state.role;}
 get btPin(){return this.state.btPin;}
 get at(){return this.state.at;}
 get enabled(){return this.state.enabled;}
 get peer(){const p=this.state.peer;return p==null?null:p<0?this.hub.phone:this.hub.list[p];}
 status(){return this.state.status;}
}

/**
 * One per run, shared by every board session of the circuit. `primary` is the main board's session: its solved circuit
 * powers the modules. Each board joins as a port that receives what a module sends on its TXD.
 */
export class WirelessHub{
 constructor(primary){
  this._ptr=owns(this,'stm_air_free',wasm.stm_air_new());this.primary=primary;this.modules=new Map();this.list=[];this.ports=new Map();this.phone={name:'스마트폰',kind:'phone'};
  this.addPort('main',primary);
 }
 addPort(key,session){this.ports.set(key,session);session.wireless=this;if(session.buses)session.buses.wireless=this;}
 parts(){return this.primary.project.components.filter(p=>p.type==='wireless');}
 module(part){
  let m=this.modules.get(part.id);if(m)return m;
  m=new Module(this,part,this.parts().findIndex(p=>p.id===part.id));this.modules.set(part.id,m);this.list[m.index]=m;return m;
 }
 /** The modules of the circuit now; the Rust side gets their order and what is set on the parts. */
 all(){const all=this.parts().map(p=>this.module(p));input(all.flatMap(m=>[m.index,m.part.baud,Number(m.part.airLoss)||0]));wasm.stm_air_parts(this._ptr);return all;}
 /** Carries out what happened in a call, in order: the trace view's lines, and bytes on the modules' TXD, which every board whose enabled UART RX is on that net receives. */
 flush(report){
  if(!wasm.stm_air_waits(this._ptr))return;
  for(const [kind,...x]of rustFn('wireless_events',this._ptr)){
   if(kind===0)this.primary.buses?.trace?.({micros:x[1],protocol:x[0],message:x[2]});
   else if(kind===1)report?.(x[0]);
   else{const [index,baud,flat]=x,frames=[];for(let i=0;i<flat.length;i+=2)frames.push({value:flat[i+1],at:flat[i]});for(const session of this.ports.values())session.wirelessRx?.(this.list[index],frames,baud);}
  }
 }
 /** The serial monitor's side of the outside world (`phone:<module id>`, `pc`, `broker`). */
 outsideInput(target,text,at){this.all();try{return rustFn('wireless_input',this._ptr,target,String(text),at);}finally{this.flush();}}
 outsideOutput(target){return rustFn('wireless_output',this._ptr,target);}
 /** Bytes on a UART TX line, delivered to the modules whose RXD is on that net (`wired(partId)`). */
 transmit(frames,baud,wired,report=()=>{}){
  if(!this.parts().length)return 0;
  const on=this.all().map(m=>wired(m.id)?1:0);input([...on,...frames.flatMap(f=>[f.at,f.value])]);
  const count=wasm.stm_air_transmit(this._ptr,baud);this.flush(report);return count;
 }
 /** Bytes on a module's TXD. */
 emit(module,bytes,at){rustFn('wireless_emit',this._ptr,module.index,bytes,at);this.flush();}
 /** Advances with the main board's circuit. */
 advance(micros,result,source){
  if(source!==this.primary||!result||result.fault)return;
  const all=this.all();if(!all.length)return;const pin=(m,n)=>result.voltage(`part:${m.id}:p${n}`)??NaN,volts=all.map(m=>[pin(m,1),pin(m,2),pin(m,5),pin(m,6)]);
  input(volts.flat());const events=wasm.stm_air_advance(this._ptr,micros),shown=[...output()];if(events)this.flush();
  all.forEach((m,i)=>{const flags=shown[i],powered=(flags&1)!==0,[vcc,gnd]=volts[i];if(flags&8)m.text=m.status();m.part.linked=(flags&2)!==0;
   result.parts[m.id]={...result.parts[m.id],voltage:(vcc||0)-(gnd||0),current:0,power:0,powered,on:powered,status:m.text,led:(flags&4)!==0};});
 }
}
/** The interpreter's receive side: bytes reach the UARTs of a board whose RX shares the module's TXD net. */
export function deliverToBuses(session,module,frames,baud){
 const buses=session.hal?[...session.hal.serials.values()].map(c=>c.bus):[session.buses];
 for(const bus of buses){
  const u=bus.uart;if(!u.ready||!bus.same(bus.pin(u.rx),`part:${module.id}:p3`))continue;
  if(u.baud!==baud){bus.report(session.runtime,'UART',`RX 무시 · ${module.name}은 ${baud} baud인데 받는 쪽은 ${u.baud} baud`);continue;}
  if(!bus.deliver(frames))throw new Error('UART 수신 버퍼가 가득 찼습니다.');
  for(const f of frames)session.runtime.event(f.at/1000,()=>{});
 }
}
