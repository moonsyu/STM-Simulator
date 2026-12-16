// Renesas FSP projects (FPB-RA6E1) on the built-in C interpreter, without ARM GCC or FSP installed (feature 42).
// compileFsp() reads src/hal_entry.c with a stand-in for the generated headers (hal_data.h, common_data.h,
// bsp_pin_cfg.h, vector_data.h: the FSP types, enums and the instances RASC writes for the project's Pins and Stacks;
// rust/stm-core/src/fspc.rs, the types in src/data/fsp). FspAdapter runs the FSP calls on the circuit the way session.js
// runs HAL calls with HalAdapter.
// The drivers (R_IOPORT … R_USB, each as r_*.c of FSP 6.x has it), the interrupts with their priorities and the low power
// modes are on the Rust side beside the program (rust/stm-core/src/interp/fsp, feature 62). This file keeps what they
// reach: the pins, the UART, I²C and SPI lines of the circuit, the models of the RTC, the data flash, USB and CAN, the run
// log, and what stays across a reset.
import {programOf} from './parser.js';
import {rustFn} from './rust-core.js';
import {BusDevices} from './buses.js';
import {stdoutHook} from './hal-stdio.js';
import {validateRaMcu,raClockHz} from './ra-config.js';
import {LPM_PROTOCOL,LpmLog,lpmWakeLabel,lpmCancelLabel,lpmIrqLabel,lpmReason,lpmDeepDetail} from './ra-lpm.js';
import {exchangeFrame} from './emu/ra6e1/spi.js';
import {encodeSpiFrames} from './signals.js';
import {Rtc} from './emu/ra6e1/rtc.js';
import {FLASH_METHODS} from './fsp-flash.js';
import {USB_METHODS} from './fsp-usb.js';
import {CAN_METHODS} from './fsp-can.js';

/** Object-like macros of the FSP headers that stand for a name or for nothing (replaced in the project's text). */
export const FSP_ALIASES=Object.freeze(rustFn('fsp_tables').aliases);
/** The prelude's text for a checked RA configuration: types, the pin symbols and the Stacks instances of hal_data.c. */
export const fspPrelude=mcu=>rustFn('fsp_prelude',mcu);

/** An FSP project (src/hal_entry.c as `source`, its other sources as `files`) as an interpreter program. */
export function compileFsp(source,files=[],mcu){
 const made=rustFn('fsp_compile',source,files||[],mcu);
 if(made.failed){const error=new Error(made.failed.message);if(made.failed.location)error.location=made.failed.location;throw error;}
 const program=programOf(made.program);
 // The stand-in's own globals are hidden from the debugger's variables; the register blocks the code reaches
 // (R_PORT4->PODR) are names here, so the access stops with the reason.
 program.preludeNames=new Set(made.preludeNames);program.registers=made.registers;program.fsp=true;
 // FSP start-up (bsp startup + ra_gen/main.c): R_BSP_WarmStart at reset, after the clocks and after the C runtime,
 // then hal_entry().
 program.entry=[0,1,2].map(event=>({name:'R_BSP_WarmStart',args:[event],optional:true})).concat({name:'hal_entry'});
 return program;
}
/** Constants the session declares for an FSP program (its register block names). */
export const fspConstants=program=>Object.fromEntries((program.registers||[]).map(n=>[n,n]));

// RSTSR1 and RSTSR0 reset-cause flags (R7FA6E10F.h): the registers the interpreter lets the program read.
const RESET_STATUS=[['IWDTRF',0],['WDTRF',1],['SWRF',2]];
const RESET_STATUS0=[['PORF',0],['LVD0RF',1],['LVD1RF',2],['LVD2RF',3],['DPSRSTF',7]];
// A program reads the reset cause from R_SYSTEM->RSTSR1 (FSP has no API for it). Every other register access stays an
// error on the interpreter (it has no registers behind the names); this one is a read of state the interpreter keeps
// (handed over across a reset), so the reset-cause snippet and the WDT example run on both engines.
// Writing it (clearing a flag) is refused with the reason: the flags then would have two sources of truth.
// RSTSR0 (PORF, DPSRSTF: the restart after Deep Software Standby) is read the same way.
const RSTSR_READ_ONLY=name=>`R_SYSTEM->${name}: 내장 해석기는 리셋 원인 레지스터를 읽기만 합니다(쓰기로 플래그 지우기는 ARM GCC 실행에서). 다른 R_SYSTEM 레지스터는 ARM GCC 실행에서만 됩니다.`;
const list=values=>({kind:'initializer',values});

