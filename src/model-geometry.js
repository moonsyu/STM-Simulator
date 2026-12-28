// The drawn package of a part: its bounds, its datasheet size and how it stands over its pins. What is computed is on the
// Rust side (rust/stm-core/src/model.rs, feature 62); asked for every part each time a circuit is drawn, so each answer
// is kept. The helpers that only place lines and pads of a drawing are here.
import {CATALOG_DEFS} from './catalog-defs.js';
import {rustPure,rustFn,deepFreeze} from './rust-core.js';

/** Whether a catalog type is drawn as a module on its own circuit board. */
export const catalogHasBoard=rustPure('model_has_board');
/** Painted package bounds, excluding glow, invisible hit areas and terminal labels. Electrical geometry remains
 *  exclusively in components/catalog-defs. */
export const catalogBodyBounds=rustPure('model_body_bounds');
export function catalogPadPosition(type,index){
 const {width:w,height:h}=CATALOG_DEFS[type].body,terminals=CATALOG_DEFS[type].terminals,[x,y]=terminals[index],side=Math.abs(x)>w/2,inside=Math.abs(y)<=h/2&&!side;
 const rows=terminals.filter(([xx,yy])=>xx===x&&Math.sign(yy)===Math.sign(y)).map(([,yy])=>Math.abs(yy));
 return {x:side?Math.sign(x)*(w/2-5):x,y:side?y:inside?y:Math.sign(y)*(h/2-5+Math.abs(y)-Math.min(...rows))};
}
export function packageLeadRoot(bounds,point){
 const x=(bounds.left+bounds.right)/2,y=(bounds.top+bounds.bottom)/2,rx=Math.max(.001,(bounds.right-bounds.left)/2-1),ry=Math.max(.001,(bounds.bottom-bounds.top)/2-1),dx=point.x-x,dy=point.y-y;
 // An inscribed ellipse stays inside both rectangular packages and round lenses.
 const distance=Math.hypot(dx/rx,dy/ry),ratio=distance>1?1/distance:1;
 return {x:x+dx*ratio,y:y+dy*ratio};
}
/** Catalog id whose datasheet describes a part type (a basic part uses the package it is drawn as). */
export const datasheetIdOf=rustPure('model_datasheet_id');
/** Catalog (physical) part type a basic part is drawn as, or null. */
export const physicalTypeOf=rustPure('model_physical_type');
/** Body scale that makes the drawn package exactly the size its datasheet gives (1 mm = 14/2.54 units, the breadboard
 *  pitch), so every part has its real size next to the breadboard; null without a datasheet size. */
export const datasheetScale=rustPure('model_datasheet_scale');
const models=new Map();
/** The package of a part as it is shown: its scale, shift and bounds. datasheet:false gives it at its drawing size: the
 *  footprint on the breadboard of a module raised on its header. */
export function displayModel(p,{datasheet=true}={}){
 const {type,span,variant,electricalPins}=p,key=type+'|'+datasheet+'|'+span+'|'+variant+'|'+(electricalPins===undefined?'':JSON.stringify(electricalPins));
 let model=models.get(key);
 if(model===undefined){model=deepFreeze(rustFn('model_display',{type,span,variant,electricalPins},datasheet));if(models.size>4000)models.clear();models.set(key,model);}
 return model;
}
/** Longest visible lead between a package edge and its pin: two thirds of an OLED module's header lead (14). */
export const LEAD_GAP=14*2/3;
/** SVG transform of a model's body: its datasheet scale and the shift that keeps the pin edge in place. */
export const modelTransform=m=>`translate(${m.dx} ${m.dy}) scale(${m.scaleX} ${m.scaleY})`;
/** A point of the unscaled package drawing in the displayed (datasheet-sized) body. */
export const modelPoint=(m,q)=>({x:q.x*m.scaleX+m.dx,y:q.y*m.scaleY+m.dy});
