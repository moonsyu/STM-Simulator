// FSP projects (FPB-RA6E1) on the built-in interpreter and what a run of each looks like: what is printed, warned and
// reported, the pins, the step count and the program's time, the program's variables at the end, what USB, CAN and the
// data flash have, the waveforms, the error it stops with. Recorded with the JavaScript adapter (src/fsp-*.js) before
// its parts moved to Rust (tests/fixtures/moved-interp/fsp-traces-*.json), compared by fsp-moved.test.js.
//
// The programs: fsp-programs.json (the sessions of the interpreter's own tests, each with its buttons and typed lines)
// and the ones in fsp-programs.mjs and fsp-programs-core.mjs (what those leave out).
//
// To record again (only with the adapter the fixture is to describe):
//   node tests/interp/fsp-trace.mjs tests/fixtures/moved-interp/fsp-traces-<version>.json
import fs from 'node:fs';
import {SimulationSession} from '../../src/session.js';
import {ownPrograms} from './fsp-programs.mjs';
import {corePrograms} from './fsp-programs-core.mjs';

// (an RTC that starts from the PC's clock shows its local time: one time zone on every machine)
process.env.TZ='Asia/Seoul';
const HOST_TIME=Date.UTC(2026,11,16,3,4,5);
export const fspPrograms=()=>[...JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/fsp-programs.json',import.meta.url),'utf8')).programs,...ownPrograms(),...corePrograms()];
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
/** A C value as JSON: numbers, texts, structures and arrays; a pointer by its index only. */
function plain(v,depth=0){
 if(v===null||v===undefined||typeof v!=='object')return Number.isNaN(v)?'NaN':v??null;
 if(v.kind==='array')return v.cells.slice(0,64).map(c=>plain(c.value,depth+1));
 if(v.kind==='struct')return depth>4?'…':Object.fromEntries(Object.entries(v.fields).map(([k,c])=>[k,plain(c.value,depth+1)]));
 if(v.kind==='pointer')return '*'+(v.index??0);
 return v.kind?`${v.kind} ${v.name??''}`:'?';
}
export function fspTrace({project,acts,hostTime=HOST_TIME}){
 const output=[],events=[],warnings=[];let error=null,s=null,hash=2166136261,n=0;const marks=[];
 const tick=t=>{s.tick(t);const r=s.runtime;hash=mix(hash,JSON.stringify(r.gpio)+'|'+r.steps+'|'+r.microTime+'|'+r.resetCount);if(++n%Math.max(1,Math.round(total/12))===0)marks.push([output.length,warnings.length,events.length,hash]);};
 const total=acts.reduce((k,a)=>k+(a[0]==='tick'?a[3]:0),0);
 try{
  s=new SimulationSession(JSON.parse(JSON.stringify(project)),{print:t=>output.push(t),uart:e=>events.push(`${Math.round(e.micros)} ${e.instance} ${e.direction} ${e.bytes}`),trace:e=>events.push(`${Math.round(e.micros)} ${e.protocol} ${e.message}`),warn:m=>warnings.push(m),hostTime});
  for(const [what,...a]of acts){
   if(what==='tick')for(let i=0;i<a[2];i++)tick(a[0]+a[1]*i);
   else if(what==='i2cWrite')events.push('i2c write '+s.hal.i2cSlaveReceive(a[0],s.runtime));
   else if(what==='i2cRead')events.push('i2c read '+s.hal.i2cSlaveRequest(a[0],s.runtime));
   else if(what==='i2cInfo')events.push('i2c '+JSON.stringify(s.hal.i2cSlaveInfo()));
   else if(what==='i2cProbe')events.push('i2c probe '+s.hal.i2cSlaveProbe(s.runtime));
   else if(what==='restart')s.runtime.restart();
   else s[what](...a);
  }
 }catch(e){error=String(e?.message??e);}
 const long=list=>list.length>400?[...list.slice(0,200),`(${list.length}) ${mix(2166136261,list.join('\n'))}`]:list;
 if(!s)return {error};
 const r=s.runtime,vars={},waves={};
 for(const [k,c]of Object.entries(r.globals?.cells??{}))if(!r.program.preludeNames?.has(k))vars[k]=plain(c.value);
 for(const c of s.signals.channels())for(const l of c.lines??[c]){const e=s.signals.samples(l.id,0,1e9);if(e?.length)waves[l.id]=[e.length,mix(2166136261,JSON.stringify(e))];}
 return JSON.parse(JSON.stringify({error,output:long(output),warnings,marks,events:long(events),vars,waves,resets:r.resetCount,finished:!!r.finished,usb:s.usbOutput,can:s.canOutput,flash:mix(2166136261,JSON.stringify(s.dataFlash?.encode()??null)),pins:r.gpio}));
}
if(process.argv[2]&&/fsp-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={},slow=[];for(const p of fspPrograms()){const t=Date.now();traces[p.id]=fspTrace(p);slow.push([Date.now()-t,p.id]);}
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript FSP adapter (src/fsp-*.js of 1.63.75).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((k,t)=>k+(t.output?.length??0),0),'lines,',all.reduce((k,t)=>k+(t.warnings?.length??0),0),'warnings');
 if(process.argv[3]){console.log(slow.sort((a,b)=>b[0]-a[0]).slice(0,12));for(const [id,t]of Object.entries(traces))if(t.error)console.log(id,'→',t.error.slice(0,160));}
}
