// Runs the recorders (src/trace.js, src/variable-graph.js) and the debugger's reads (src/debug-tools.js) of any version
// on fixed inputs and gives what they answered: for the comparison with the modules before they moved to Rust (feature
// 62 stage 7, feature 63 ③). `load(file)` imports a module of that version.
const random=seed=>()=>{seed=seed*48271%2147483647;return seed/2147483647;};
const said=run=>{try{return run();}catch(error){return {error:error.message};}};

export async function replayWaves(load){
 const {WaveRecorder,waveSvg}=await load('trace.js'),out=[];
 for(const [seed,limit]of [[7,40],[11,9],[23,5000]]){
  const next=random(seed),r=new WaveRecorder(undefined,limit);let t=0,values={};
  for(let i=0;i<400;i++){
   const what=next();t+=what<.25?0:what<.3?-3:Math.round(next()*4e6)/1e3;t=Math.max(0,t);
   if(next()<.7)values={PA5:next()<.3?null:Math.round(next()*3.3*128)/128,PA10:next()*3.3,PA0:next()<.5?3.3:0,PB1:-next()/1e7,PC13:undefined};
   r.record(t,i%50===3?null:{voltage:p=>values[p.slice(7)]});
   if(i===250)r.setChannels(['PB1','PA5','PA0','PC13']);if(i===300)r.clear();
   if(i%60===59)out.push([r.samples.length,r.dropped,r.samples.at(-1),waveSvg(r,[1,50,1000][i%3])]);
  }
  out.push(r.csv(),r.samples);
 }
 return out;
}
export async function replayVariables(load){
 const {VariableRecorder,variableChart,valueAxis,niceStep}=await load('variable-graph.js'),out=[];
 const state=r=>[r.count,r.micros,r.series.map(s=>[s.name,s.value,s.error,s.points.length,s.points.at(-1)])];
 for(const [seed,limit,intervalMs]of [[3,30,1],[5,20000,10],[17,11,.5]]){
  const next=random(seed),r=new VariableRecorder(['a','b,"c"','a','bad','arr'],{limit,intervalMs});let t=0;
  const read=name=>{if(name==='bad'&&next()<.6)throw new Error('정의되지 않은 이름: bad');if(name==='arr')return next()<.5?null:NaN;return next()<.2?Math.round(next()*9):(next()-.5)*10**Math.round(next()*12-6);};
  for(let i=0;i<500;i++){
   t+=next()<.05?-400:Math.round(next()*2e6)/1e3;t=Math.max(0,t);r.record(t,read);
   if(i===200)r.setVariables(['new','bad','b,"c"',...Array.from({length:9},(_,n)=>'v'+n)]);if(i===260)r.setInterval(5);if(i===330)r.setVariables(['bad','a']);if(i===400)r.clear();
   if(i%40===39)out.push(state(r),variableChart(r,{windowUs:[2e4,5e5,1e7][i%3],width:600,height:240}),variableChart(r,{windowUs:3e4,end:t/2}));
  }
  out.push(r.csv(),r.series.map(s=>s.points));
 }
 const next=random(29);
 for(let i=0;i<300;i++){const size=10**Math.round(next()*24-12);out.push(niceStep(size*next()),valueAxis(Array.from({length:Math.floor(next()*5)},()=>(next()-.5)*size)));}
 return out;
}

