// Generic logic-level signal recorder, wire encoders, protocol decoders and noise model of the interpreter's session.
// Time unit: microseconds. Levels: 0/1. Each channel is one wire; channels of one bus share `group`.
// The noise source, the recorded edges, the waveforms and the decoders are in Rust (rust/stm-core/src/wave.rs,
// feature 62 stage 7). The classes here keep what the other code holds: the channels by name with their labels, pins and
// parameters, and the addresses of what is on the Rust side.
import {rustExports as wasm,rustExact} from './rust-core.js';
import {owns} from './emu/core.js';

// Numbers in the WebAssembly memory: what a call takes as a list, and what it answers in more than one number.
function input(values){new Float64Array(wasm.memory.buffer,wasm.stm_wave_input(values.length),values.length).set(values);}
const output=()=>new Float64Array(wasm.memory.buffer,wasm.stm_wave_output(),wasm.stm_wave_output_len());
const pairs=(v,at,n)=>{const out=new Array(n);for(let i=0;i<n;i++)out[i]=[v[at+2*i],v[at+2*i+1]];return out;};
const flat=edges=>{const v=new Array(edges.length*2);for(let i=0;i<edges.length;i++){v[2*i]=edges[i][0];v[2*i+1]=edges[i][1];}return v;};
// The edge lists of an encoder's answer, from `at` on: each is its length and its pairs.
const lists=(v,at,count)=>{const out=[];for(let k=0;k<count;k++){const n=v[at];out.push(pairs(v,at+1,n));at+=1+2*n;}return out;};
const PARITY=parity=>parity==='none'?0:parity==='odd'?2:1;

export const NOISE_DEFAULTS=Object.freeze({enabled:false,bitErrorRate:0,glitchRate:0,jitterNs:0});
/** The noise settings checked, with the defaults filled in; throws with the reason. */
export const validateNoise=value=>rustExact('validate_noise',value);
// Deterministic xorshift32 so a simulation with the same seed is reproducible.
export class NoiseModel{
 constructor(cfg,seed=0x2545f491){this._ptr=owns(this,'stm_noise_free',wasm.stm_noise_new(seed>>>0));this.set(cfg);}
 set(cfg){const c=this.cfg=validateNoise(cfg);wasm.stm_noise_set(this._ptr,c.enabled?1:0,c.bitErrorRate,c.glitchRate,c.jitterNs);return c;}
 get state(){return wasm.stm_noise_get(this._ptr,4);}
 get counts(){return {bitErrors:wasm.stm_noise_get(this._ptr,5),glitches:wasm.stm_noise_get(this._ptr,6)};}
 get active(){const c=this.cfg;return c.enabled&&(c.bitErrorRate>0||c.glitchRate>0||c.jitterNs>0);}
 random(){return wasm.stm_noise_get(this._ptr,0);}
 flip(){return wasm.stm_noise_get(this._ptr,1)!==0;}
 glitch(){return wasm.stm_noise_get(this._ptr,2)!==0;}
 jitter(){return wasm.stm_noise_get(this._ptr,3);}
}
const noiseOf=noise=>noise?noise._ptr:0;
// Local edge lists: [[us,level],...] sorted by time.
export function levelAt(edges,us,initial=1){input(flat(edges));return wasm.stm_wave_level_at(edges.length,us,initial);}

