import {ALL_GPIO_PINS as GPIO_PINS,ALIASES,canonicalPin} from './pins.js';
// C <math.h> name → Math function; each also has a float form with an f suffix.
const MATH_FUNCTIONS={sin:'sin',cos:'cos',tan:'tan',asin:'asin',acos:'acos',atan:'atan',atan2:'atan2',sinh:'sinh',cosh:'cosh',tanh:'tanh',sqrt:'sqrt',cbrt:'cbrt',floor:'floor',ceil:'ceil',round:'round',trunc:'trunc',pow:'pow',log:'log',log10:'log10',log2:'log2',exp:'exp',hypot:'hypot',fabs:'abs',fmin:'min',fmax:'max',fmod:'fmod'};
import {rustExports as W,interpHost} from './rust-core.js';

// The interpreter is in Rust (rust/stm-core/src/interp; feature 62): it runs the program's tree and keeps its values
// (cells, arrays, structures, scopes). This file is the JavaScript side of it:
// - the scheduling of a program: time, execution contexts (main and nested interrupt handlers), timed events, pin
//   interrupts, and the Arduino functions (`call`), as before the move;
// - the object the HAL / FSP adapters and the debugger work with: its methods have the names and the results they
//   had, and a value of the program is an object of the shape it had ({kind:'array',cells}, {kind:'struct',fields},
//   a cell with value / dataType / constant …) that reads and writes the value on the Rust side — its "face".
const own=(o,k)=>Object.hasOwn(o,k);
const checkedNumber=v=>{if(typeof v!=='number'||!Number.isFinite(v))throw new Error('유한한 숫자가 필요합니다.');return v;};
const integer=v=>Math.trunc(checkedNumber(v));
const isArray=v=>v?.kind==='array', isPointer=v=>v?.kind==='pointer';

// ---- the transfer list: how values cross (rust/stm-core/src/interp/abi.rs) ----
const T={UNDEFINED:0,NULL:1,FALSE:2,TRUE:3,NUM:4,STR:5,FUNC:6,LIBRARY:7,DEVICE:8,INIT:9,DESIGNATED:10,ARRAY:11,STRUCT:12,POINTER:13,HOST:14,CELL:15,SCOPE:16};
const encoder=new TextEncoder(),decoder=new TextDecoder();
const SCRATCH=4096;let scratch=0;
function pushText(tag,text){
 if(text.length*3<=SCRATCH){scratch||=W.stm_alloc(SCRATCH);const {written}=encoder.encodeInto(text,new Uint8Array(W.memory.buffer,scratch,SCRATCH));W.ivm_x_push_str(tag,scratch,written);return;}
 const bytes=encoder.encode(text),at=W.stm_alloc(bytes.length);new Uint8Array(W.memory.buffer,at,bytes.length).set(bytes);W.ivm_x_push_str(tag,at,bytes.length);W.stm_free(at,bytes.length);
}
function readText(i){
 const length=W.ivm_x_str_len(i);if(!length)return '';
 const bytes=new Uint8Array(W.memory.buffer,W.ivm_x_str_ptr(i),length);
 if(length<24){let text='';for(let k=0;k<length;k++){const b=bytes[k];if(b>127)return decoder.decode(bytes);text+=String.fromCharCode(b);}return text;}
 return decoder.decode(bytes);
}
// A face is found again by its handle for as long as it lives; when it is gone the Rust side lets go of what it stood for.
const FACES=new Map();
const gone=new FinalizationRegistry(handle=>{if(FACES.get(handle)?.deref())return;FACES.delete(handle);W.ivm_release(handle);});
function bind(face,handle,rt){Object.defineProperty(face,'_h',{value:handle,writable:true,configurable:true});Object.defineProperty(face,'_rt',{value:rt,writable:true,configurable:true});FACES.set(handle,new WeakRef(face));gone.register(face,handle);return face;}
function faceOf(handle,make,rt){return FACES.get(handle)?.deref()??bind(make(),handle,rt);}
const MACHINES=new Map();
// One operation of the machine on the transfer list (abi.rs `operate`): its results are in the list afterwards.
function op(rt,code,a=0,b=0){
 const status=W.ivm_op(rt._m,code,a,b);if(status===0)return;
 if(status===5)throw new Error(readText(0));
 const error=rt._hostError;rt._hostError=null;throw error??new Error('실행기 오류');
}
/** What a cell has besides its value, by the number the Rust side knows it by. */
const CELL_PROPS={value:0,constant:1,dataType:2,pointeeType:3,volatile:4,async:5,cols:6,readOnly:7,owner:8};
class CellFace{}
for(const [name,prop]of Object.entries(CELL_PROPS))Object.defineProperty(CellFace.prototype,name,{enumerable:true,configurable:true,
 get(){op(this._rt,27,this._h,prop);return read(this._rt,0);},set(value){send(this._rt,value);op(this._rt,28,this._h,prop);}});
