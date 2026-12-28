// The desktop side of the app (rust/stm-desktop, feature 59) for the tests and scripts written in JavaScript: the
// functions the app's Tauri commands call, through stm-desktop-rpc (one JSON line a call). `npm run build:desktop`
// builds that program; STM_DESKTOP_RPC names another one.
const {spawn,spawnSync}=require('node:child_process');
const {existsSync}=require('node:fs');
const path=require('node:path');

const crate=path.join(__dirname,'..','rust','stm-desktop');
const executable=process.env.STM_DESKTOP_RPC||path.join(process.env.CARGO_TARGET_DIR||path.join(crate,'target'),'release','stm-desktop-rpc'+(process.platform==='win32'?'.exe':''));
const found=()=>{if(!existsSync(executable))throw new Error(`${executable}: not built. Run: npm run build:desktop`);return executable;};
const failure=answer=>Object.assign(new Error(answer.error),{diagnostics:answer.diagnostics||[]});

/** A call that is answered before the next line runs. */
function now(fn,...args){
  const r=spawnSync(found(),['--call'],{input:JSON.stringify({id:0,fn,args}),encoding:'utf8',maxBuffer:1<<28,windowsHide:true});
  if(r.error)throw r.error;
  const answer=JSON.parse(r.stdout.trim().split('\n').at(-1));
  if('error' in answer)throw failure(answer);
  return answer.ok;
}
let child=null,next=1,buffer='';const waiting=new Map();
function start(){
  child=spawn(found(),[],{stdio:['pipe','pipe','inherit'],windowsHide:true});
  child.stdout.setEncoding('utf8');
  child.stdout.on('data',text=>{
    buffer+=text;let end;
    while((end=buffer.indexOf('\n'))>=0){
      const answer=JSON.parse(buffer.slice(0,end));buffer=buffer.slice(end+1);
      const w=waiting.get(answer.id);if(!w)continue;
      if('text' in answer){w.onText?.(answer.text);continue;}
      if('event' in answer){w.onEvent?.(answer.event);continue;}
      waiting.delete(answer.id);idle();
      if('error' in answer)w.reject(failure(answer));else w.resolve(answer.ok);
    }
  });
  child.on('exit',code=>{child=null;buffer='';for(const w of waiting.values())w.reject(new Error(`stm-desktop-rpc ended (${code})`));waiting.clear();});
  child.on('error',error=>{for(const w of waiting.values())w.reject(error);waiting.clear();});
}
// The program does not keep the test process alive while nothing is being asked.
function idle(){if(!child)return;const busy=waiting.size>0;for(const part of [child,child.stdin,child.stdout])busy?part.ref?.():part.unref?.();}
/** A call that takes its time: {signal, onText, onEvent}. */
function ask(options,fn,...args){
  if(!child)start();const id=next++;
  return new Promise((resolve,reject)=>{
    waiting.set(id,{resolve,reject,...options});idle();
    child.stdin.write(JSON.stringify({id,fn,args})+'\n');
    options.signal?.addEventListener('abort',()=>child?.stdin.write(JSON.stringify({id,fn:'cancel'})+'\n'),{once:true});
  });
}
const later=fn=>(...args)=>ask({},fn,...args);
const direct=fn=>(...args)=>now(fn,...args);
const lazy=(object,name,make)=>Object.defineProperty(object,name,{configurable:true,enumerable:true,get(){const value=make();Object.defineProperty(object,name,{value,enumerable:true});return value;}});

