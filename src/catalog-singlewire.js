// Microsecond-level sensor responses are driven by actual GPIO edges and wiring. The protocols (DS18B20, DHT11/22, URM09
// trigger) are in Rust (rust/stm-core/src/observers.rs, feature 62 stage 7).
import {Observer,WATCH} from './observer.js';

const kindOf=id=>id==='urm09-trig-3'?WATCH.urm09:id.startsWith('ds18b20')?WATCH.ds18b20:id.startsWith('dht11')?WATCH.dht11:WATCH.dht22;
export class CatalogSingleWire {
 constructor(){this.states=new Map();}
 update(project,result,us,runtime){
  if(!result||result.fault)return;
  for(const p of project.components.filter(p=>p.type==='catalog_singlewire')){
   const kind=kindOf(p.catalogVariant),pin=n=>`part:${p.id}:p${n}`,v=n=>result.voltage(pin(n))??NaN;
   let s=this.states.get(p.id);if(!s){s=new Observer(kind);this.states.set(p.id,s);}
   const data=Object.keys(runtime.gpio).find(k=>result.uf.find('signal:'+k)===result.uf.find(pin(3))),gpio=runtime.gpio[data];
   const [powered,drives]=s.step([v(1),v(2),data?1:0,gpio?.mode==='OUTPUT'?1:0,gpio?.value??NaN,kind===WATCH.urm09?p.distance??100:p.temperature??25,p.humidity??50],us);
   if(!powered||!data){p.catalogState.low=false;p.catalogState.high=false;result.parts[p.id]={...result.parts[p.id],powered:false,on:false};continue;}
   p.catalogState[kind===WATCH.urm09?'high':'low']=drives!==0;
   result.parts[p.id]={...result.parts[p.id],powered:true,on:true,temperature:p.temperature,humidity:p.humidity,distance:p.distance};
  }
 }
}
