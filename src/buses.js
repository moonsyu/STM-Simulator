import {DeviceBuses} from './device-buses.js';
import {I2C_DEVICES,SPI_DEVICES,answersI2c} from './device-defs.js';
import {modulePowered} from './device-motion.js';
import {canonicalPin} from './pins.js';
import {encodeSpi} from './signals.js';
import {did} from './catalog-buses.js';
import {rustExports as wasm} from './rust-core.js';
import {input,output} from './rust-lists.js';
import {keepSerial} from './uart-text.js';
import {owns} from './emu/core.js';

const number=v=>typeof v==='number'?v:NaN;
// What of a line is on the Rust side, by its number there (rust/stm-core/src/bus.rs `get`, `set`).
const accessors=(target,ptr,fields)=>{for(const [name,get,set,flag]of fields)Object.defineProperty(target,name,{enumerable:true,get:()=>{const v=wasm.stm_bus_get(ptr,get,0);return flag?v!==0:v;},set:v=>{wasm.stm_bus_set(ptr,set,Number(v));}});return target;};
/** A generic 256-byte I2C or SPI memory: `data` is its bytes as they are now. */
class Memory{
  constructor(){Object.defineProperty(this,'_ptr',{value:owns(this,'stm_mem_free',wasm.stm_mem_new())});}
  get data(){return new Uint8Array(wasm.memory.buffer,wasm.stm_mem_data(this._ptr),256);}
  /** An I2C write: the address, then the bytes. */
  write(bytes){input(bytes);wasm.stm_mem_write(this._ptr,bytes.length);}
  read(count){wasm.stm_mem_read(this._ptr,count);return [...output()];}
  transfer(value,eeprom,idle){return wasm.stm_mem_transfer(this._ptr,value,eeprom?1:0,idle);}
  release(eeprom,stop=true){wasm.stm_mem_release(this._ptr,eeprom?1:0,stop?1:0);}
}

