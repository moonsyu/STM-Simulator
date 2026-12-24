// Runs a recorded list of steps on a signals module (src/signals.js of any version) and gives what each step answered:
// for the comparison with the module before it moved to Rust (feature 62 stage 7, feature 63 ③).
const plain=v=>v===undefined?'<undefined>':typeof v==='number'&&!Number.isFinite(v)?`<${v}>`:Array.isArray(v)?v.map(plain):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,x])=>[k,plain(x)])):v;
export function replaySignals(M,ops){
 let r,noise;
 const steps={
  new:options=>{r=new M.SignalRecorder(options);},
  noise:(cfg,seed)=>{noise=new M.NoiseModel(cfg??undefined,seed);return noise.cfg;},
  define:(id,options)=>{const c=r.define(id,options);return {id:c.id,label:c.label,pins:c.pins,protocol:c.protocol,group:c.group,params:c.params,idle:c.idle};},
  uart:(id,at,value,options)=>{const f=M.encodeUart(at,value,{...options,noise});r.write(id,f.edges);return {...f,again:M.sampleUart(f.edges,at,options)};},
  i2c:(id,at,{acks,...options})=>{const asked=[],f=M.encodeI2c(at,{...options,noise,ackFn:(i,seen)=>{asked.push([i,seen]);return acks[i];}});r.write(id+'.scl',f.scl);r.write(id+'.sda',f.sda);return {...f,asked};},
  spi:(id,at,value,{answer,...options})=>{const f=M.encodeSpi(at,value,{...options,noise,answer:answer==='echo'?v=>v:answer==='not'?v=>v^255:answer});for(const k of ['sck','mosi','miso'])r.write(`${id}.${k}`,f[k]);return f;},
  frames:(id,at,list,options)=>{const f=M.encodeSpiFrames(at,list,{...options,noise});for(const k of ['sck','mosi','miso'])r.write(`${id}.${k}`,f[k]);r.span(id+'.sck',{fromUs:at,toUs:f.endUs,bits:options.bits,lsbFirst:options.lsbFirst});return f;},
  sync:(id,at,value,options)=>{const f=M.encodeUsartSync(at,value,{...options,noise});r.write(id+'.ck',f.ck);r.write(id+'.tx',f.tx);return {...f,rising:M.risingSamples(f.ck,f.tx),part:M.risingSamples(f.ck,f.tx,at+20,at+60),level:M.levelAt(f.tx,at+30),before:M.levelAt(f.tx,at-1e4,0)};},
  write:(id,edges)=>{r.write(id,edges);},edge:(id,us,level)=>{r.edge(id,us,level);},
  draw:what=>[()=>noise.random(),()=>noise.flip(),()=>noise.glitch(),()=>noise.jitter()][what](),
  decode:(id,protocol)=>r.decode(id,protocol),channels:()=>r.channels(),samples:(...a)=>r.samples(...a),level:(...a)=>r.level(...a),clear:()=>{r.clear();},
  state:()=>({state:noise.state,counts:noise.counts,active:noise.active,lines:[...r.map.values()].map(c=>[c.id,c.idle,c.dropped,c.edges])}),
 };
 return ops.map(([op,...args])=>{try{return plain(steps[op](...args));}catch(e){return {error:e.message};}});
}
