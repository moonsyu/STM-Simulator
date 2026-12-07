import {topology} from './engine.js';
import {PINS,circuitHoles,endpointInfo,breadboardPrefix,activeBoard} from './pins.js';
import {terminalKeys,attachments,assignAttachments} from './components.js';
import {moveBreadboard} from './breadboards.js';
import {devboardPrefix} from './devboards.js';
import {findMount,applyMount} from './placement.js';
import {circuitOf} from './wire-ends.js';
import {rustExact} from './rust-core.js';

export const selectedIds=(selection,type)=>selection?.type==='group'?selection[type==='part'?'parts':'wires']:selection?.type===type?[selection.id]:[];
export const isSelected=(selection,type,id)=>selectedIds(selection,type).includes(id);
export function toggleSelection(selection,type,id){
  const parts=selectedIds(selection,'part'),wires=selectedIds(selection,'wire'),ids=type==='part'?parts:wires;
  const next=ids.includes(id)?ids.filter(v=>v!==id):[...ids,id];
  return {type:'group',parts:type==='part'?next:parts,wires:type==='wire'?next:wires};
}
export function wirePoints(project,wire){const a=endpointInfo(wire.from,project.components,project.surfaces),b=endpointInfo(wire.to,project.components,project.surfaces);if(!a||!b)return [];return wire.points?[a,...wire.points,b]:[a,{x:a.x+(b.x-a.x)*.47,y:a.y},{x:a.x+(b.x-a.x)*.47,y:b.y},b];}
// The box selection, a new bend and pasting are worked out in Rust (rust/stm-core/src/cedit.rs, feature 62).
const wireOf=w=>w&&typeof w==='object'?{id:w.id,from:w.from,to:w.to,points:w.points}:w;
export function boxSelection(project,rect){
  const components=Array.isArray(project?.components)?project.components:[],wires=Array.isArray(project?.wires)?project.wires:[];
  const picked=rustExact('box_selection',...circuitOf({components,surfaces:project?.surfaces}),wires.map(wireOf),rect);
  return {type:'group',parts:picked.parts,wires:picked.wires};
}
export function insertWirePoint(project,wire,point){
  const place=rustExact('insert_wire_point',...circuitOf(project),wireOf(wire),point.x,point.y);
  if(place.missing){wire.points=[];return 0;}
  const points=place.bends?place.bends.map(([x,y])=>({x,y})):[...wire.points];
  points.splice(place.index-1,0,{x:point.x,y:point.y});wire.points=points;return place.index-1;
}
export function connectedNet(project,endpoint,pressed={}){
  const uf=topology(project,pressed),root=uf.find(endpoint),all=[...PINS.map(p=>endpointInfo(p.id,project.components,project.surfaces)),...circuitHoles(project.components,project.surfaces),...project.components.flatMap(p=>terminalKeys(p).map(k=>endpointInfo(`part:${p.id}:${k}`,project.components,project.surfaces)))];
  return {endpoints:all.filter(p=>p&&uf.find(p.id)===root),wires:project.wires.filter(w=>uf.find(w.from)===root)};
}
export function copySelection(project,selection){
  const wanted=new Set(selectedIds(selection,'part'));
  // A selected breadboard brings its mounted parts along, just as moving it does.
  for(const p of project.components)if(p.type==='breadboard'&&wanted.has(p.id))for(const part of project.components)if(Object.values(attachments(part)).some(id=>id.startsWith(breadboardPrefix(p.id))))wanted.add(part.id);
  const components=structuredClone(project.components.filter(p=>wanted.has(p.id)));
  const owned=id=>id.startsWith('part:')?wanted.has(id.split(':')[1]):components.some(p=>p.type==='breadboard'&&id.startsWith(breadboardPrefix(p.id))||p.type==='devboard'&&id.startsWith(devboardPrefix(p.id)));
  const wires=structuredClone(project.wires.filter(w=>owned(w.from)&&owned(w.to)||isSelected(selection,'wire',w.id)));
  // Preserve connections made through the original breadboard when detached parts are copied.
  const detached=structuredClone(components);for(const p of detached)assignAttachments(p,Object.fromEntries(Object.entries(attachments(p)).filter(([,id])=>owned(id))));
  const original=topology(project),internal=topology({components:detached,wires}),groups=new Map();
  for(const p of components)for(const key of terminalKeys(p)){const id=`part:${p.id}:${key}`,root=original.find(id);if(!groups.has(root))groups.set(root,[]);groups.get(root).push(id);}
  for(const terminals of groups.values()){const from=terminals[0];for(const to of terminals.slice(1))if(internal.find(from)!==internal.find(to)){wires.push({id:'copy-net-'+wires.length,from,to,color:'#23a68a'});internal.join(from,to);}}
  return {components,wires};
}
export function pasteSelection(project,clip,uid,offset=28){
  const pasted=rustExact('paste_selection',{components:project.components,wires:project.wires,surfaces:project.surfaces},clip,clip.components.map(()=>uid('p')),clip.wires.map(()=>uid('w')),offset,activeBoard());
  project.components.push(...pasted.components);project.wires.push(...pasted.wires);
  return {type:'group',parts:pasted.components.map(p=>p.id),wires:pasted.wires.map(w=>w.id),skipped:pasted.skipped};
}
/** Re-seat parts that now sit over free breadboard holes (as dropping a single dragged part does). */
export function mountSelection(project,selection){
  for(const id of selectedIds(selection,'part')){const p=project.components.find(c=>c.id===id);if(p&&!['breadboard','devboard'].includes(p.type)&&!Object.keys(attachments(p)).length)applyMount(p,findMount(p,project.components,15,project.surfaces,project.wires));}
}
export function moveSelection(project,selection,dx,dy){
  const wanted=new Set(selectedIds(selection,'part')),moved=new Set();
  for(const p of project.components)if(p.type==='breadboard'&&wanted.has(p.id)){
    for(const part of project.components){const ends=Object.values(attachments(part));if(ends.length&&ends.every(id=>id.startsWith(breadboardPrefix(p.id))))moved.add(part.id);}
    moveBreadboard(project,p.id,{x:p.x+dx,y:p.y+dy});moved.add(p.id);
  }
  for(const p of project.components)if(wanted.has(p.id)&&!moved.has(p.id)){assignAttachments(p,{});p.x+=dx;p.y+=dy;}
  for(const w of project.wires)if(isSelected(selection,'wire',w.id)&&w.points)w.points=w.points.map(p=>({x:p.x+dx,y:p.y+dy}));
}
