// Jumper wire ends: one wire per hole, pin or part terminal (as on a real breadboard), and moving an existing end.
// The checks and the search for a free place are on the Rust side (rust/stm-core/src/ends.rs, feature 62); this file
// sends what they read of the circuit and writes the answer into the project.
import {activeBoard} from './pins.js';
import {partView} from './components.js';
import {rustExact} from './rust-core.js';

// What the Rust side reads of a part for its endpoints (a board part's pins follow its model) and of a wire.
const partsOf=components=>components.map(p=>p&&typeof p==='object'?{...partView(p),...(p.model!==undefined?{model:p.model}:{})}:p);
const wiresOf=wires=>wires.map(w=>w&&typeof w==='object'?{id:w.id,from:w.from,to:w.to}:w);
/** The circuit as the endpoint functions of the Rust side take it: components, surfaces, the board being edited. */
export const circuitOf=project=>[partsOf(project.components),project.surfaces,activeBoard()];

/** Why `id` cannot take a new wire end (null when it can). `ignoreWire` is the wire being moved. */
export function endpointBlocked(project,id,{ignoreWire}={}){return rustExact('endpoint_blocked',partsOf(project.components),wiresOf(project.wires),id,ignoreWire);}

/** The endpoint nearest to `point` within `radius` (circuit units), or null. */
export function endpointAt(project,point,radius=8){return rustExact('endpoint_at',...circuitOf(project),point.x,point.y,radius);}

/** Moves end `end` ('from' | 'to') of wire `wireId` to endpoint `id`. Throws a user-facing message when not allowed. */
export function moveWireEnd(project,wireId,end,id){
  if(!rustExact('move_wire_end',partsOf(project.components),wiresOf(project.wires),wireId,end,id))return false;
  project.wires.find(w=>w.id===wireId)[end]=id;return true;
}

// A free endpoint on the same net as `id` for a new wire end: `id` itself when free, else another hole of the same
// breadboard strip (a mounted lead's own row, or the row a taken board pin is wired to) or another header pin with the
// same signal. `taken` holds the wire ends already used; null when the net has no free place.
export function freeEquivalent(project,id,taken,avoid){return rustExact('free_equivalent',...circuitOf(project),wiresOf(project.wires),id,[...taken],avoid);}
/** Moves ends of the wires `wireIds` that share a pin/hole or sit on a mounted lead to free places of the same net. */
export function legalizeWireEnds(project,wireIds){
  const moves=rustExact('legalize_wire_ends',...circuitOf(project),wiresOf(project.wires),[...wireIds]);
  for(const [index,end,place]of moves){const w=project.wires[index];w[end]=place;delete w.points;}
  return moves.length;
}