export class FspAdapter {
 constructor(mcu,buses,{session}={}){
  this.config=validateRaMcu(mcu);this.buses=buses;this.session=session;this.pclkb=raClockHz(this.config,'pclkb');
  // The UART lines by channel ('SCI9' → {bus}), and what was said once.
  this.serials=new Map();this.warned=new Set();
  // The reason of the reset this adapter's program ends with (session.js passes it on): PIN, WDT, IWDT, SYSRESETREQ,
  // DEEP_STANDBY; the pins Deep Software Standby holds (IOKEEP).
  this.resetCause=null;this.heldPins=null;this.rtcStopped=false;this.given=null;
  this.lowLog=new LpmLog(message=>this.buses?.trace?.({micros:this.runtime?.microTime??0,protocol:LPM_PROTOCOL,message}));
  // The RTC's calendar (the emulator's model, src/emu/ra6e1/rtc.js, read through its registers): it starts at power-on
  // from the stack's start time and, in its own power domain, goes on across a reset.
  this.hostTime=session?.hostTime??Date.now();this.rtcDev=null;
  // The data flash (fsp-flash.js): what the project saved from earlier runs; an MCU reset keeps it, the sequencer starts over.
  this.dataFlash=this.flashStore(session?.project?.dataFlash);this.faciDev=null;this.flashFwe=false;
 }
 // After a reset: the models that go on, the reset's cause with the causes before it (their flags stay until the program
 // clears them), and the pins a Deep Software Standby with IOKEEP holds. The pin reset starts over.
 inheritReset(old,runtime){
  this.rtcDev=old.rtcDev;this.hostTime=old.hostTime;this.dataFlash=old.dataFlash;this.flashBlankNoted=old.flashBlankNoted;
  // USB (feature 41): the PC's terminal keeps what it showed; the old device's host stops (the new one enumerates again).
  this.usbKeep=old.usbOutput?.();old.usbFs?.host.reset();
  // CAN (feature 40): the virtual node keeps what it showed; what was on the old board's bus is gone.
  this.canKeep=old.canOutput?.();old.canHw?.reset();
  // An RTC stopped for the mode (LOCO without its supply) counts again.
  if(old.rtcStopped)this.rtcDev?.start();
  this.given={cause:old.resetCause??''};
  if(old.resetCause==='PIN'||!old.heldPins)return;
  this.heldPins=old.heldPins;if(runtime)for(const [name,g]of this.heldPins)runtime.gpio[name]={...g};
 }
 // The drivers of this project on the Rust side of the runtime, with what they ask of this one.
 bindRust(r){
  this.runtime=r;if(this.bound===r)return;this.bound=r;
  Object.assign(r._hostFns,this.pinHost(r),this.lineHost(r),this.logHost(r),this.flashHost(r),this.canHost(r),this.usbHost(r));
  r._list(215,this.given?1:0,0,JSON.stringify(this.config),this.given?.cause??'');
  r._list(212,stdoutHook(r.program),0);
 }
 pinHost(r){
  const gpio=pin=>r.gpio[pin],changed=()=>{r.api.changed?.(r.microTime);};
  return {'pin.mode':(pin,mode)=>{r.call('pinMode',[pin,mode]);},'pin.write':(pin,level)=>{r.call('digitalWrite',[pin,level]);},'pin.read':pin=>r.call('digitalRead',[pin]),'pin.analog':pin=>{r.setPinMode(pin,'ANALOG');},
   'pin.output':(pin,openDrain,level)=>{r.call('pinMode',[pin,'OUTPUT']);gpio(pin).openDrain=!!openDrain;r.call('digitalWrite',[pin,level]);},
   'pin.isOutput':pin=>gpio(pin)?.mode==='OUTPUT','pin.level':pin=>r.inputLevel(pin),'pin.voltage':pin=>Number(r.api.voltage?.(pin)??0),'pin.pwmOff':pin=>{r.pwm.delete(pin);},'pin.pwm':(pin,part,hz)=>{this.pwm(r,pin,part,hz);},
   // An edge of an IRQn pin; `once`: only when nothing watches the pin yet.
   'pin.watch':(pin,mode,once)=>{if(once&&r.interrupts.has(pin))return;r.interrupts.set(pin,{mode,previous:r.inputLevel(pin),pending:false,callback:{host:()=>{r._list(223,0,0,pin);}}});},'pin.unwatch':pin=>{r.interrupts.delete(pin);},
   'pins.flush':()=>{for(const s of r.interrupts.values())if(s.pending&&s.callback?.host){s.pending=false;s.callback.host();}},'pins.changed':changed,
   'pins.hold':on=>{this.heldPins=on?new Map(Object.entries(r.gpio).map(([pin,g])=>{const copy={...g};delete copy.pwm;return [pin,copy];})):null;},
   // The hold ends: a pin the program has not set since (`written`) is in its reset state.
   'pins.release':(...written)=>{for(const pin of this.heldPins?.keys()??[])if(!written.includes(pin)){delete r.gpio[pin];r.pwm.delete(pin);}this.heldPins=null;},
   'adc.registers':index=>({kind:'pointer',array:this.adcRegisters(r),index})};
 }
 // A PWM output: high for `part` of each cycle. With the waveform option on, the pin toggles edge by edge as analogWrite
 // does; else it has its average voltage.
 pwm(r,pin,part,hz){
  r.pwm.delete(pin);
  if(part<=0||part>=1||!r.api.pwmEnabled||hz>2000){r.output(pin,3.3*part,part>0&&part<1?{duty:part,frequency:hz}:null);return;}
  const period=1000/hz,state={high:true};r.pwm.set(pin,state);r.output(pin,3.3);
  const edge=()=>{if(r.pwm.get(pin)!==state)return;state.high=!state.high;r.output(pin,state.high?3.3:0);r.event(r.microTime/1000+period*(state.high?part:1-part),edge);};r.event(r.microTime/1000+period*part,edge);
 }
 // The UART, I²C and SPI lines. Each SCI UART has its own line (BusDevices) to the circuit, like the HAL's extra USARTs;
 // the circuit's one I²C and one SPI engine play the channel that asks.
 uartLine(channel){
  const id='SCI'+channel;
  if(!this.serials.has(id)){const bus=new BusDevices(this.buses.project,this.buses.getResult,this.buses.trace);bus.uart.instance=id;bus.received=this.buses.received;bus.signals=this.buses.signals;bus.noise=this.buses.noise;bus.peers=(...x)=>this.buses.peers?.(...x);bus.wireless=this.buses.wireless;this.serials.set(id,{id,bus});}
  return this.serials.get(id);
 }
 lineHost(r){
  const bus=this.buses,line=channel=>this.uartLine(channel);
  return {'uart.open':(channel,rx,tx,baud)=>{const {bus}=line(channel);bus.call('Serial1.setPins',[rx,tx],r);bus.call('Serial1.begin',[baud],r);},'uart.close':channel=>{line(channel).bus.call('Serial1.end',[],r);},'uart.baud':channel=>line(channel).bus.uart.baud,
   'uart.write':(channel,byte)=>{const {id,bus}=line(channel);bus.call('Serial1.write',[r.array([byte]),1],r);r.api.uart?.({instance:id,direction:'TX',bytes:[byte],micros:r.microTime});},
   // The next byte that has come through the RX wire, with its errors (parity 8, framing 16).
   'uart.take':channel=>{
    const {id,bus}=line(channel),u=bus.uart;if(!(bus.call('Serial1.available',[],r)>0))return 0;
    const item=u.queue.find(x=>x.at<=r.microTime+1e-6),raw=bus.call('Serial1.read',[],r);if(raw<0)return 0;
    const f=bus.uartRx(raw,item.at-1e7/u.baud);r.api.uart?.({instance:id,direction:'RX',bytes:[f.value],micros:r.microTime});return list([f.value,(f.pe?8:0)|(f.fe?16:0)]);},
   'iic.select':(id,sda,scl,rate)=>{bus.i2cId=id;bus.call('Wire.begin',[sda,scl],r);bus.call('Wire.setClock',[rate],r);for(const p of [sda,scl])if(r.gpio[p])r.gpio[p].openDrain=true;},
   'iic.write':(address,bytes)=>{bus.call('Wire.beginTransmission',[address],r);for(const byte of bytes.values)bus.call('Wire.write',[byte],r);return bus.call('Wire.endTransmission',[],r)===0;},
   'iic.read':(address,count)=>bus.call('Wire.requestFrom',[address,count],r)===count?list(Array.from({length:count},()=>bus.call('Wire.read',[],r))):0,
   'spi.pins':(id,mosi,miso,sck)=>{bus.spiId=id;bus.call('SPI.setPins',[mosi,miso,sck],r);},'spi.exchange':(hz,cpol,cpha,lsbFirst,bits,frames)=>list(this.spiExchange(r,frames.values,{hz,cpol,cpha,lsbFirst:!!lsbFirst,bits})),
   // The RTC's registers.
   'rtc.read':(off,size)=>this.rtcModel(r).read(off,size),'rtc.write':(off,v,size)=>{this.rtcModel(r).write(off,v,size);},'rtc.ask':what=>Number(what==='alarmMatch'?this.rtcModel(r).alarmMatch():this.rtcModel(r)[what]),'rtc.matched':on=>{this.rtcModel(r).matched=!!on;},
   'rtc.running':()=>!!this.rtcDev?.running,'rtc.stop':()=>{this.rtcDev?.stop();},'rtc.fields':()=>{const x=this.rtcModel(r).fields();return list([x.s,x.m,x.h,x.wd,x.day,x.mon-1,x.y%100+100]);}};
 }
 // The frames of an SPI transfer, exchanged with the devices as the RA6E1 emulator gives them (exchangeFrame: whole bytes,
 // MSB byte first, bits reversed for LSB first); the logic analyzer gets the frames with their real length and bit order.
 // The circuit's noise, as encodeSpi gives it to the STM32 SPI: bit errors on MOSI reach the devices, bit errors on MISO
 // the receive buffer, and the clock line gets jitter and glitches.
 spiExchange(r,out,{hz,cpol,cpha,lsbFirst,bits}){
  const bus=this.buses,id=bus.spiId,count=out.length,t0=r.microTime;
  Object.assign(bus.spi,{ready:true,clock:Math.round(hz),cpol,cpha,lsbFirst});
  const soc={spiTransfer:(name,pins,byte)=>bus.spiRespond(byte,r)},noise=bus.noise?.active?bus.noise:null;
  const flip=v=>{if(noise)for(let k=0;k<bits;k++)if(noise.flip())v=(v^(1<<k))>>>0;return v;};
  const seen=out.map(flip),got=seen.map(value=>flip(exchangeFrame(soc,id,null,value,bits,{lsbFirst})>>>0)),lines=bus.spiLines();
  if(lines){
   const e=encodeSpiFrames(t0,seen.map((v,i)=>({tx:v,rx:got[i]})),{clockHz:hz,cpol,cpha,lsbFirst,bits,...(noise?{noise}:{})});
   bus.signals.write(lines+'.SCK',e.sck);bus.signals.write(lines+'.MOSI',e.mosi);if(bus.spi.miso)bus.signals.write(lines+'.MISO',e.miso);
   // This transfer's frame width and bit order for the decoder (the line's parameters are only the latest transfer's).
   bus.signals.span(lines+'.SCK',{fromUs:t0,toUs:e.endUs,bits,lsbFirst});
  }
  const hex=list=>list.slice(0,8).map(v=>v.toString(16).toUpperCase().padStart(Math.ceil(bits/4),'0')).join(' ')+(list.length>8?' …':'');
  bus.report(r,'SPI',`${id} · ${count} × ${bits}비트 · TX ${hex(out)} · RX ${hex(got)}`);
  return got;
 }
 warnOnce(r,key,message){if(this.warned.has(key))return;this.warned.add(key);r.warn(message);}
 // What is said and logged, and the calendar model.
 logHost(r){
  const label=mode=>mode==='DEEP'?lpmCancelLabel:lpmWakeLabel;
  return {'fsp.warn':(key,message)=>{this.warnOnce(r,key,message);},'fsp.print':line=>{r.api.print(line);},'fsp.trace':(protocol,message)=>{this.buses.trace?.({micros:r.microTime,protocol,message});},
   'fsp.callback':(name,args)=>{r.runCallback({name,args:[args]});},'fsp.cause':(cause,rtcStopped)=>{this.resetCause=cause;this.rtcStopped=!!rtcStopped;},
   'lpm.enter':(mode,us,names,deepcut,iokeep)=>{this.lowLog.enter(mode,us,{sources:names.values.map(label(mode)),detail:mode==='DEEP'?lpmDeepDetail(deepcut,iokeep):''});},
   'lpm.stuck':(mode,...reasons)=>{const said=[];for(let i=0;i<reasons.length;i+=2)said.push(reasons[i]?lpmReason(label(mode)(reasons[i]),reasons[i+1]):reasons[i+1]);this.lowLog.stuck(mode,said);},
   'lpm.wake':(mode,by,us,hold)=>{this.lowLog.wake(mode,mode==='DEEP'?lpmCancelLabel(by):lpmIrqLabel(by),us,{hold:!!hold});}};
 }
 rtcModel(r){
  if(!this.rtcDev){const p=this.config.peripherals?.RTC||{},soc={r,nowUs:()=>soc.r?.microTime??0,options:{rtcStart:p.start,hostTime:this.hostTime},listens:()=>false,raiseEvent(){},atUs:()=>null};this.rtcDev=new Rtc(soc);}
  if(r)this.rtcDev.soc.r=r;return this.rtcDev;
 }
 // ---- what the runtime and the session call
 // Program start (power-on or after a reset).
 declareGlobals(r){
  // R_SYSTEM (a register-block name the program uses) gets the type of the part the interpreter stands in for, so
  // R_SYSTEM->RSTSR1_b.WDTRF has a type in expressions.
  const sys=r.globals.cells.R_SYSTEM;if(sys){sys.dataType='pointer';sys.pointeeType='FSP_INTERP_SYSTEM';}
  this.bindRust(r);r._list(218);
 }
 // R_SYSTEM->RSTSR1 (and RSTSR1_b.IWDTRF / WDTRF / SWRF): a read-only cell holding the reset cause now.
 register(object,key){
  if(object==='R_ADC0'&&key==='ADDR')return {value:this.adcRegisters(this.runtime),owner:{alive:true},constant:true,readOnly:'R_ADC0->ADDR은 읽기 전용입니다.',dataType:'uint16_t'};
  if(object!=='R_SYSTEM')return null;
  const name=key.slice(0,6),cell=(value,dataType)=>({value,owner:{alive:true},constant:true,readOnly:RSTSR_READ_ONLY(name),dataType}),status=which=>this.status(which);
  if(key==='RSTSR1')return cell(status(0),'uint16_t');
  if(key==='RSTSR1_b')return cell({kind:'struct',type:'FSP_INTERP_RSTSR1_b',fields:Object.fromEntries(RESET_STATUS.map(([k,pos])=>[k,cell((status(0)>>pos)&1,'uint16_t')]))});
  // RSTSR0 (PORF, DPSRSTF) and DPSIFR0-3 (what cancelled Deep Software Standby) are the adapter's state itself, so they
  // are written as on the chip: writing 0 to a flag clears it, writing 1 leaves it.
  const live=(read,write,dataType)=>({get value(){return read();},set value(v){write(Number(v)>>>0);},owner:{alive:true},constant:false,dataType});
  if(key==='RSTSR0')return live(()=>status(1),v=>{this.setStatus(1,status(1)&v&0xff);},'uint8_t');
  if(key==='RSTSR0_b')return cell({kind:'struct',type:'FSP_INTERP_RSTSR0_b',fields:Object.fromEntries(RESET_STATUS0.map(([k,pos])=>[k,live(()=>(status(1)>>pos)&1,v=>{if(!(v&1))this.setStatus(1,status(1)&~(1<<pos));},'uint8_t')]))});
  const flag=/^DPSIFR([0-3])$/.exec(key);
  if(flag){const sh=8*Number(flag[1]);return live(()=>(status(2)>>>sh)&0xff,v=>{this.setStatus(2,(status(2)&~((~v&0xff)<<sh))>>>0);},'uint8_t');}
  return null;
 }
 status(which){return this.runtime._one(224,which,0);}
 setStatus(which,value){this.runtime._list(225,which,value);}
 /** RSTSR1 as the program reads it. */
 get rstsr1(){return this.status(0);}
 set rstsr1(value){this.setStatus(0,value);}
 update(){}
 // A call of the program goes to the drivers on the Rust side itself; `invoke` is for a call from this side (a generator,
 // as a call may wait; null for another name), and through `call` the runtime asks for the functions it does not have (the
 // core's, the C library's).
 invoke(name,args,r){this.bindRust(r);const [co]=r._list(231,0,0,name,...args);return co===undefined?null:r._drive(()=>{r._running.add(co);return co;});}
 call(name,args,r){this.bindRust(r);const [answer]=r._list(216,0,0,name,...args);return answer;}
 preempt(r){return this.bound===r&&!!r._one(230);}
 poll(r){
  if(this.bound!==r)return;
  r._list(219);
  // Only the interrupts pending now form this batch, highest priority first; one a callback raises waits for the next poll.
  for(let last=-1;;){
   const [upTo,id,irq,name]=r._list(220,last,0);if(id===undefined)break;last=upTo;
   if(r.enterIsr(r._drive(()=>r._spawn(221,id)),{irq,name,exit:()=>{r._list(222,id);}})==='paused')break;
  }
 }
 // ---- ADC0's ADDRn, as the program and the transfers read them
 adcRegisters(r){
  this.adcAddr??={kind:'array',cells:Array.from({length:29},(_,ch)=>({get value(){return r._one(226,ch,0);},set value(v){void v;},owner:{alive:true},constant:true,readOnly:'R_ADC0->ADDR은 읽기 전용입니다(A/D 변환 결과).',dataType:'uint16_t'}))};
  return this.adcAddr;
 }
 // ---- this board as the I²C slave of another board (stm32-boards.js): another board's master reaches it a transfer at a
 // time. false is a NACK; a bus scan (the address, no data) is a transfer of no bytes.
 i2cSlaveInfo(){if(!this.bound)return null;const [address,sda,scl]=this.bound._list(227);return address===undefined?null:{address,sda,scl};}
 i2cSlaveReceive(bytes,r){return this.bound===r&&r._one(228,0,0,...bytes);}
 i2cSlaveProbe(r){this.i2cSlaveReceive([],r);}
 i2cSlaveRequest(count,r){return this.bound===r?r._list(229,count,0):Array(count).fill(0xff);}
}
// Data flash: the data flash read through a pointer (fsp-flash.js). USB PCDC (fsp-usb.js), CAN (fsp-can.js).
for(const methods of [FLASH_METHODS,USB_METHODS,CAN_METHODS])Object.defineProperties(FspAdapter.prototype,Object.getOwnPropertyDescriptors(methods));