const cellFace=(handle,rt)=>faceOf(handle,()=>new CellFace(),rt);
class ScopeFace{
 get alive(){op(this._rt,44,this._h);return read(this._rt,0);}
 get cells(){return this._cells??=new Proxy(Object.create(null),scopeCells(this));}
}
const scopeFace=(handle,rt)=>faceOf(handle,()=>new ScopeFace(),rt);
const scopeCells=scope=>({
 get(_,name){if(typeof name!=='string')return undefined;sendText(name);op(scope._rt,42,scope._h);return W.ivm_x_len()?read(scope._rt,0):undefined;},
 has(_,name){if(typeof name!=='string')return false;sendText(name);op(scope._rt,42,scope._h);return W.ivm_x_len()>0;},
 set(_,name,cell){const handle=cellHandle(scope._rt,cell);W.ivm_x_clear();pushText(T.STR,name);W.ivm_x_push_handle(handle);op(scope._rt,43,scope._h);return true;},
 ownKeys(){op(scope._rt,41,scope._h);return readAll(scope._rt);},
 getOwnPropertyDescriptor(target,name){const value=this.get(target,name);return value===undefined?undefined:{value,enumerable:true,configurable:true,writable:true};}
});
class ArrayFace{
 get kind(){return 'array';}
 // The cells as an array: its length and an element are asked of the Rust side when they are read.
 get cells(){
  if(this._cells)return this._cells;
  const array=this,target=[],fill=()=>{const n=length();for(let i=0;i<n;i++)target[i]??=cellAt(i);return target;};
  const length=()=>{op(array._rt,29,array._h);return W.ivm_x_num(0);},cellAt=i=>{op(array._rt,30,array._h,i);return W.ivm_x_len()?read(array._rt,0):undefined;};
  const index=key=>{if(typeof key!=='string')return -1;const c=key.charCodeAt(0);if(c<48||c>57)return -1;const i=Number(key);return Number.isInteger(i)&&i>=0&&String(i)===key?i:-1;};
  return this._cells=new Proxy(target,{
   get(t,key){if(key==='length')return length();const i=index(key);if(i>=0)return t[i]??=cellAt(i);const value=fill()[key];return value;},
   has(t,key){const i=index(key);return i>=0?i<length():key in t;},
   ownKeys(t){return Reflect.ownKeys(fill());},
   getOwnPropertyDescriptor(t,key){fill();return Reflect.getOwnPropertyDescriptor(t,key);}
  });
 }
 get cols(){op(this._rt,31,this._h,0);return read(this._rt,0);}
 set cols(value){send(this._rt,value);op(this._rt,32,this._h,0);}
 get memory(){op(this._rt,31,this._h,1);const base=read(this._rt,0);if(base===undefined)return undefined;op(this._rt,31,this._h,2);return {base,size:read(this._rt,0)};}
 set memory(m){send(this._rt,m?.base,m?.size);op(this._rt,32,this._h,1);}
 get outside(){op(this._rt,31,this._h,3);const id=W.ivm_x_num(0);return id?this._rt._hosted[id]:undefined;}
 set outside(fn){send(this._rt,fn?hostId(this._rt,fn):0);op(this._rt,32,this._h,2);}
}
const arrayFace=(handle,rt)=>faceOf(handle,()=>new ArrayFace(),rt);
class StructFace{
 get kind(){return 'struct';}
 _info(){op(this._rt,34,this._h);return readAll(this._rt);}
 get type(){return this._type??=this._info()[0];}
 get fields(){
  if(this._fields)return this._fields;
  const names=this._info().slice(3),fields={};
  for(const name of names){sendText(name);op(this._rt,35,this._h);fields[name]=read(this._rt,0);}
  return this._fields=fields;
 }
 // A union: the member used last (undefined for a structure).
 get last(){const [,union,last]=this._info();return union?last:undefined;}
 set last(key){send(this._rt,key);op(this._rt,36,this._h);}
 get bytes(){op(this._rt,37,this._h);const all=readAll(this._rt);return all.length===1&&all[0]===undefined?undefined:all;}
 set bytes(bytes){if(bytes)send(this._rt,...bytes);else send(this._rt,undefined);op(this._rt,38,this._h);}
}
const structFace=(handle,rt)=>faceOf(handle,()=>new StructFace(),rt);
class DeviceFace{
 get kind(){return 'device';}
 // Asked for when first read (not while the transfer list is being read).
 _load(){if(!this._name){const rt=this._rt;op(rt,45,this._h);const [name,...args]=readAll(rt);this._name=name;this._args=args;}return this;}
 get name(){return this._load()._name;}
 get args(){return this._load()._args;}
}
const deviceFace=(handle,rt)=>faceOf(handle,()=>new DeviceFace(),rt);
function read(rt,i){
 switch(W.ivm_x_tag(i)){
  case T.UNDEFINED:return undefined;case T.NULL:return null;case T.FALSE:return false;case T.TRUE:return true;
  case T.NUM:return W.ivm_x_num(i);case T.STR:return readText(i);
  case T.FUNC:return {kind:'function',name:readText(i)};case T.LIBRARY:return {kind:'library',name:readText(i)};
  case T.DEVICE:return deviceFace(W.ivm_x_handle(i,0),rt);
  case T.INIT:{const n=W.ivm_x_open(i),end=W.ivm_x_len(),values=[];for(let k=end-n;k<end;k++)values.push(read(rt,k));return {kind:'initializer',values};}
  case T.DESIGNATED:{W.ivm_x_open(i);const end=W.ivm_x_len();return {kind:'designated',key:read(rt,end-3),index:read(rt,end-2),value:read(rt,end-1)};}
  case T.ARRAY:return arrayFace(W.ivm_x_handle(i,0),rt);case T.STRUCT:return structFace(W.ivm_x_handle(i,0),rt);
  case T.POINTER:{const array=W.ivm_x_handle(i,0),cell=W.ivm_x_handle(i,1);return array?{kind:'pointer',array:arrayFace(array,rt),index:W.ivm_x_num(i)}:cell?{kind:'pointer',cell:cellFace(cell,rt),...(W.ivm_x_num(i)?{index:W.ivm_x_num(i)}:{})}:{kind:'pointer',array:undefined,index:W.ivm_x_num(i)};}
  case T.HOST:return rt._hosted[W.ivm_x_num(i)];
  case T.CELL:return cellFace(W.ivm_x_handle(i,0),rt);case T.SCOPE:return scopeFace(W.ivm_x_handle(i,0),rt);
 }
 return undefined;
}
function readAll(rt){const n=W.ivm_x_len(),out=[];for(let i=0;i<n;i++)out.push(read(rt,i));return out;}
function hostId(rt,object){let id=rt._hostIds.get(object);if(id===undefined){id=rt._hosted.length;rt._hosted.push(object);rt._hostIds.set(object,id);}return id;}
// An object the adapter made itself — a cell {value, constant, dataType …}, {kind:'array',cells}, {kind:'struct',fields}
// — is given to the Rust side once and becomes the face of what is made there, so both sides keep seeing one thing.
function cellHandle(rt,cell){
 if(cell._h!==undefined)return cell._h;
 const described=Object.getOwnPropertyDescriptor(cell,'value'),live=!!(described&&(described.get||described.set));
 // A cell whose value is computed where it is (memory the adapter stands in for) keeps its value there.
 const settings={constant:cell.constant,dataType:cell.dataType,pointeeType:cell.pointeeType,volatile:cell.volatile,cols:cell.cols,readOnly:cell.readOnly,owner:cell.owner};
 const value=live?undefined:cell.value;
 prepare(rt,value);W.ivm_x_clear();push(rt,value);op(rt,40,0,live?hostId(rt,cell):0);
 const handle=W.ivm_x_handle(0,0);
 if(live)bind(cell,handle,rt);
 else{for(const name of Object.keys(CELL_PROPS))delete cell[name];Object.setPrototypeOf(cell,CellFace.prototype);bind(cell,handle,rt);}
 for(const [name,v]of Object.entries(settings))if(v!==undefined&&v!==false){if(name==='owner'&&v?._h===undefined)continue;send(rt,v);op(rt,28,handle,CELL_PROPS[name]);}
 return handle;
}
function arrayHandle(rt,array){
 if(array._h!==undefined)return array._h;
 const cells=array.cells,handles=cells.map(cell=>cellHandle(rt,cell)),{memory,outside,cols}=array;
 W.ivm_x_clear();for(const handle of handles)W.ivm_x_push_handle(handle);op(rt,33);
 const handle=W.ivm_x_handle(0,0);
 delete array.cells;delete array.kind;delete array.memory;delete array.outside;delete array.cols;
 Object.setPrototypeOf(array,ArrayFace.prototype);bind(array,handle,rt);array._cells=cells;
 if(memory)array.memory=memory;if(outside)array.outside=outside;if(cols)array.cols=cols;
 return handle;
}
function structHandle(rt,struct){
 if(struct._h!==undefined)return struct._h;
 const fields=struct.fields,entries=Object.entries(fields).map(([name,cell])=>[name,cellHandle(rt,cell)]),{type,last,bytes}=struct;
 W.ivm_x_clear();pushText(T.STR,String(type));W.ivm_x_push(last!==undefined?T.TRUE:T.FALSE);if(last===undefined)W.ivm_x_push(T.UNDEFINED);else pushText(T.STR,last);
 for(const [name,handle]of entries){pushText(T.STR,name);W.ivm_x_push_handle(handle);}
 op(rt,39);const handle=W.ivm_x_handle(0,0);
 delete struct.fields;delete struct.kind;delete struct.type;delete struct.last;delete struct.bytes;
 Object.setPrototypeOf(struct,StructFace.prototype);bind(struct,handle,rt);struct._fields=fields;struct._type=type;
 if(bytes)struct.bytes=bytes;
 return handle;
}
// Before a value is put in the list: the objects of the adapter in it are given to the Rust side (that uses the list).
function prepare(rt,value){
 if(value===null||typeof value!=='object')return;
 if(value._h!==undefined)return;
 switch(value.kind){
  case 'array':arrayHandle(rt,value);return;case 'struct':structHandle(rt,value);return;
  case 'pointer':if(value.array)prepare(rt,value.array);if(value.cell)cellHandle(rt,value.cell);return;
  case 'initializer':for(const v of value.values)prepare(rt,v);return;case 'designated':prepare(rt,value.value);return;
  case 'device':for(const v of value.args||[])prepare(rt,v);return;
  default:if(value.kind===undefined&&('value' in value)&&('constant' in value||'owner' in value||'dataType' in value))cellHandle(rt,value);
 }
}
function push(rt,value){
 switch(typeof value){
  case 'number':W.ivm_x_push_num(T.NUM,value);return;case 'string':pushText(T.STR,value);return;
  case 'undefined':W.ivm_x_push(T.UNDEFINED);return;case 'boolean':W.ivm_x_push(value?T.TRUE:T.FALSE);return;
  case 'object':{
   if(value===null){W.ivm_x_push(T.NULL);return;}
   if(value._h!==undefined){W.ivm_x_push_handle(value._h);return;}
   switch(value.kind){
    case 'function':pushText(T.FUNC,String(value.name));return;case 'library':pushText(T.LIBRARY,String(value.name));return;
    case 'pointer':W.ivm_x_push_pointer(value.array?._h??0,value.index??0,value.cell?._h??0);return;
    case 'initializer':for(const v of value.values)push(rt,v);W.ivm_x_close(T.INIT,value.values.length);return;
    case 'designated':push(rt,value.key);push(rt,value.index);push(rt,value.value);W.ivm_x_close(T.DESIGNATED,3);return;
    case 'device':{const args=value.args||[];pushText(T.STR,String(value.name));for(const v of args)push(rt,v);W.ivm_x_close(T.DEVICE,args.length+1);return;}
   }
  }
 }
 // Anything else is a value of this side: the program carries it around and gives it back.
 W.ivm_x_push_num(T.HOST,hostId(rt,value));
}
function send(rt,...values){for(const value of values)prepare(rt,value);W.ivm_x_clear();for(const value of values)push(rt,value);}
function sendText(text){W.ivm_x_clear();pushText(T.STR,text);}
// What the Rust side asks of this one in the middle of a program (abi.rs `host`): an error is kept here and the
// program is told to stop, so it leaves its blocks and calls the way an error of its own does.
interpHost.host=(machine,code,a,b)=>{
 const rt=MACHINES.get(machine)?.deref();if(!rt)return -1;
 try{return rt._asked(code,a,b);}catch(error){rt._hostError=error;return -1;}
};
const freed=new FinalizationRegistry(machine=>{MACHINES.delete(machine);W.ivm_free(machine);});
const FIELDS={steps:0,depth:1,loopDepth:2,allocations:3,maxArray:4,maxAllocations:5,microTime:6,polls:7,busyUs:8,atomic:9};
const SWITCHES={interruptsEnabled:20,pinPending:21,idleMain:22};

