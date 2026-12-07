// Orthogonal wire router for generated example circuits. The lattice, the search and the rip-up passes are on the Rust
// side (rust/stm-core/src/route.rs, feature 62); the places of the wire ends, header pins and part leads are looked up
// here and sent as numbers.
import {endpointInfo,PINS} from './pins.js';
import {terminalKeys} from './components.js';
import {rustExact} from './rust-core.js';

const flat=points=>points.flatMap(p=>[p.x,p.y]);
/**
 * Routes `wires` (objects with from/to) of `project` and returns {points:Map(id→bends), crossings}.
 * `bodies` are part body boxes; existing wires not in `wires` are treated as fixed obstacles.
 */
export function routeWires(project,wires,{bodies=[],origin={x:0,y:0},passes=2}={}){
 const info=id=>endpointInfo(id,project.components,project.surfaces);
 const ends=wires.map(w=>[info(w.from),info(w.to)]);
 if(ends.some(([a,b])=>!a||!b))throw new Error('배선 끝점을 찾지 못했습니다.');
 const fixedWires=project.wires.filter(w=>!wires.includes(w));
 const pins=project.surfaces?.board?.hidden?[]:PINS.map(p=>info(p.id)).filter(Boolean);
 const leads=project.components.flatMap(p=>terminalKeys(p).map(k=>info(`part:${p.id}:${k}`))).filter(Boolean);
 const fixedEnds=fixedWires.flatMap(w=>[info(w.from),info(w.to)]).filter(Boolean);
 const routed=rustExact('route_wires',ends.flatMap(([a,b])=>[a.x,a.y,b.x,b.y]),flat(fixedEnds),flat(pins),flat(leads),bodies.flatMap(b=>[b.left,b.right,b.top,b.bottom]),origin.x,origin.y,passes);
 if(routed.failed!==undefined){const e=new Error('부품을 가리지 않는 배선 경로를 찾지 못했습니다.');e.wire=wires[routed.failed];throw e;}
 const points=new Map();
 wires.forEach((w,k)=>{const at=routed.points[k],bends=[];for(let i=0;i<at.length;i+=2)bends.push({x:at[i],y:at[i+1]});points.set(w.id,bends);});
 return {points,crossings:routed.crossings};
}