const SKETCH=`struct Leaf { int id; }; struct Node { int id; float level; struct Leaf *next; };
struct Node first; struct Leaf second;
int count=0; float ratio=0.1; bool on=true; char word[8]="a\\"b\\n"; int many[20]; int grid[2][3]={{1,2,3},{4,5,6}};
int *p; int *past; int zero=0;
int *lost(int n){ int local=n; int *q=&local; return q; }
int add(int x,int count) {
  int result=x+count;
  { int x=result*2; many[x%20]=x; result=x; }
  return result;
}
void setup(){ first.id=1; first.level=0.5; first.next=&second; second.id=2; p=&many[3]; past=lost(3); }
void loop(){
  int count2=add(count,3);
  count++;
  delay(10);
}`;
const HAL=`#include "main.h"
typedef struct { uint8_t tag; uint16_t data[3]; } Frame;
typedef union { uint32_t word; uint8_t bytes[4]; } Mix;
Frame frames[2]={{1,{10,20,30}},{2,{40,50,60}}}; Mix mix; volatile uint32_t ticks=0; const char *name="stm"; double wide=1e21; void (*handler)(void);
static void bump(Frame *f){ f->data[1]++; ticks+=f->tag; mix.word=ticks<<8; }
int main(void){ handler=0; while(1){
 bump(&frames[ticks&1]);
 }  }`;
const WATCHES=['count','ratio','on','word','many','grid','grid[1][2]','p','*p','p[1]','past','first','first.next->id','(uint8_t)(count-300)','count>1?ratio:-ratio','x','result','count2','many[25]','1/zero',
 'nothing','count=1','count++','add(1,2)','1; count','','   ','x'.repeat(251),'(','"text"',"'a'",'frames','frames[1].data','frames[ticks&1].tag','mix','mix.bytes[1]','&ticks','ticks','name','wide','handler','main','f','f->data[1]','sizeof(int)','GPIOA','hadc1','led1','R_PORT1','g_ioport','if(1)count=2','~count','!on'];
/** The debugger's tables, watches and plotted reads of programs stopped at many places. */
export async function replayDebug(load){
 const {Runtime}=await load('runtime.js'),{compile}=await load('parser.js'),{compileHal}=await load('hal-source.js'),{compileFsp}=await load('fsp-interp.js'),{HAL_CONSTANTS}=await load('hal.js');
 const {raDefaultMcu}=await load('ra-config.js');
 const {inspectRuntime,watchValue,...old}=await load('debug-tools.js');
 const plotted=(r,name)=>{if(r.numberOf)return r.numberOf(name);
  const v=old.numericValue(old.readExpression(r,old.watchExpression(name),[r.globals]));if(v===null)throw new Error('숫자 하나로 읽을 수 없는 값입니다(배열·구조체는 [0]·.멤버로 고르세요).');return v;};
 const programs=[[compile(SKETCH),{}],[compileHal(HAL,[]),{constants:HAL_CONSTANTS}],[compileFsp('#include "hal_data.h"\nint presses=2; static const bsp_io_port_pin_t led1=BSP_IO_PORT_01_PIN_00;\nvoid hal_entry(void){ int inside=4; while(1){ presses+=inside; } }\n',[],raDefaultMcu()),{}]];
 const out=[];
 for(const [program,options]of programs){
  const r=new Runtime(program,{...options,debug:{entry:true}}),seen=[];out.push(seen);
  const start=said(()=>{r.tick(0);});if(start)seen.push(start);
  for(let i=0;i<24&&r.debug.paused;i++){
   for(let frame=0;frame<=Math.min(2,r.frames.length);frame++)seen.push(said(()=>inspectRuntime(r,frame)),WATCHES.map(w=>said(()=>watchValue(r,w,frame))));
   seen.push(WATCHES.map(w=>said(()=>plotted(r,w))),[r.steps,r.allocations]);
   const failed=said(()=>{const mode=['into','into','over','into','out'][i%5];r.resume(mode==='out'&&r.depth<=1?'into':mode);r.tick(r.microTime/1000+50);});if(failed)seen.push(failed);
  }
 }
 return out;
}
/** What the fixture keeps of a list of answers: long texts and lists as their length and a hash. */
export function digest(answers){
 const short=v=>{const text=JSON.stringify(v===undefined?null:v);if(text.length<160)return JSON.parse(text);let h=2166136261;for(const c of text)h=Math.imul(h^c.codePointAt(0),16777619)>>>0;return [text.length,h];};
 return answers.map(v=>Array.isArray(v)&&v.length>30&&typeof v[0]!=='number'?v.map(short):short(v));
}