export class Runtime {
  constructor(program,api={}){
    this.program=program;this.api=api;this.gpio={};this.time=0;
    this._hosted=[null];this._hostIds=new Map();this._hostError=null;this._waiting=[];this._running=new Set();
    // What an adapter on the Rust side asks for by name: the runtime's own here, an adapter's shell adds its own.
    this._hostFns={event:(at,token)=>{this.event(at,()=>{this._list(81,token);});},warn:message=>{this.warn(message);},restart:()=>{this.restart();},
      describe:o=>String(o?.name??o?.kind??'[값]'),read:pin=>Number(!!this.api.read?.(pin)),pwmFrequency:(pin,hz)=>{this.pwmFrequency.set(pin,hz);}};
    {const text=encoder.encode(JSON.stringify(program.preludeNames?{...program,hidden:[...program.preludeNames]}:program)),at=W.stm_alloc(text.length);new Uint8Array(W.memory.buffer,at,text.length).set(text);this._m=W.ivm_new(at,text.length);W.stm_free(at,text.length);}
    if(!this._m)throw new Error('프로그램을 읽을 수 없습니다.');
    MACHINES.set(this._m,new WeakRef(this));freed.register(this,this._m);
    W.ivm_set(this._m,24,api.preciseTiming?1:0);W.ivm_set(this._m,25,api.invoke?1:0);W.ivm_set(this._m,26,api.memory?1:0);W.ivm_set(this._m,27,api.register?1:0);W.ivm_set(this._m,28,api.preempt?1:0);W.ivm_set(this._m,29,api.declareGlobals?1:0);
    this.location=null;this.finished=false;
    {const machine=this._m,debug={paused:false,mode:api.debug?.entry?'into':'continue',depth:0,breakpoints:new Set(api.debug?.breakpoints||[])};
     Object.defineProperty(debug,'enabled',{enumerable:true,get:()=>!!W.ivm_get(machine,23),set:on=>W.ivm_set(machine,23,on?1:0)});debug.enabled=!!api.debug;this.debug=debug;}
    this.events=[];this.nextId=1;this.nextOrder=1;this.timers=new Map();this.dmas=new Map();this.interrupts=new Map();this.pwm=new Map();this.pwmFrequency=new Map();this.warnings=[];
    this.contexts=[{name:'main',wake:0}];this.initGlobals();
    this.iterator=this.run();this.contexts[0].iterator=this.iterator;
  }
  initGlobals(){
    const api=this.api;
    const constants={HIGH:1,LOW:0,true:1,false:0,NULL:0,OUTPUT:'OUTPUT',INPUT:'INPUT',INPUT_PULLUP:'INPUT_PULLUP',INPUT_PULLDOWN:'INPUT_PULLDOWN',CHANGE:'CHANGE',RISING:'RISING',FALLING:'FALLING',LSBFIRST:0,MSBFIRST:1,DEC:10,HEX:16,OCT:8,BIN:2,PI:Math.PI};
    for(const [key,value]of Object.entries({...constants,...api.constants,...Object.fromEntries([...GPIO_PINS,...Object.keys(ALIASES)].map(p=>[p,p]))}))this.declareCell(key,value,true);
    for(const name of ['Serial','Serial1','Serial2','Wire','SPI','Timer','DMA'])this.declareCell(name,{kind:'library',name},true);
  }
  // Execution contexts: [0] is thread mode (main); higher entries are nested ISRs (strict LIFO).
  get wake(){return this.contexts[0].wake;}
  set wake(value){this.contexts[0].wake=value;}
  get top(){return this.contexts.at(-1);}
  get inIsr(){return this.contexts.length>1;}
  get inCallback(){return this.atomic>0||this.contexts.length>1;}
  warn(message){if(this.warnings.includes(message))return;this.warnings.push(message);if(this.warnings.length>50)this.warnings.shift();this.api.warn?.(message);}
  callStack(){const marks=new Map(this.contexts.slice(1).map(c=>[c.frameBase,c.irq]));return this.frames.map((f,i)=>({name:f.name,loc:f.loc,...(marks.has(i)?{irq:marks.get(i)}:{})})).reverse();}
  enterIsr(iterator,info={}){
    if(this.contexts.length>40)throw new Error('인터럽트 중첩 한도를 넘었습니다.');
    const ctx={...info,iterator,wake:this.microTime/1000,frameBase:this.frames.length};this.contexts.push(ctx);return this.stepContext(ctx);
  }
  stepContext(ctx){
    const next=ctx.iterator.next();
    if(next.done){if(ctx===this.contexts[0]){ctx.wake=Infinity;this.finished=true;}else{const i=this.contexts.lastIndexOf(ctx);if(i>0)this.contexts.splice(i,1);ctx.exit?.();}return;}
    const v=next.value;
    if(v?.kind==='debug-location'){
      const d=this.debug,stop=d.breakpoints.has(`${v.loc.file}:${v.loc.line}`)||d.mode==='into'||d.mode==='over'&&v.depth<=d.depth||d.mode==='out'&&v.depth<d.depth;
      if(stop){d.paused=true;this.time=Math.max(this.time,this.microTime/1000);return 'paused';}
      return 'debug';
    }
    if(v?.kind==='preempt')return;
    if(v?.kind==='reset'){this.restart();return 'reset';}
    ctx.wake=Math.max(ctx.wake,this.microTime/1000)+v;
  }
  // NVIC_SystemReset: thread and ISR state restart; external circuit state is kept.
  restart(){
    for(const pin of Object.keys(this.gpio))delete this.gpio[pin];
    this.events=[];this.timers.clear();this.dmas.clear();this.interrupts.clear();this.pwm.clear();this.pwmFrequency.clear();
    // The programs that were running are left where they are, then the program's own state starts over.
    for(const co of this._running)W.ivm_drop(co);this._running.clear();this._waiting=[];
    this._op(49);
    this.finished=false;this.resetCount=(this.resetCount||0)+1;
    this.initGlobals();
    this.api.reset?.(this);
    this.iterator=this.run();this.contexts=[{name:'main',wake:this.microTime/1000,iterator:this.iterator}];this.idleMain=false;
    this.api.changed?.(this.microTime);
  }
  budget(){if(++this.steps>30000)throw new Error('실행 한도를 넘었습니다. 반복문 안에 delay()를 넣으세요.');}
  // ---- the program's values and scopes: kept on the Rust side ----
  _op(code,a=0,b=0){op(this,code,a,b);}
  _one(code,a,b,...values){send(this,...values);op(this,code,a,b);return read(this,0);}
  _list(code,a,b,...values){send(this,...values);op(this,code,a,b);return readAll(this);}
  // A value and a list of numbers (the bytes of a transfer), however long.
  _numbers(code,a,b,first,numbers){prepare(this,first);W.ivm_x_clear();push(this,first);for(let i=0;i<numbers.length;i++)W.ivm_x_push_num(T.NUM,Number(numbers[i]));op(this,code,a,b);return readAll(this);}
  _cell(cell){return cellHandle(this,cell);}
  get globals(){return this._one(21);}
  get scopes(){op(this,22);return readAll(this);}
  set scopes(list){send(this,...list);op(this,23);}
  get frames(){
    op(this,24);const count=W.ivm_x_num(0),frames=[];for(let i=0;i<count;i++){op(this,25,i);const [name,file,line,...scopes]=readAll(this);frames.push({name,scopes,loc:file===undefined?undefined:{file,line}});}return frames;
  }
  get location(){op(this,26);const file=read(this,0);return file===undefined?null:{file,line:read(this,1)};}
  set location(loc){send(this,loc?.file,loc?.line);op(this,51);}
  // The globals by name: reading and writing one reads and writes its cell as it is.
  get vars(){
    const rt=this;
    return this._vars??=new Proxy(Object.create(null),{
      get(_,name){return typeof name==='string'?rt.globals.cells[name]?.value:undefined;},
      set(_,name,value){const cell=rt.globals.cells[name];if(!cell)return false;cell.value=value;return true;},
      has(_,name){return typeof name==='string'&&name in rt.globals.cells;},
      ownKeys(){return Reflect.ownKeys(rt.globals.cells);},
      getOwnPropertyDescriptor(_,name){const cell=typeof name==='string'?rt.globals.cells[name]:undefined;return cell?{value:cell.value,enumerable:true,configurable:true,writable:true}:undefined;}
    });
  }
  clone(value,owner){return this._one(13,0,0,value,owner);}
  scope(){return this._one(20);}
  pushScope(){return this._one(18);}
  popScope(){this._op(19);}
  declareCell(name,value,constant=false){return this._one(1,constant?1:0,0,String(name),value);}
  cell(name){return this._one(2,0,0,String(name));}
  get(cell){return this._one(3,this._cell(cell));}
  set(cell,value){W.ivm_set(this._m,10,this.contexts.length);const handle=this._cell(cell);return this._one(4,handle,0,value);}
  array(values,owner=this.scope()){return this._one(6,0,0,owner,...values);}
  pointer(value){return isArray(value)?{kind:'pointer',array:value,index:0}:value;}
  /**
   * The address of a pointer into memory the adapter stands in for (an array with `memory: {base, size}`: the RA data
   * flash, fsp-flash.js FLASH_METHODS.memory), else null. Such a pointer is an address: converted to an integer it is the
   * address, converted to another pointer type (a cast, a declaration, an assignment, a parameter) it reads the memory
   * as that type, and two of them compare by address.
   */
  memoryAddress(p){const m=isPointer(p)?p.array?.memory:null;return m?m.base+p.index*m.size:null;}
  retype(p,type){const address=this.memoryAddress(p);if(address===null||!type||!this.api.memory)return p;return this.api.memory(address,type,this)??p;}
  unionField(u,key){send(this,u,key);op(this,16);}
  /** A string literal as the character array it stands for (one per literal); other values as they are. */
  literal(p){return typeof p==='string'?this._one(8,0,0,p):p;}
  pointerCell(p,offset=0){return this._one(9,0,0,p,offset);}
  *invokeValue(value,args){
    if(value===0)throw new Error('NULL 함수 포인터를 호출했습니다.');
    if(value?.kind!=='function'||!own(this.program.functions,value.name))throw new Error('함수가 아닌 값을 호출했습니다.');
    return yield* this.invoke(value.name,args);
  }
  callback(value){if(value?.kind!=='function'||!own(this.program.functions,value.name))throw new Error('사용자 함수 이름을 콜백으로 지정하세요.');return value;}
  binary(operator,a,b,ta,tb){return this._one(17,0,0,operator,a,b,ta,tb);}
  typeLayout(type){sendText(String(type));op(this,10);return {size:W.ivm_x_num(0),alignment:W.ivm_x_num(1)};}
  typeSize(type){return this.typeLayout(type).size;}
  defaultValue(type,owner=this.scope()){return this._one(11,0,0,String(type),owner);}
  initialize(type,value,owner=this.scope()){return this._one(12,0,0,String(type),value,owner);}
  // ---- running: a program on the Rust side is driven from a generator here, as its generator was before ----
  _spawn(code,...values){send(this,...values);op(this,code);const co=W.ivm_x_num(0);this._running.add(co);return co;}
  // What the Rust side asks while a program runs: the adapter's functions, the Arduino functions, memory and
  // registers the adapter stands in for, and whether an interrupt is due.
  _asked(code,a,b){
    switch(code){
      case 1:{const [name,...args]=readAll(this),iterator=this.api.invoke(name,args,this);if(!iterator)return 0;
        const first=iterator.next();if(first.done){send(this,first.value);return 1;}this._waiting.push({iterator,value:first.value});return 2;}
      case 2:{const [name,...args]=readAll(this);let result;
        try{result=this.call(name,args);}catch(error){throw a&&/지원하지 않는 (함수|HAL API)/.test(error.message)?new Error('NULL 함수 포인터를 호출했습니다.'):error;}
        send(this,result);return 1;}
      case 3:{const [device,key,...args]=readAll(this);send(this,this.api.deviceCall?.(device,key,args,this)??0);return 1;}
      case 4:{const [object,key]=readAll(this),cell=this.api.register?.(object,key,this);if(!cell)return 0;const handle=cellHandle(this,cell);W.ivm_x_clear();W.ivm_x_push_handle(handle);return 1;}
      case 5:{const [type]=readAll(this),memory=this.api.memory?.(a,type,this);if(memory===null||memory===undefined)return 0;send(this,memory);return 1;}
      case 6:return this.api.preempt?.(this)?1:0;
      case 7:this.api.declareGlobals?.(this);return 1;
      case 8:send(this,this._hosted[a].value);return 1;
      case 9:this._hosted[a].value=read(this,0);return 1;
      case 11:{const [name,...args]=readAll(this),fn=this._hostFns[name];if(!fn)throw new Error('실행기: 모르는 함수 '+name);send(this,fn(...args));return 1;}
      case 10:{const message=this._hosted[a]?.(b);if(message===null||message===undefined)return 0;send(this,String(message));return 1;}
    }
    return 0;
  }
  *_drive(spawn){
    const co=spawn();let over=false;
    try{
      for(;;){
        W.ivm_set(this._m,10,this.contexts.length);
        let status,value;
        
          status=W.ivm_resume(co);
          if(status===0)value=read(this,0);
          else if(status===1)value=W.ivm_x_num(0);
          else if(status===3)value={kind:'debug-location',loc:{file:readText(0),line:W.ivm_x_num(1)},depth:W.ivm_x_num(2)};
          else if(status===5)value=readText(0);
        
        if(status===0){over=true;return value;}
        if(status===5){over=true;throw new Error(value);}
        if(status===6){over=true;const error=this._hostError;this._hostError=null;throw error??new Error('실행기 오류');}
        if(status===1||status===3){yield value;continue;}
        if(status===2){yield {kind:'preempt'};continue;}
        if(status===7){yield {kind:'reset'};continue;}
        // A function of the adapter is in the middle of its work (a delay, a transfer): what it yields is passed
        // on, and the program goes on with its result.
        const waiting=this._waiting.pop();let passed=waiting.value,finished=false;
        try{for(;;){const sent=yield passed;const next=waiting.iterator.next(sent);if(next.done){finished=true;send(this,next.value);break;}passed=next.value;}}
        finally{if(!finished)waiting.iterator.return?.();}
      }
    }finally{if(this._running.delete(co)&&!over)W.ivm_drop(co);}
  }
  /** An interrupt job of an adapter on the Rust side, as the generator the adapter's queue runs. */
  _job(token){return this._drive(()=>{op(this,82,token);const co=W.ivm_x_num(0);this._running.add(co);return co;});}
  *invoke(name,args=[]){return yield* this._drive(()=>this._spawn(47,String(name),...args));}
  /** The value of an expression tree where the program is (the debugger's watch). */
  *evaluate(expression){
    let text=EXPRESSIONS.get(expression);if(text===undefined){text=JSON.stringify(expression);EXPRESSIONS.set(expression,text);}
    return yield* this._drive(()=>this._spawn(48,text));
  }
  // The debugger's tables and watches and the variable graph's reads (rust/stm-core/src/interp/inspect.rs): the locals
  // and the globals at a frame of the call stack (0 = innermost) as rows, an expression as text, one as a number.
  variablesAt(frame=0){
    this._op(53,frame);const all=readAll(this);let at=0;
    const rows=()=>Array.from({length:all[at++]},()=>({name:all[at++],type:all[at++],value:all[at++]}));
    return {locals:rows(),globals:rows()};
  }
  watch(text,frame=0){sendText(text);this._op(54,frame);return readText(0);}
  numberOf(text){sendText(text);this._op(55);return W.ivm_x_num(0);}
  resume(mode='continue'){
    if(!['continue','into','over','out'].includes(mode))throw new Error('디버그 명령이 올바르지 않습니다.');
    this.debug.mode=mode;this.debug.depth=this.depth;this.debug.paused=false;
  }
  // program.entry: the calls start-up makes, in order (an FSP program: R_BSP_WarmStart for each start-up event when the
  // project defines it, then hal_entry), each at call depth 1 like main().
  *run(){return yield* this._drive(()=>this._spawn(46));}
  pin(name){if(this.api.pin)return this.api.pin(name);const pin=canonicalPin(name);if(!GPIO_PINS.includes(pin))throw new Error(`GPIO 핀 이름을 확인하세요: ${name}`);return pin;}
  setPinMode(pin,mode){this.pwm.delete(pin);this.gpio[pin]={mode,value:0};this.api.changed?.(this.microTime);}
  inputLevel(pin){return this.gpio[pin]?.mode==='ANALOG'?0:Number(!!this.api.read?.(pin));}
  interval(value,min=1){checkedNumber(value);if(value<min||value>3600000)throw new Error(`시간 범위: ${min}~3600000 ms`);return value;}
  // `pwm` ({duty, frequency}) marks an averaged PWM output: `value` is its average voltage (see solveCircuit).
  output(pin,value,pwm=null){if(this.gpio[pin]?.mode!=='OUTPUT')throw new Error(`${pin}: pinMode(${pin}, OUTPUT)을 먼저 설정하세요.`);this.api.beforeChange?.(this.microTime);this.gpio[pin].value=value;if(pwm)this.gpio[pin].pwm=pwm;else delete this.gpio[pin].pwm;this.api.level?.(pin,this.microTime,pwm?null:value);this.api.changed?.(this.microTime);this.pollInterrupts();}
  event(at,fn){if(this.events.length>=4096)throw new Error('예약 이벤트 한도를 넘었습니다.');this.events.push({at,fn,order:this.nextOrder++});}
  timer(period,callback,once=false){
    if(this.timers.size>=32)throw new Error('타이머는 32개까지 사용할 수 있습니다.');this.interval(period);this.callback(callback);
    const id=this.nextId++,timer={active:true};this.timers.set(id,timer);
    const fire=()=>{if(!timer.active)return;if(once){timer.active=false;this.timers.delete(id);}else this.event(this.microTime/1000+period,fire);this.runCallback(callback);};
    this.event(this.microTime/1000+period,fire);return id;
  }
  runCallback(callback){this.atomic++;try{if(callback.host){callback.host();return;}const iterator=this.invoke(callback.name,callback.args||[]),r=iterator.next();if(!r.done){iterator.return();throw new Error('콜백에서 대기할 수 없습니다.');}}finally{this.atomic--;}}
  pollInterrupts(){
    if(!this.api.read)return;
    for(const [pin,s]of this.interrupts){const state=this.inputLevel(pin);const fired=state!==s.previous&&(s.mode==='CHANGE'||(s.mode==='RISING'&&state)||(s.mode==='FALLING'&&!state));s.previous=state;if(fired&&!s.pending){s.pending=true;this.pinPending=true;}}
  }
  format(args){const [value,base]=args;if(base!==undefined&&typeof value==='number'){if(Number.isInteger(value)&&[2,8,10,16].includes(base))return Math.trunc(value).toString(base).toUpperCase();if(Number.isInteger(base)&&base>=0&&base<=8)return value.toFixed(base);}if(isPointer(value)||isArray(value)){const p=this.pointer(value);let s='';for(let i=0;i<4096;i++){const n=this.get(this.pointerCell(p,i));if(n===0)return s;s+=String.fromCharCode(integer(n));}throw new Error('문자열 종료 문자가 없습니다.');}return args.map(String).join(' ');}
  call(name,args){
    const [a,b,c,d,e]=args;
    if(['pinMode','digitalWrite','digitalRead','analogRead','analogWrite','analogWriteFrequency','pulseIn','attachInterrupt','detachInterrupt','digitalPinToInterrupt'].includes(name)){
      const pin=this.pin(a);
      if(name==='pinMode'){if(!['OUTPUT','INPUT','INPUT_PULLUP','INPUT_PULLDOWN'].includes(b))throw new Error('pinMode 모드가 올바르지 않습니다.');this.setPinMode(pin,b);return 0;}
      if(name==='digitalWrite'){this.pwm.delete(pin);this.output(pin,b?3.3:0);return 0;}
      if(name==='analogWriteFrequency'){checkedNumber(b);if(b<1||b>2000)throw new Error('PWM 주파수 범위: 1~2000 Hz');this.pwmFrequency.set(pin,b);return 0;}
      if(name==='analogWrite'){
        const duty=Math.max(0,Math.min(255,checkedNumber(b)))/255;this.pwm.delete(pin);
        if(!this.api.pwmEnabled||duty===0||duty===1){this.output(pin,3.3*duty,duty>0&&duty<1?{duty,frequency:this.pwmFrequency.get(pin)||500}:null);return 0;}
        const period=1000/(this.pwmFrequency.get(pin)||500),state={high:true};this.pwm.set(pin,state);this.output(pin,3.3);
        const edge=()=>{if(this.pwm.get(pin)!==state)return;state.high=!state.high;this.output(pin,state.high?3.3:0);this.event(this.microTime/1000+period*(state.high?duty:1-duty),edge);};this.event(this.microTime/1000+period*duty,edge);return 0;
      }
      if(name==='digitalRead')return this.inputLevel(pin);
      if(name==='analogRead')return Math.round(Math.max(0,Math.min(3.3,this.api.voltage?.(pin)??0))/3.3*4095);
      if(name==='digitalPinToInterrupt')return pin;
      if(name==='attachInterrupt'){this.callback(b);if(!['CHANGE','RISING','FALLING'].includes(c))throw new Error('인터럽트 모드는 CHANGE/RISING/FALLING입니다.');this.interrupts.set(pin,{callback:b,mode:c,previous:this.inputLevel(pin),pending:false});return 0;}
      if(name==='detachInterrupt'){this.interrupts.delete(pin);return 0;}
      if(name==='pulseIn'){const timeout=c??1e6;if(![0,1].includes(b)||!Number.isFinite(timeout)||timeout<0||timeout>1e7)throw new Error('pulseIn 인수를 확인하세요.');if(this.gpio[pin]?.mode==='OUTPUT')throw new Error('pulseIn은 입력 핀에 사용하세요.');return this.gpio[pin]?.mode==='ANALOG'?0:this.api.pulseIn?.(pin,b,timeout,this.microTime)??0;}
    }
    if(name==='millis')return Math.floor(this.microTime/1000);
    if(name==='micros')return Math.floor(this.microTime);
    if(name==='delayMicroseconds'){if(this.inCallback)throw new Error('콜백에서 대기할 수 없습니다.');checkedNumber(a);if(a<0||a>1e6)throw new Error('delayMicroseconds 범위: 0~1000000 µs');this.microTime+=a;return 0;}
    if(name==='noInterrupts'){this.interruptsEnabled=false;return 0;}
    if(name==='interrupts'){this.interruptsEnabled=true;return 0;}
    if(name==='Timer.every'||name==='Timer.after')return this.timer(a,b,name==='Timer.after');
    if(name==='Timer.cancel'){const t=this.timers.get(a);if(t)t.active=false;this.timers.delete(a);return 0;}
    if(name==='DMA.start'||name==='DMA.write'){
      const pin=this.pin(a),buffer=this.pointer(b),length=integer(c),period=this.interval(d);if(length<1||length>4096)throw new Error('DMA 길이 범위: 1~4096');this.pointerCell(buffer,length-1);if(e!==undefined)this.callback(e);if(this.dmas.size>=8)throw new Error('DMA 채널은 8개까지 사용할 수 있습니다.');
      const id=this.nextId++,state={active:true,index:0};this.dmas.set(id,state);
      const transfer=()=>{if(!state.active)return;const cell=this.pointerCell(buffer,state.index);if(name==='DMA.start')this.set(cell,this.call('analogRead',[pin]));else this.call('analogWrite',[pin,this.get(cell)]);state.index++;if(state.index>=length){state.active=false;this.dmas.delete(id);if(e)this.runCallback(e);}else this.event(this.microTime/1000+period,transfer);};this.event(this.microTime/1000+period,transfer);return id;
    }
    if(name==='DMA.busy')return Number(this.dmas.has(a));
    if(name==='DMA.cancel'){const s=this.dmas.get(a);if(s)s.active=false;this.dmas.delete(a);return 0;}
    if(name==='strcmp'||name==='strncmp'){const x=this.format([a]),y=this.format([b]),n=name==='strncmp'?c:Infinity,p=x.slice(0,n),q=y.slice(0,n);return p===q?0:p<q?-1:1;}
    if(name==='Serial.begin')return 0;
    if(name==='Serial.println'||name==='Serial.print'){this.api.print?.(this.format(args));return 0;}
    if(name==='Serial.available')return this.api.serialAvailable?.()??0;
    if(name==='Serial.read')return this.api.serialRead?.()??-1;
    if(name==='Serial.write'){this.api.print?.(typeof a==='number'?String.fromCharCode(a&255):String(a));return 1;}
    if(name==='constrain')return Math.max(b,Math.min(c,a));
    if(name==='map'){if(c===b)throw new Error('map 입력 범위가 0입니다.');return (a-b)*(e-d)/(c-b)+d;}
    if(name==='bitRead')return (integer(a)>>>integer(b))&1;
    if(name==='abs')return Math.abs(checkedNumber(a));if(name==='min')return Math.min(...args.map(checkedNumber));if(name==='max')return Math.max(...args.map(checkedNumber));
    // <math.h>: the double functions and their float (…f) forms (sqrtf, fabsf, atan2f …).
    {const key=Object.hasOwn(MATH_FUNCTIONS,name)?name:name.endsWith('f')&&Object.hasOwn(MATH_FUNCTIONS,name.slice(0,-1))?name.slice(0,-1):null;
     if(key==='fmod'){const [x,y]=args.map(checkedNumber);if(y===0)throw new Error('fmod: 0으로 나눌 수 없습니다.');return x%y;}
     if(key){const value=Math[MATH_FUNCTIONS[key]](...args.map(checkedNumber));if(!Number.isFinite(value))throw new Error('수학 함수 결과가 유효하지 않습니다.');return value;}}
    if(['int','long','byte','char','uint8_t','uint16_t','uint32_t','float','double'].includes(name)){const value=checkedNumber(a);return ['float','double'].includes(name)?value:['byte','char','uint8_t'].includes(name)?integer(value)&255:name==='uint16_t'?integer(value)&65535:integer(value);}
    if(name==='String')return this.format(args);
    if(this.api.call){const result=this.api.call(name,args,this);if(result!==undefined)return result;}
    throw new Error(`지원하지 않는 함수: ${name}`);
  }
  tick(target){
    if(this.debug.paused)return;
    if(!Number.isFinite(target)||target<0)throw new Error('시뮬레이션 시간이 올바르지 않습니다.');this.steps=0;this.allocations=0;let count=0;this.pollInterrupts();
    if(this.idleMain){this.idleMain=false;this.contexts[0].wake=this.microTime/1000;}
    while(true){
      if(++count>4000)throw new Error('시간당 실행 한도를 초과했습니다. 주파수나 반복 횟수를 줄이세요.');
      if(this.interruptsEnabled){this.pinPending=false;for(const state of this.interrupts.values())if(state.pending){state.pending=false;this.runCallback(state.callback);}}
      this.api.poll?.(this);if(this.debug.paused)return;
      this.events.sort((a,b)=>a.at-b.at||a.order-b.order);const ctx=this.top,event=this.events[0],at=Math.min(ctx.wake,event?.at??Infinity);if(at>target)break;
      this.time=Math.max(this.time,at);this.microTime=Math.max(this.microTime,at*1000);this.api.advance?.(this.microTime);
      if(event&&event.at<=ctx.wake){this.events.shift();event.fn();}
      else{const step=this.stepContext(ctx);if(step==='paused')return;if(step==='debug')count--;}
      this.pollInterrupts();
    }
    this.time=target;this.microTime=Math.max(this.microTime,target*1000);this.api.advance?.(this.microTime);
  }
}
const EXPRESSIONS=new WeakMap();
for(const [name,field]of Object.entries(FIELDS))Object.defineProperty(Runtime.prototype,name,{configurable:true,get(){return W.ivm_get(this._m,field);},set(value){W.ivm_set(this._m,field,Number(value));}});
for(const [name,field]of Object.entries(SWITCHES))Object.defineProperty(Runtime.prototype,name,{configurable:true,get(){return !!W.ivm_get(this._m,field);},set(value){W.ivm_set(this._m,field,value?1:0);}});
