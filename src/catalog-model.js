// A project with catalog parts as the simulator runs it: every real part becomes its model. What each one becomes is
// worked out in Rust (rust/stm-core/src/catmodel.rs, feature 62 stage 7); here the model's settings are read from the
// part itself as they are now, and the wires and ids of the project are renamed as they are read.
import {catalogTies} from './catalog-topology.js';
import {partView} from './components.js';
import {CATALOG_BY_TYPE} from './catalog-defs.js';
import {rustFn} from './rust-core.js';

// Settings the user changes while the program runs.
const LIVE=['value','color','lux','temperature','humidity','position','switch','motion','axisX','axisY','ax','ay','az','gx','gy','gz','baud','distance','voltage','pattern','image'];
function modelPart(p,fields){
 const model={...p};
 for(const key of LIVE)if(Object.hasOwn(p,key))Object.defineProperty(model,key,{enumerable:true,get:()=>p[key]});
 delete model.attachA;delete model.attachB;delete model.attachments;
 return Object.assign(model,fields,{catalogState:{}});
}
export function physicalToModel(project){
 if(project.catalogModel||!project.components.some(p=>CATALOG_BY_TYPE[p.type]))return project;
 const {parts,renamed,ties}=rustFn('catalog_model',project.components.map(p=>CATALOG_BY_TYPE[p.type]?partView(p):null));
 const components=project.components.map((p,i)=>parts[i]?modelPart(p,parts[i]):p),convert=id=>renamed[id]||id;
 return {...project,components,get wires(){return project.wires.map(w=>({...w,from:convert(w.from),to:convert(w.to)}));},get catalogTies(){return [...ties,...project.components.flatMap(catalogTies).map(pair=>pair.map(convert))];},catalogModel:true,physicalEndpoint:convert};
}
export function physicalTopology(uf,project){return !project.physicalEndpoint?uf:{find:id=>uf.find(project.physicalEndpoint(id)),join:(a,b)=>uf.join(project.physicalEndpoint(a),project.physicalEndpoint(b))};}
export function physicalResult(result,project){if(!project.physicalEndpoint||!result)return result;return {...result,uf:physicalTopology(result.uf,project),voltage:id=>result.voltage(project.physicalEndpoint(id))};}
