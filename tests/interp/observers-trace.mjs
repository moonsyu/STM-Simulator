// Runs a recorded list of steps on the parts that watch the circuit (src/sensors.js, passive-buzzer.js,
// device-motion.js, catalog-motion.js, catalog-singlewire.js, button-bounce.js of any version) and gives the readings
// after each step: for the comparison with the modules before they moved to Rust (feature 62 stage 7).
const plain=v=>v===undefined?'<undefined>':typeof v==='number'?(Number.isFinite(v)?v:`<${v}>`):ArrayBuffer.isView(v)?plain([...v]):Array.isArray(v)?v.map(plain):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,x])=>[k,plain(x)])):v;
/** `M`: {UltrasonicSignals, PassiveBuzzers, MotionDevices, CatalogMotion, CatalogSingleWire, ButtonBounce, modulePowered}. */
export function replayObservers(M,ops){
 const watch={sensors:new M.UltrasonicSignals(),buzzers:new M.PassiveBuzzers(),motion:new M.MotionDevices(),catalog:new M.CatalogMotion(),wire:new M.CatalogSingleWire()};
 const project={components:[]};let volts={},parts={},nets={},gpio={},fault=false,now=0,due=[],polls=0,bounce=new M.ButtonBounce(0),pressed={};
 // (`events` is the program's queue; `fill` makes it look longer)
 let fill=0;
 const runtime={gpio,get events(){return {length:due.length+fill};},get microTime(){return now;},event(ms,run){due.push([ms*1000,run]);},pollInterrupts(){polls++;}};
 const result=()=>({fault,parts:structuredClone(parts),voltage:id=>volts[id]??null,uf:{find:id=>nets[id]??id}});
 const update=at=>{now=at;runtime.gpio=gpio;due.sort((a,b)=>a[0]-b[0]);while(due.length&&due[0][0]<=at)due.shift()[1]();
  const r=result(),seen={};for(const [name,call]of [['wire',()=>watch.wire.update(project,r,at,runtime)],['buzzers',()=>watch.buzzers.update(project,r,at)],['sensors',()=>watch.sensors.update(project,r,at)],['motion',()=>watch.motion.update(project,r,at,runtime,()=>{})],['catalog',()=>watch.catalog.update(project,r,at,runtime)]]){if(r.fault&&name!=='wire'&&name!=='buzzers'&&name!=='catalog')continue;try{call();}catch(e){seen[name]=e.message;}}
  return {...seen,parts:r.parts,echo:watch.sensors.echoHigh(at),signals:{...watch.motion.signals},state:structuredClone(project.components.map(p=>p.catalogState)),waiting:due.length,polls,powered:project.components.map(p=>M.modulePowered(p,r))};};
 const steps={
  parts:list=>{project.components=structuredClone(list);},set:(id,values)=>{Object.assign(project.components.find(p=>p.id===id)??{},values);},drop:id=>{project.components=project.components.filter(p=>p.id!==id);},
  volts:v=>{Object.assign(volts,v);},readings:v=>{parts=v;},nets:v=>{nets=v;},gpio:v=>{gpio=v;},fault:v=>{fault=v;},fill:n=>{fill=n;},at:update,
  // Many short steps: a wire that is driven, one [microseconds, voltages or gpio] at a time.
  run:list=>list.map(([at,v,g])=>{Object.assign(volts,v);if(g)gpio={...gpio,...g};const r=update(at);return [r.parts,r.state];}),
  pulseIn:(pin,state,timeout,at)=>watch.sensors.pulseIn(project,result(),pin,state,timeout,at),
  bounce:ms=>{bounce=new M.ButtonBounce(ms);pressed={};return bounce.ms;},press:(target,at)=>{pressed=bounce.press(pressed,target,at);return [pressed,bounce.nextAt()];},flip:at=>{const n=bounce.apply(pressed,at);if(n)pressed=n;return [n,bounce.nextAt()];},clear:()=>{bounce.clear();return bounce.nextAt();},
 };
 return ops.map(([op,...args])=>{try{return plain(steps[op](...args));}catch(e){return {error:e.message};}});
}
