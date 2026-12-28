// The wave view: the pin voltages of a run at every change, and their SVG. The samples, their limit and the CSV text are
// on the Rust side (rust/stm-core/src/record.rs, feature 62 stage 7); the class holds the recorder by its address.
import {rustExports as wasm,rustFn} from './rust-core.js';
import {input,output} from './rust-lists.js';
import {owns} from './emu/core.js';

export class WaveRecorder {
  constructor(channels=['PA5','PA10','PA0','PC13'],limit=12000){this.channels=[...channels];this.ptr=owns(this,'stm_waves_free',wasm.stm_waves_new(channels.length,limit));}
  get count(){return wasm.stm_waves_get(this.ptr,0);}
  get dropped(){return wasm.stm_waves_get(this.ptr,1);}
  /** The time of the newest sample (0: none). */
  get end(){return wasm.stm_waves_get(this.ptr,2)||0;}
  get samples(){return this.since(-Infinity);}
  /** The samples from a time on: {micros, values: [volts or null, …]}. */
  since(micros){
    wasm.stm_waves_read(this.ptr,micros);const all=[...output()],n=this.channels.length+1;
    return Array.from({length:all.length/n},(_,i)=>({micros:all[i*n],values:all.slice(i*n+1,i*n+n).map(v=>Number.isNaN(v)?null:v)}));
  }
  clear(){wasm.stm_waves_clear(this.ptr,this.channels.length);}
  setChannels(channels){this.channels=[...channels];this.clear();}
  record(micros,result){input(this.channels.map(p=>result?.voltage('signal:'+p)??NaN));wasm.stm_waves_record(this.ptr,micros);}
  csv(){return rustFn('waves_csv',this.ptr,this.channels);}
}

export function waveSvg(recorder,windowMs=1000){
  const width=880,height=190,left=55,right=870,row=39,end=Math.max(windowMs*1000,recorder.end),start=end-windowMs*1000;
  const samples=recorder.since(start),colors=['#16a085','#368bd6','#ca8520','#9465cf'];
  const x=t=>left+(t-start)/(end-start)*(right-left);
  let svg=`<svg viewBox="0 0 ${width} ${height}" role="img" aria-label="시간에 따른 핀 전압 파형">`;
  for(let i=0;i<=5;i++){const px=left+i*(right-left)/5;svg+=`<path d="M${px} 6V164" stroke="#dce5eb"/><text x="${px}" y="184" text-anchor="middle" font-size="9" fill="#778b99">${((start+(end-start)*i/5)/1000).toFixed(windowMs<10?2:0)} ms</text>`;}
  recorder.channels.forEach((pin,index)=>{
    const baseline=35+index*row,y=v=>baseline-Math.max(-.3,Math.min(5.5,v))*5;
    svg+=`<text x="2" y="${baseline-8}" font-size="10" fill="${colors[index]}">${pin}</text><path d="M${left} ${baseline}H${right}" stroke="#e6edf1"/><text x="2" y="${baseline+3}" font-size="8" fill="#9aaab4">0–5 V</text>`;
    let path='',connected=false;for(const sample of samples){const value=sample.values[index];if(value==null){connected=false;continue;}path+=`${connected?'L':'M'}${x(sample.micros).toFixed(2)} ${y(value).toFixed(2)}`;connected=true;}
    svg+=`<path class="trace-channel" data-channel="${pin}" d="${path}" fill="none" stroke="${colors[index]}" stroke-width="1.5"/>`;
  });
  return svg+'</svg>';
}
