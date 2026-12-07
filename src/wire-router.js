// Orthogonal wire router for generated example circuits. The endpoints, the lattice, the search and the rip-up passes
// are on the Rust side (rust/stm-core/src/route.rs and ends.rs, feature 62); this file sends the circuit and gives the
// answer the shape the callers read.
import {circuitOf} from './wire-ends.js';
import {rustExact} from './rust-core.js';

const ends=wires=>wires.map(w=>({from:w.from,to:w.to}));
/**
 * Routes `wires` (objects with from/to) of `project` and returns {points:Map(id→bends), crossings}.
 * `bodies` are part body boxes; existing wires not in `wires` are treated as fixed obstacles.
 */
export function routeWires(project,wires,{bodies=[],origin={x:0,y:0},passes=2}={}){
 const routed=rustExact('route_project',...circuitOf(project),ends(wires),ends(project.wires.filter(w=>!wires.includes(w))),bodies.flatMap(b=>[b.left,b.right,b.top,b.bottom]),origin.x,origin.y,passes);
 if(routed.failed!==undefined){const e=new Error('부품을 가리지 않는 배선 경로를 찾지 못했습니다.');e.wire=wires[routed.failed];throw e;}
 const points=new Map();
 wires.forEach((w,k)=>{const at=routed.points[k],bends=[];for(let i=0;i<at.length;i+=2)bends.push({x:at[i],y:at[i+1]});points.set(w.id,bends);});
 return {points,crossings:routed.crossings};
}
