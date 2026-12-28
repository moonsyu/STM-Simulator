// Laying a circuit out on the breadboards: a complete example (an .ioc's circuit, a HAL example) or the parts a Docs example
// adds to a circuit. The plan, the arranger and the wires are on the Rust side (rust/stm-core/src/layout, feature 62); this
// file sends the circuit and puts the answer into the project.
import {activeBoard} from './pins.js';
import {rustExact} from './rust-core.js';

/** The answer's list in the project: a part or wire that was there stays the same object, for those who hold it. */
function put(list,next){
 const own=new Map(list.map(p=>[p.id,p]));
 return next.map(n=>{const p=own.get(n.id);if(!p)return n;for(const key of Object.keys(p))delete p[key];return Object.assign(p,n);});
}
/** Arranges `project` in place: all of it, or only the parts `partIds` (on the breadboard `preferredBoard` where they fit).
 *  `report` counts the wires added and the parts mounted. Throws a user-facing message when there is no room. */
export function arrangeExampleOnBreadboards(project,{partIds,preferredBoard,report}={}){
 const {components,wires,surfaces,boardId}=project;
 const done=rustExact('arrange_on_breadboards',{components,wires,surfaces,boardId},activeBoard(),{partIds:partIds??null,preferredBoard:preferredBoard??null});
 project.components=put(components,done.components);project.wires=put(wires,done.wires);
 if(done.surfaces!=null)project.surfaces=done.surfaces;
 if(report)for(const key of ['addedWires','mountedParts'])if(done[key])report[key]=(report[key]||0)+done[key];
 return project;
}
/** The breadboards of a circuit with their boxes, and the footprint of a part on them. */
export const exampleBreadboards=project=>rustExact('example_breadboards',{components:project.components,wires:[],surfaces:project.surfaces,boardId:project.boardId},activeBoard());
export const exampleBodyBounds=part=>rustExact('example_body_bounds',part);