// Transaction-level teaching devices. Pin connectivity and power are checked.
// UART is timed 8N1; I2C memory and SPI memory are generic 256-byte devices.
// The bytes on their way, the transactions with their recording and noise, the limits and the memories are in Rust
// (rust/stm-core/src/bus.rs, feature 62 stage 7); here are the pins, the parts they reach and the channels' names.
export class BusDevices {
  constructor(project,getResult,trace=()=>{}){this.project=project;this.getResult=getResult;this.trace=trace;this.memories=new Map();this.devices=new DeviceBuses();const ptr=owns(this,'stm_bus_free',wasm.stm_bus_new());Object.defineProperty(this,'_ptr',{value:ptr});this.uart=accessors({tx:'PA2',rx:'PA3'},ptr,[['baud',0,6],['ready',1,7,true]]);this.wire=accessors({sda:'PB9',scl:'PB8'},ptr,[['clock',2,8],['ready',3,9,true]]);this.spi={mosi:'PA7',miso:'PA6',sck:'PA5',clock:1000000,ready:false};this.received=new Map();this.vcpOutput='';}
  result(){return this.getResult();}
  same(a,b,result=this.result()){return !!result&&!result.fault&&result.uf.find(a)===result.uf.find(b);}
  pin(pin){return 'signal:'+canonicalPin(pin);}
  terminal(part,index){return `part:${part.id}:p${index}`;}
  powered(part){if(part.catalogVariant==='ov2640-camera'&&(!(this.clocks?.get('PA8'))||!this.same(this.terminal(part,7),this.pin('PA8'))||(this.result()?.voltage(this.terminal(part,5))??0)<2||(this.result()?.voltage(this.terminal(part,6))??3.3)>.8))return false;if([...I2C_DEVICES,...SPI_DEVICES].includes(part.type))return modulePowered(part,this.result());const r=this.result(),vcc=r?.voltage(this.terminal(part,1)),gnd=r?.voltage(this.terminal(part,2));return !r?.fault&&vcc!=null&&gnd!=null&&gnd<.1&&vcc-gnd>=2.7&&vcc-gnd<=5.5;}
  memory(part){if(!this.memories.has(part.id))this.memories.set(part.id,new Memory());return this.memories.get(part.id);}
  report(runtime,protocol,message){this.trace({micros:runtime.microTime,protocol,message:protocol==='UART'&&this.uart.instance?`${this.uart.instance} · ${message}`:message});}
  set(what,value){return did(wasm.stm_bus_set(this._ptr,what,number(value)));}
  bytes(value,runtime,length){
    if(typeof value==='number')return [value&255];if(typeof value==='string')return [...value].map(c=>c.charCodeAt(0)&255);
    if(length===undefined)throw new Error('버퍼 전송은 길이를 지정하세요.');if(!Number.isInteger(length)||length<0||length>256)throw new Error('버퍼 길이 범위: 0~256');return Array.from({length},(_,i)=>runtime.get(runtime.pointerCell(value,i))&255);
  }
  beginPins(runtime,outputs,inputs){outputs.forEach(p=>{runtime.call('pinMode',[p,'OUTPUT']);runtime.call('digitalWrite',[p,1]);});inputs.forEach(p=>runtime.call('pinMode',[p,'INPUT']));}
  hasVcp(){return this.uart.ready&&this.uart.instance==='USART2'&&this.uart.tx==='PA2'&&this.uart.rx==='PA3'&&!this.result()?.fault;}
  inject(text,micros,source='auto'){
    if(!this.uart.ready)return 0;
    // The onboard ST-LINK bridge follows the configured USART2 baud rate.
    const vcp=source!=='external'&&this.hasVcp();
    if(!vcp&&(source==='vcp'||!this.project.components.some(p=>p.type==='uart'&&this.powered(p)&&this.same(this.terminal(p,3),this.pin(this.uart.rx))&&p.baud===this.uart.baud)))return 0;
    const units=String(text).slice(0,256),bytes=[...units].map(char=>char.charCodeAt(0)&255);
    input(bytes);did(wasm.stm_bus_arrive(this._ptr,bytes.length,units.length,micros));return units.length;
  }
  /** How many bytes are on their way to the program or wait for it. */
  get waiting(){return wasm.stm_bus_get(this._ptr,4,0);}
  /** When the last `count` bytes on their way to the program arrive. */
  arrivals(count){wasm.stm_bus_times(this._ptr,count);return [...output()];}
  /** Bytes another board sends to this line ({at, value}); false when there is no room for them. */
  deliver(frames){input(frames.flatMap(f=>[f.at,f.value]));return wasm.stm_bus_deliver(this._ptr)!==0;}
  /** The next byte that has arrived as the receiver reads it: {value, error (parity 1, noise 2, framing 4), at}; null without one. */
  receive(micros){
    if(!wasm.stm_bus_get(this._ptr,5,micros))return null;
    wasm.stm_bus_receive(this._ptr,this.uartLine('RX'),this.noisePtr,micros);const [value,error,at]=output();return {value,error,at};
  }
  get noisePtr(){return this.noise?this.noise._ptr:0;}
  // The wire of a direction as the recorder has it (0: nothing is recorded).
  uartLine(dir){if(!this.signals)return 0;const u=this.uart,id=`${u.instance||'USART2'}.${dir}`;return this.signals.define(id,{label:`${u.instance||'USART2'} ${dir}`,pins:[dir==='TX'?u.tx:u.rx],protocol:'uart',params:{baud:u.baud}})._ptr;}
  i2cTarget(address){
    const w=this.wire,candidates=this.project.components.filter(p=>['i2c',...I2C_DEVICES].includes(p.type)&&answersI2c(p,address)&&this.powered(p)&&this.same(this.terminal(p,3),this.pin(w.sda))&&this.same(this.terminal(p,4),this.pin(w.scl)));
    const result=this.result(),sda=result?.voltage(this.pin(w.sda)),scl=result?.voltage(this.pin(w.scl));
    // Another board answering as an I2C slave on the same SDA/SCL nets (another STM32).
    const board=!candidates.length&&this.boards?.().find(d=>{const s=d.i2cSlave?.(),net=pin=>`signal:${d.part.id}.${pin}`;return s?.address===address&&this.same(net(s.sda),this.pin(w.sda))&&this.same(net(s.scl),this.pin(w.scl));});
    if(board)return {part:{type:'board',driver:board},connected:sda>2&&scl>2&&!this.same(this.pin(w.sda),this.pin(w.scl))};
    return {part:candidates[0],connected:candidates.length===1&&sda>2&&scl>2&&!this.same(this.pin(w.sda),this.pin(w.scl))};
  }
  i2cLines(){if(!this.signals)return [0,0,this.noisePtr];const w=this.wire,id=this.i2cId||'I2C1',g={group:id,busLabel:id,protocol:'i2c',params:{clockHz:w.clock}},scl=this.signals.define(id+'.SCL',{...g,label:'SCL',pins:[w.scl],params:{...g.params,role:'scl'}}),sda=this.signals.define(id+'.SDA',{...g,label:'SDA',pins:[w.sda],params:{...g.params,role:'sda'}});return [scl._ptr,sda._ptr,this.noisePtr];}
  // One I2C transaction with bit-level recording and optional wire noise (address/data corruption, NACK, bus error).
  i2cWrite(address,bytes,runtime,at=runtime.microTime){
    const {part,connected}=this.i2cTarget(address),lines=this.i2cLines();input(bytes);
    wasm.stm_bus_i2c_write(this._ptr,...lines,address,bytes.length,at,connected?1:0);
    const [state,taken,cut,...received]=output();if(state)return state===1?{ok:false,busError:true,nack:false}:{ok:false,nack:true};
    let ready=connected;const busError=cut!==0;
    if(received.length){if(part.type==='board')ready=part.driver.i2cReceive(received)!==false;else if(part.type==='i2c')this.memory(part).write(received);else ready=this.devices.writeI2c(part,received,runtime.microTime,this.result(),address);}
    // Address and STOP with no data (a bus scan): a board slave that reports it hears of it (r_iic_slave has an event for it).
    else if(connected&&part?.type==='board'&&!bytes.length)part.driver.i2cProbe?.();
    const ok=!!ready&&taken!==0;return {ok,busError,nack:!ok&&!busError,written:received.length};
  }
  i2cRead(address,count,runtime,at=runtime.microTime){
    const {part,connected}=this.i2cTarget(address),lines=this.i2cLines(),state=wasm.stm_bus_i2c_ask(this._ptr,...lines,address,count,at,connected?1:0);
    if(state)return {ok:false,data:[],busError:state===1,nack:state!==1};
    const bytes=part.type==='board'?part.driver.i2cRequest(count):part.type==='i2c'?this.memory(part).read(count):this.devices.readI2c(part,count,runtime.microTime,address);
    if(bytes===null)return {ok:false,data:[],nack:true};
    input(bytes);wasm.stm_bus_i2c_data(this._ptr,...lines,count);const [cut,...seen]=output();
    return {ok:!cut,data:cut?[]:seen,busError:cut!==0};
  }
  spiLines(){if(!this.signals)return null;const s=this.spi,id=this.spiId||'SPI1',params={clockHz:s.clock,cpol:s.cpol||0,cpha:s.cpha||0,lsbFirst:!!s.lsbFirst};for(const [role,pin]of [['sck',s.sck],['mosi',s.mosi],...(s.txOnly?[]:[['miso',s.miso]])])this.signals.define(id+'.'+role.toUpperCase(),{label:role.toUpperCase(),pins:[pin],protocol:'spi',group:id,busLabel:id,params:{...params,role}});return id;}
  // A full-duplex byte without trace/time side effects (shared by blocking SPI and DMA).
  spiExchange(value,runtime,at=runtime.microTime){
    const s=this.spi;if(!s.ready)throw new Error('SPI.begin()을 먼저 호출하세요.');value=Number(value)&255;
    const respond=v=>this.spiRespond(v,runtime),id=this.spiLines();
    if(!id&&!this.noise?.active)return respond(value);
    const e=encodeSpi(at,value,{clockHz:s.clock,cpol:s.cpol||0,cpha:s.cpha||0,lsbFirst:!!s.lsbFirst,answer:respond,noise:this.noise});
    if(id){this.signals.write(id+'.SCK',e.sck);this.signals.write(id+'.MOSI',e.mosi);this.signals.write(id+'.MISO',e.miso);}return e.misoSeen;
  }
  call(name,args,runtime){
    const [a,b,c]=args,u=this.uart,w=this.wire,s=this.spi;
    if(name==='Serial1.setPins'){u.rx=runtime.pin(a);u.tx=runtime.pin(b);if(u.rx===u.tx)throw new Error('UART TX/RX 핀은 서로 달라야 합니다.');return 0;}
    if(name==='Serial1.begin'){this.set(0,a);this.beginPins(runtime,[u.tx],[u.rx]);return 0;}
    if(name.startsWith('Serial1.')){
      if(!u.ready)throw new Error('Serial1.begin(baud)를 먼저 호출하세요.');
      if(name==='Serial1.available')return wasm.stm_bus_get(this._ptr,5,runtime.microTime);
      if(name==='Serial1.read')return wasm.stm_bus_read(this._ptr,runtime.microTime);
      if(name==='Serial1.print'||name==='Serial1.println'||name==='Serial1.write'){
        const bytes=name==='Serial1.write'?this.bytes(a,runtime,b):this.bytes(runtime.format(args)+(name==='Serial1.println'?'\r\n':''),runtime);did(wasm.stm_bus_sendable(this._ptr,bytes.length));
        const loopback=this.same(this.pin(u.tx),this.pin(u.rx));
        const devices=this.project.components.filter(p=>p.type==='uart'&&this.powered(p)&&this.same(this.pin(u.tx),this.terminal(p,4))&&p.baud===u.baud);
        const line=bytes.length?this.uartLine('TX'):0;input(bytes);wasm.stm_bus_send(this._ptr,line,this.noisePtr,bytes.length,runtime.microTime,loopback?1:0);
        const sent=[...output()],frames=bytes.map((_,i)=>({at:sent[i*2],value:sent[i*2+1]})),wire=frames.map(f=>f.value);
        if(this.hasVcp())this.vcpOutput=keepSerial((this.vcpOutput||'')+String.fromCharCode(...wire));
        for(const value of wire)for(const p of devices)this.received.set(p.id,keepSerial((this.received.get(p.id)||'')+String.fromCharCode(value)));
        // Another STM32 board whose UART RX is wired to this TX receives the bytes (stm32-boards.js linkUarts).
        const peers=this.peers?.(this,frames)||0;
        const air=this.wireless?.transmit(frames,u.baud,id=>this.same(this.pin(u.tx),`part:${id}:p4`),message=>this.report(runtime,'UART',message))||0;
        this.report(runtime,'UART',`TX ${bytes.length} B · ${u.baud} baud${loopback?' · loopback':''}${this.hasVcp()?' · ST-LINK VCP':''}${devices.length?' · external terminal':''}${peers?` · 다른 STM32 보드 ${peers}개`:''}${air?` · 무선 모듈 ${air}개`:''}`);return bytes.length;
      }
      if(name==='Serial1.end'){this.set(10,0);return 0;}
    }
    if(name==='Wire.begin'){if(args.length){w.sda=runtime.pin(a);w.scl=runtime.pin(b);}if(w.sda===w.scl)throw new Error('I²C SDA/SCL 핀은 서로 달라야 합니다.');w.ready=true;this.beginPins(runtime,[],[w.sda,w.scl]);return 0;}
    if(name==='Wire.setClock'){this.set(1,a);return 0;}
    if(name.startsWith('Wire.')){
      if(!w.ready)throw new Error('Wire.begin()을 먼저 호출하세요.');
      if(name==='Wire.beginTransmission'){this.set(3,a);return 0;}
      if(name==='Wire.write'){const bytes=this.bytes(a,runtime,b);input(bytes);did(wasm.stm_bus_wire_write(this._ptr,bytes.length));return bytes.length;}
      if(name==='Wire.available')return wasm.stm_bus_get(this._ptr,7,0);
      if(name==='Wire.read')return wasm.stm_bus_wire_read(this._ptr);
      if(name==='Wire.endTransmission'||name==='Wire.requestFrom'){
        const address=name==='Wire.requestFrom'?a:wasm.stm_bus_get(this._ptr,6,0);this.set(4,address);
        if(name==='Wire.requestFrom'){
          this.set(5,b);const x=this.i2cRead(address,b,runtime),count=x.data.length;input(x.data);wasm.stm_bus_wire_keep(this._ptr);
          runtime.microTime+=(b+1)*9e6/w.clock;this.report(runtime,'I²C',`0x${address.toString(16)} READ ${count} B · ${x.ok?'ACK':'NACK'}`);return count;
        }
        wasm.stm_bus_wire_take(this._ptr);const bytes=[...output()],x=this.i2cWrite(address,bytes,runtime);
        runtime.microTime+=(bytes.length+1)*9e6/w.clock;this.report(runtime,'I²C',`0x${address.toString(16)} WRITE ${bytes.length} B · ${x.ok?'ACK':'NACK'}`);runtime.api.changed?.(runtime.microTime);return x.ok?0:2;
      }
    }
    // No MISO (transmit only): reads give 0xFF, and the missing pin stands in as MOSI so the checks below hold.
    if(name==='SPI.setPins'){s.mosi=runtime.pin(a);s.txOnly=b==null;s.miso=s.txOnly?s.mosi:runtime.pin(b);s.sck=runtime.pin(c);if(new Set([s.mosi,s.miso,s.sck]).size!==(s.txOnly?2:3))throw new Error('SPI 핀은 서로 달라야 합니다.');return 0;}
    if(name==='SPI.begin'){s.ready=true;this.beginPins(runtime,[s.mosi,s.sck],s.txOnly?[]:[s.miso]);runtime.call('digitalWrite',[s.sck,0]);return 0;}
    if(name==='SPI.setClock'){this.set(2,a);s.clock=a;return 0;}
    if(name==='SPI.transfer'){
      const value=Number(a)&255,answer=this.spiExchange(value,runtime);
      runtime.microTime+=8e6/s.clock;this.report(runtime,'SPI',`TX ${value.toString(16).padStart(2,'0')} · RX ${answer.toString(16).padStart(2,'0')}`);return answer;
    }
    if(name==='SPI.end'){s.ready=false;for(const m of this.memories.values())m.release(false,false);return 0;}
    return undefined;
  }
  spiRespond(value,runtime){
      const s=this.spi;{
      const board=this.boards?.().find(d=>{const q=d.spiSlave?.();return q&&this.same(`signal:${d.part.id}.${q.mosi}`,this.pin(s.mosi))&&this.same(`signal:${d.part.id}.${q.miso}`,this.pin(s.miso))&&this.same(`signal:${d.part.id}.${q.sck}`,this.pin(s.sck));});
      if(board)return board.spiExchange(value);
      const active=this.project.components.filter(p=>['spi',...SPI_DEVICES].includes(p.type)&&this.powered(p)&&(p.catalogVariant?.startsWith('rgb-')||this.same(this.terminal(p,4),this.pin(s.sck)))&&this.same(this.terminal(p,5),this.pin(s.mosi))&&(p.type!=='spi'||this.same(this.terminal(p,6),this.pin(s.miso)))&&(p.catalogVariant?.startsWith('rgb-')||this.result()?.voltage(this.terminal(p,3))!=null&&this.result()?.voltage(this.terminal(p,3))<.8));
      if(active.length>1)throw new Error('SPI CS가 동시에 활성화되었습니다.');
      let answer=!s.txOnly&&this.same(this.pin(s.mosi),this.pin(s.miso))?value:255;
      if(active.length===1&&active[0].type!=='spi')answer=this.devices.transfer(active[0],value,this.result());
      if(active.length===1&&active[0].type==='spi')answer=this.memory(active[0]).transfer(value,active[0].catalogVariant==='spi-eeprom-8',answer);
      return answer;
    }
  }
  update(result){
    this.devices.update(this.project,result);
    for(const p of this.project.components){
      if(p.type==='spi'&&(!this.powered(p)||result?.voltage(this.terminal(p,3))>=.8||result?.voltage(this.terminal(p,3))==null))this.memories.get(p.id)?.release(p.catalogVariant==='spi-eeprom-8');
      if(['uart','i2c','spi'].includes(p.type))result.parts[p.id]={voltage:(result.voltage(this.terminal(p,1))??0)-(result.voltage(this.terminal(p,2))??0),current:0,power:0,powered:this.powered(p),on:this.powered(p),received:this.received.get(p.id)||'',memory:[...this.memory(p).data]};
    }
  }
}