const desktop={
  // builds
  validateTools:value=>now('tools.validate',value),
  detectTools:(current={})=>ask({},'tools.detect',current),
  optimizationFlag:(project,configuration)=>now('build.optimization',project??null,configuration),
  fingerprint:direct('build.fingerprint'),
  diagnosticsFrom:direct('build.diagnostics'),
  prepareBuild:request=>ask({},'build.prepare',request),
  build:(plan,{signal,onOutput}={})=>ask({signal,onText:onOutput},'build.run',plan),
  prepareRa:({project,tools,directory})=>ask({},'ra.prepare',{project,tools,directory}),
  // project folders
  safeName:direct('folder.name'),
  createWorkspace:async(...args)=>keepState({},await ask({},'folder.create',...args)),
  openWorkspace:async directory=>{const {text,state}=await ask({},'folder.open',directory);return {text,state:keepState({},state)};},
  saveWorkspace:async(state,text)=>{const saved=await ask({},'folder.save',state?.handle??null,text);keepState(state,saved);return state.directory;},
  forceWorkspace:async(state,text)=>{const saved=await ask({},'folder.overwrite',state?.handle??null,text);keepState(state,saved);return state.directory;},
  checkWorkspace:state=>ask({},'folder.check',state?.handle??null),
  recover:later('folder.recover'),
  // Answered when what was asked before it is done (the program keeps the order of the folder calls).
  flush:async()=>{await ask({},'folder.name','flush');},
  // updates
  compareVersions:direct('update.compare'),
  allowedUrl:direct('update.url'),
  releaseInfo:direct('update.release'),
  validateManifest:direct('update.manifest'),
  verifyFile:later('update.verify'),
  launchHelper:({pid=process.pid,...job})=>ask({},'update.helper',{...job,pid}),
  // boards
  openocdArgs:(executable,options={})=>ask({},'openocd.args',executable,options),
  openocdHint:log=>now('openocd.hint',String(log??'')),
  chooseStlink:async(board,preferred,list)=>ask({},'stlink.choose',board,preferred,await list()),
  assignStlinks:async(items,list)=>ask({},'stlink.assign',items,await list()),
  jlink:{
    programScript:direct('jlink.script'),commonArgs:direct('jlink.args'),gdbServerArgs:direct('jlink.serverArgs'),gdbServerOf:direct('jlink.server'),jlinkHint:direct('jlink.hint'),
    chooseJlink:async(preferred,list)=>ask({},'jlink.choose',preferred,await list()),
    programJlink:({onOutput,...job})=>ask({onText:onOutput},'jlink.program',job)
  },
  // tools
  installPlan:direct('install.plan'),
  installTools:(ids,{root,signal,onProgress}={})=>ask({signal,onEvent:onProgress},'install.run',ids,root??null),
  configureTools:later('ide.configure'),
  // GDB
  parseRecord:direct('gdb.parse'),quote:direct('gdb.quote'),
  FOLDER:'STMSimulatorProjects'
};
lazy(desktop,'TOOL_KEYS',()=>now('tools.keys'));
lazy(desktop.jlink,'JLINK_DEVICES',()=>({R7FA6E10F:now('jlink.device','R7FA6E10F')}));

function keepState(state,{hashes,ioc,...rest}){return Object.assign(state,rest,{hashes:new Map(hashes.filter(([,hash])=>hash!==null)),ioc:ioc??undefined});}
/** The SDK sources (definitions, completion). */
desktop.SdkIndex=class{
  definition(...args){return ask({},'sdk.definition',...args);}
  names(...args){return ask({},'sdk.names',...args);}
  members(...args){return ask({},'sdk.members',...args);}
  file(...args){return ask({},'sdk.file',...args);}
  relative(...args){return ask({},'sdk.relative',...args);}
};
/** Something the program keeps between calls, by its number. */
class Kept{constructor(...args){this.handle=ask({},...args);this.handle.catch(()=>{});}async ask(fn,...args){return ask({},fn,await this.handle,...args);}async flush(){await this.handle;}}
desktop.Projects=class extends Kept{
  constructor(userData,{home,defaultParent=home&&path.join(home,desktop.FOLDER)}={}){super('projects.new',userData,defaultParent??null);}
  async importFolder(){return await this.ask('projects.importFolder')??undefined;}
};
for(const name of ['parent','setParent','knownParent','setImportFolder','defaults','recent','has','record','forget'])desktop.Projects.prototype[name]=function(...args){return this.ask('projects.'+name,...args);};
desktop.Diagnostics=class extends Kept{
  constructor(profile,version,options={}){super('log.new',profile,version,options);}
  record(event){return this.ask('log.record',event);}
};
module.exports=desktop;