// One wire of the recorder. Its edges are a copy.
class Channel{
 constructor(id,{label,pins,protocol,group,params,idle},limit){Object.assign(this,{id,label,pins:[...pins],protocol,group,params:{...params},frames:[]});Object.defineProperty(this,'_ptr',{value:owns(this,'stm_trace_free',wasm.stm_trace_new(idle,limit))});}
 get idle(){return wasm.stm_trace_get(this._ptr,0);}
 get dropped(){return wasm.stm_trace_get(this._ptr,1);}
 get edges(){wasm.stm_trace_read(this._ptr,0,0,0);const v=output();return pairs(v,0,v.length/2);}
}
// A channel is one bus (e.g. 'USART2.TX', 'I2C1', 'SPI1') made of lines (wires) such as 'I2C1.SDA'.
export class SignalRecorder{
 constructor({limit=60000}={}){this.map=new Map();this.buses=new Map();this.limit=limit;this.frameLimit=4000;}
 bus(id,{label=id,protocol='gpio',params={}}={}){let b=this.buses.get(id);if(!b){b={id,label,protocol,params:{...params}};this.buses.set(id,b);}else Object.assign(b,{label,protocol,params:{...b.params,...params}});return b;}
 define(id,{label=id,pins=[],protocol='gpio',group=null,params={},idle=1,busLabel}={}){
  let ch=this.map.get(id);
  if(!ch){ch=new Channel(id,{label,pins,protocol,group,params,idle},this.limit);this.map.set(id,ch);}
  else Object.assign(ch,{label,pins:[...pins],protocol,group,params:{...ch.params,...params}});
  const b=this.bus(group??id,{label:busLabel??this.buses.get(group??id)?.label??(group?group:label),protocol,params});if(!group)b.label=busLabel??label;
  return ch;
 }
 has(id){return this.map.has(id)||this.buses.has(id);}
 lines(busId){return [...this.map.values()].filter(c=>(c.group??c.id)===busId);}
 channels(){return [...this.buses.values()].map(b=>({id:b.id,label:b.label,protocol:b.protocol,lines:this.lines(b.id).map(c=>({id:c.id,label:c.label,pins:[...c.pins]}))}));}
 clear(){for(const c of this.map.values()){wasm.stm_trace_clear(c._ptr);c.frames=[];}}
 // A transfer's frame width and bit order on a clock line from fromUs to toUs (the clocked decoder reads its frames by
 // it); at least frameLimit of them stay, which reach back past the edges kept (16 or more clock edges a frame).
 span(id,{fromUs,toUs,bits=8,lsbFirst=false}){const ch=this.map.get(id)??this.define(id);wasm.stm_trace_span(ch._ptr,fromUs,toUs,bits,lsbFirst?1:0,this.frameLimit);}
 edge(id,us,level){const ch=this.map.get(id)??this.define(id);wasm.stm_trace_edge(ch._ptr,us,level?1:0);}
 write(id,edges){if(!edges.length)return;const ch=this.map.get(id)??this.define(id);input(flat(edges));wasm.stm_trace_write(ch._ptr,edges.length);}
 level(id,us){const ch=this.map.get(id);return ch?wasm.stm_trace_level(ch._ptr,us):null;}
 samples(id,fromUs=-Infinity,toUs=Infinity){
  const ch=this.map.get(id);if(!ch)throw new Error(`신호 채널이 없습니다: ${id}`);
  wasm.stm_trace_read(ch._ptr,1,fromUs,toUs);const v=output();return pairs(v,0,v.length/2);
 }
 // Frames recorded by a transmitter (exact intent); decode() reconstructs from edges instead.
 note(id,frame){const ch=this.map.get(id)??this.define(id);ch.frames.push(frame);if(ch.frames.length>this.frameLimit)ch.frames.splice(0,ch.frames.length-this.frameLimit);}
 group(id){const ch=this.map.get(id);const g=ch?.group??id;return this.lines(g);}
 decode(id,protocol){
  const members=this.group(id);if(!members.length)throw new Error(`신호 채널이 없습니다: ${id}`);
  const busId=this.map.get(id)?.group??id,lead=this.map.get(id)??members[0],kind=protocol??this.buses.get(busId)?.protocol??lead.protocol;if(!SIGNAL_PROTOCOLS.includes(kind))throw new Error(`지원하지 않는 프로토콜 디코더: ${kind}`);
  return rustExact('wave_decode',kind,members.indexOf(lead),members.map(c=>[c._ptr,c.params]));
 }
}
// ---- Encoders: produce wire edges (with noise) and report what the receiver samples. ----
// UART: start bit, data LSB first, optional parity, stop bits. The receiver uses STM32 16x
// oversampling: samples 7/8/9 of each bit; disagreement sets NE, majority decides the bit.
export function encodeUart(startUs,value,{baud,bits=8,parity='none',stopBits=1,noise}={}){
 wasm.stm_wave_uart(noiseOf(noise),startUs,value,baud,bits,PARITY(parity),stopBits);
 const v=output();return {edges:lists(v,5,1)[0],endUs:v[0],value:v[1],fe:v[2]!==0,pe:v[3]!==0,ne:v[4]!==0};
}
export function sampleUart(edges,startUs,{baud,bits=8,parity='none'}){
 input(flat(edges));wasm.stm_wave_sample_uart(edges.length,startUs,baud,bits,PARITY(parity));
 const v=output();return {value:v[0],fe:v[1]!==0,pe:v[2]!==0,ne:v[3]!==0};
}
// I2C: START, per byte 8 bits MSB first + ACK slot, STOP. `bytes` are driven by `drivers[i]`
// ('master'|'slave') and the opposite side drives ACK. `ackFn(i,seen)` returns the receiver's ACK.
// start/stop=false lets a caller split the address phase from the data phase of one transaction.
export function encodeI2c(startUs,{clockHz=100000,bytes=[],drivers=[],ackFn=()=>true,stretchUs=0,start=true,stop=true,noise}={}){
 const n=noiseOf(noise),seen=[],acks=[];let done=false;
 wasm.stm_wave_i2c_begin(startUs,clockHz,start?1:0);
 try{
  for(let i=0;i<bytes.length;i++){
   const value=wasm.stm_wave_i2c_byte(n,bytes[i]);if(value<0)break;seen.push(value);
   const ack=wasm.stm_wave_i2c_ack(n,ackFn(i,value)?1:0,i===0?stretchUs:0)!==0;acks.push(ack);
   if(!ack&&drivers[i]!=='slave')break;
  }
  done=true;
 }finally{wasm.stm_wave_i2c_end(done&&stop?1:0);}
 const v=output(),[scl,sda]=lists(v,2,2);return {scl,sda,endUs:v[0],seen,acks,busError:v[1]!==0};
}
// SPI byte: CPOL/CPHA, MSB or LSB first. `answer` is the slave byte or a function of the MOSI byte it saw.
export function encodeSpi(startUs,value,{clockHz=1e6,cpol=0,cpha=0,lsbFirst=false,answer=255,noise,idleMosi=1}={}){
 const n=noiseOf(noise),lsb=lsbFirst?1:0,mosiSeen=wasm.stm_wave_spi_out(n,value,lsb),reply=typeof answer==='function'?answer(mosiSeen):answer;
 wasm.stm_wave_spi(n,startUs,mosiSeen,reply,clockHz,cpol,cpha,lsb,idleMosi);
 const v=output(),[sck,mosi,miso]=lists(v,2,3);return {sck,mosi,miso,endUs:v[0],mosiSeen,misoSeen:v[1],reply};
}
// Frames of `bits` bits (4-32) back to back, MOSI and MISO values already exchanged: the RA SPI masters on the FSP
// interpreter, whose frames are not always whole bytes (r_spi takes 8-16, 20, 24 and 32 bits).
// The values are drawn as given (bit errors are the caller's: it flips them before the devices answer); the noise adds
// clock jitter and glitches as encodeSpi does.
export function encodeSpiFrames(startUs,frames,{clockHz=1e6,cpol=0,cpha=0,lsbFirst=false,bits=8,noise}={}){
 input(frames.flatMap(f=>[f.tx,f.rx]));wasm.stm_wave_spi_frames(noiseOf(noise),frames.length,startUs,clockHz,cpol,cpha,lsbFirst?1:0,bits);
 const v=output(),[sck,mosi,miso]=lists(v,1,3);return {sck,mosi,miso,endUs:v[0]};
}
// Synchronous USART: LSB first data on TX with a CK burst; LastBit decides whether the MSB clock pulse is output.
export function encodeUsartSync(startUs,value,{baud,cpol=0,cpha=0,lastBit=false,noise}={}){
 wasm.stm_wave_usart_sync(noiseOf(noise),startUs,value,baud,cpol,cpha?1:0,lastBit?1:0);
 const v=output(),[ck,tx]=lists(v,1,2);return {ck,tx,endUs:v[0]};
}
// Bits a mode-0 style receiver (samples DATA on CK rising edges, value just before the edge) observes.
export function risingSamples(ck,data,fromUs=-Infinity,toUs=Infinity){
 input([...flat(ck),...flat(data)]);wasm.stm_wave_rising(ck.length,data.length,fromUs,toUs);return [...output()];
}
// What decode() can read a channel as: UART, I2C, SPI, the synchronous USART, 1-Wire and plain levels.
export const SIGNAL_PROTOCOLS=['gpio','uart','i2c','spi','usart-sync','onewire','1-wire','digital'];
// The facade shape shared with the CPU emulator: channels(), samples(id,from,to), decode(id,protocol), setNoise(cfg).
// channels() -> [{id,label,protocol,lines:[{id,label}]}]; samples(lineId,fromUs,toUs) -> [[us,level],...] (first = level at fromUs);
// decode(channelId[,protocol]) -> [{startUs,endUs,label,error?}]; noise()/setNoise(cfg); now() µs; record(pins) for GPIO capture.
export function signalsApi(recorder,noise,{onNoise,now=()=>0,record}={}){
 return {channels:()=>recorder.channels(),samples:(id,fromUs,toUs)=>recorder.samples(id,fromUs,toUs),decode:(id,protocol)=>recorder.decode(id,protocol),
  setNoise:cfg=>{const next=noise.set(cfg);onNoise?.({...next});return {...next};},noise:()=>({...noise.cfg}),now,record:pins=>record?.(pins),clear:()=>recorder.clear(),recorder};
}
