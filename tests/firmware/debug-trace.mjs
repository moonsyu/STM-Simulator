// A firmware fixture under the debugger of any version of the app: steps into, over and out of its code from where it
// is, and at every stop the frames, the globals, the registers and watch expressions of many kinds (feature 62 stage 7).
import fs from 'node:fs';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const ROOT=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../fixtures');
export const DEBUG_CASES=['firmware','firmware-f103','firmware-ra6e1'].flatMap(dir=>fs.readdirSync(path.join(ROOT,dir)).filter(f=>f.endsWith('.elf')&&fs.existsSync(path.join(ROOT,dir,f.replace('.elf','.json')))).map(f=>[dir,f.slice(0,-4)]));
const FIXED=['r0','R12','r13','sp','lr','pc','xpsr','msp','psp',' pc ','ghost','&ghost','1+1','*(uint32_t *)0x40020014','*(volatile uint16_t*)0x20000001','* ( int8_t * ) 0x20000004','*(float*)0x20000010','*(int*)536870912','*(uint32_t*)0xE000ED08','*(uint8_t*)0x99999999','*(uint32_t*)ghost','*(short*)12ab','','a[','&main','main','SystemCoreClock','&SystemCoreClock','*(uint32_t*)&SystemCoreClock','*(unsigned *)SystemCoreClock'];
export async function replayDebug(load,[dir,name],stops=14){
 const {FirmwareSession}=await load('firmware-session.js'),project=JSON.parse(fs.readFileSync(path.join(ROOT,dir,name+'.json'),'utf8')),elf=new Uint8Array(fs.readFileSync(path.join(ROOT,dir,name+'.elf'))),out=[];
 const session=new FirmwareSession(project,{elf,debug:{entry:true},hostTime:0,print:t=>out.push('print '+t)}),rt=session.runtime,m=session.machine;
 // A step that does not end soon stops earlier than in the app (40 million cycles), so a trace is short.
 for(const step of ['stepLine','stepOver','stepOut']){const run=m[step].bind(m);m[step]=()=>run({maxCycles:100000});}
 let seed=[...dir+name].reduce((h,c)=>(h*31+c.charCodeAt(0))%2147483646,7)+1;const next=n=>{seed=seed*48271%2147483647;return seed%n;};
 const say=f=>{try{const v=f();return typeof v==='number'?String(v):v;}catch(e){return 'E '+e.message;}};
 const names=session.elf.symbols.filter(s=>s.type==='OBJECT'&&s.name).map(s=>s.name);
 // Runs to a time of the program whatever the load of the PC (a tick may stop short under its wall-clock budget).
 const until=us=>{for(let guard=0;guard<20000&&!rt.debug.paused&&!rt.finished&&session.now<us;guard++)session.tick(us/1000);};
 const stop=()=>{
  const at=say(()=>rt.inspect()),expressions=[...FIXED,...Array.from({length:14},()=>{const s=names[next(names.length)];return [s,s+'[0]',s+'['+next(20)+']','&'+s,'*(int16_t*)'+s][next(5)];})];
  out.push({at,cycles:m.cpu.cycles,watch:expressions.map(e=>[e,say(()=>rt.evaluate(e)),say(()=>session.readVariable(e))]),fault:m.describeFault()});
 };
 try{
  until(20000);stop();
  for(let i=0;i<stops;i++){
   const kind=['into','over','out','into','over','run'][next(6)];out.push(kind);
   if(kind==='run'){rt.resume('continue');until(session.now+200+next(3000));if(!rt.debug.paused)session.pause();}
   else{rt.resume(kind);session.tick(session.now/1000);until(session.now+300);if(!rt.debug.paused)session.pause();}
   stop();
  }
 }catch(e){out.push('E '+e.message);stop();}
 return out;
}
