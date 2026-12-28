// Variable graph, as STM Studio / STM32CubeMonitor draw it: global variables of the running program read every
// sample interval (simulation time) and plotted as value-over-time lines. Works with the C interpreter session and
// the ARM GCC firmware emulator session: each gives readVariable(name) → number (see session.js / firmware-session.js).
import {rustExports as wasm,rustFn} from './rust-core.js';
import {input,output} from './rust-lists.js';
import {owns} from './emu/core.js';

export const MAX_PLOTS=8;
export const COLORS=['#4f8cff','#f0883e','#3fb950','#d2a8ff','#ff7b72','#e3b341','#39c5cf','#db61a2'];
export const INTERVALS_MS=[1,5,10,50,100];
export const WINDOWS_S=[1,5,10,30,60];

/** One plotted variable: its name, why it could not be read last (''), and its points and last value on the Rust side. */
class Series{
 constructor(recorder,index,name,error=''){this.recorder=recorder;this.index=index;this.name=name;this.error=error;}
 get value(){const v=wasm.stm_vars_get(this.recorder.ptr,2,this.index);return Number.isNaN(v)?null:v;}
 get points(){return this.between(-Infinity,Infinity);}
 /** The points [micros, value] between two times; with `before`, the last one before them too. */
 between(from,to,before=false){wasm.stm_vars_points(this.recorder.ptr,this.index,from,to,before);const all=output();return Array.from({length:all.length/2},(_,i)=>[all[i*2],all[i*2+1]]);}
}
// The samples, the interval, the limit and the CSV text are in rust/stm-core/src/record.rs (feature 62 stage 7).
export class VariableRecorder{
 constructor(names=[],{intervalMs=10,limit=20000}={}){this.ptr=owns(this,'stm_vars_free',wasm.stm_vars_new(intervalMs*1000,limit));this.series=[];this.setVariables(names);}
 /** Keeps the samples of names already plotted; new names start empty. */
 setVariables(names){const old=new Map(this.series.map(s=>[s.name,s.error]));this.series=rustFn('vars_names',this.ptr,names).map((name,i)=>new Series(this,i,name,old.get(name)));}
 setInterval(ms){wasm.stm_vars_interval(this.ptr,ms*1000);}
 clear(){wasm.stm_vars_clear(this.ptr);for(const s of this.series)s.error='';}
 get count(){return wasm.stm_vars_get(this.ptr,0,0);}
 get micros(){return wasm.stm_vars_get(this.ptr,1,0);}
 /** Called on every circuit step; samples once per interval. `read(name)` throws or returns a number. */
 record(micros,read){
  if(!wasm.stm_vars_due(this.ptr,micros))return;
  for(const s of this.series){
   let v=NaN;
   try{v=read(s.name);if(typeof v!=='number'||!Number.isFinite(v))throw new Error('숫자 하나로 읽을 수 없는 값입니다(배열·구조체는 [0]·.멤버로 고르세요).');s.error='';}
   catch(error){s.error=error.message;v=NaN;}
   wasm.stm_vars_put(this.ptr,s.index,v);
  }
 }
 csv(){return rustFn('vars_csv',this.ptr);}
}

export const niceStep=raw=>wasm.stm_nice_step(raw);
/** Value axis over the visible points: nice ticks, a little room above and below, ±1 around a flat line. */
export function valueAxis(values){input(values);wasm.stm_value_axis();const [min,max,step]=output();return {min,max,step};}
const fmtTime=us=>us>=1e6?(us/1e6).toFixed(us%1e6?1:0)+' s':(us/1000).toFixed(0)+' ms';
const fmtValue=v=>Math.abs(v)>=1e6||(Math.abs(v)<1e-3&&v!==0)?v.toExponential(2):String(Number(v.toPrecision(6)));

/** SVG of the recorder's last `windowUs` (ending at `end`, default the newest sample time). */
export function variableChart(recorder,{windowUs=10e6,width=880,height=260,end}={}){
 const left=64,right=width-12,top=10,bottom=height-24;
 end=Math.max(windowUs,end??recorder.micros);const start=end-windowUs;
 const visible=recorder.series.map(s=>s.between(start,end,true));
 const axis=valueAxis(visible.flat().map(p=>p[1]));
 const x=t=>left+(t-start)/windowUs*(right-left),y=v=>bottom-(v-axis.min)/(axis.max-axis.min)*(bottom-top);
 let svg=`<svg class="vg-svg" viewBox="0 0 ${width} ${height}" width="${width}" height="${height}" role="img" aria-label="시간에 따른 변수 값 그래프">`;
 svg+=`<rect class="vg-plot" x="${left}" y="${top}" width="${right-left}" height="${bottom-top}"/>`;
 for(let v=axis.min,i=0;v<=axis.max+axis.step/2&&i<40;v+=axis.step,i++){const py=y(v).toFixed(1);svg+=`<line class="vg-grid" x1="${left}" y1="${py}" x2="${right}" y2="${py}"/><text class="vg-tick" x="${left-6}" y="${py}" text-anchor="end" dominant-baseline="middle">${fmtValue(Number(v.toPrecision(12)))}</text>`;}
 const tstep=niceStep(windowUs/8);for(let t=Math.ceil(start/tstep)*tstep;t<=end;t+=tstep){const px=x(t).toFixed(1);svg+=`<line class="vg-grid" x1="${px}" y1="${top}" x2="${px}" y2="${bottom}"/><text class="vg-tick" x="${px}" y="${height-6}" text-anchor="middle">${fmtTime(t)}</text>`;}
 svg+=`<text class="vg-axis" transform="translate(14 ${(top+bottom)/2}) rotate(-90)" text-anchor="middle">Value</text>`;
 svg+=`<clipPath id="vg-clip"><rect x="${left}" y="${top}" width="${right-left}" height="${bottom-top}"/></clipPath><g clip-path="url(#vg-clip)">`;
 visible.forEach((pts,i)=>{
  if(!pts.length)return;const color=COLORS[i%COLORS.length];
  svg+=`<polyline class="vg-line" data-series="${i}" stroke="${color}" points="${pts.map(([t,v])=>`${x(t).toFixed(1)},${y(v).toFixed(1)}`).join(' ')}"/>`;
  // Square markers, as STM Studio draws them, while the samples are far enough apart to see.
  if(pts.length<=150)svg+=pts.map(([t,v])=>`<rect class="vg-mark" fill="${color}" x="${(x(t)-2.5).toFixed(1)}" y="${(y(v)-2.5).toFixed(1)}" width="5" height="5"/>`).join('');
 });
 return svg+'</g></svg>';
}
