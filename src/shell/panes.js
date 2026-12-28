// Pop-over panels and the sashes between the regions.
import {$,clamp} from '../common.js';

export function popover(id,label,nodes){
 const panel=document.createElement('div');panel.id=id;panel.className='workbench-popover';panel.setAttribute('popover','auto');panel.setAttribute('role','group');panel.setAttribute('aria-label',label);panel.append(...nodes.filter(Boolean));document.body.append(panel);return panel;
}
export function anchor(panel,buttonEl){
 const place=()=>{if(!panel.matches(':popover-open'))return;const a=buttonEl.getBoundingClientRect(),r=panel.getBoundingClientRect();panel.style.left=Math.max(8,Math.min(a.right-r.width,innerWidth-r.width-8,a.left))+'px';panel.style.top=Math.max(8,Math.min(a.bottom+4,innerHeight-r.height-8))+'px';};
 panel.addEventListener('toggle',e=>{buttonEl.setAttribute('aria-expanded',String(e.newState==='open'));if(e.newState==='open'){place();const first=panel.querySelector('button:not(:disabled),select:not(:disabled),input:not(:disabled)');if(buttonEl.matches(':focus-visible'))first?.focus();}else if(panel.contains(document.activeElement))buttonEl.focus();});
 window.addEventListener('resize',place);
}
export function sash(el,axis,get,set,dir,apply,save){
 if(!el)return;let active=null;
 el.addEventListener('pointerdown',e=>{if(e.button!==0)return;e.preventDefault();active={id:e.pointerId,start:axis==='x'?e.clientX:e.clientY,value:get()};el.setPointerCapture(e.pointerId);document.body.classList.add('resizing-workspace');el.classList.add('active');});
 el.addEventListener('pointermove',e=>{if(active?.id!==e.pointerId)return;const d=(axis==='x'?e.clientX:e.clientY)-active.start;set(active.value+d*dir);apply();});
 const end=()=>{if(!active)return;active=null;document.body.classList.remove('resizing-workspace');el.classList.remove('active');save();};
 for(const ev of ['pointerup','pointercancel','lostpointercapture'])el.addEventListener(ev,end);
 el.addEventListener('keydown',e=>{const keys=axis==='x'?['ArrowLeft','ArrowRight']:['ArrowUp','ArrowDown'];if(!keys.includes(e.key))return;e.preventDefault();set(get()+(e.key===keys[1]?1:-1)*dir*(e.shiftKey?40:10));apply();save();});
}
export function ratioSash(el,state,apply,save){
 let active=null;
 el.addEventListener('pointerdown',e=>{if(e.button!==0)return;e.preventDefault();const r=$('editor-area').getBoundingClientRect(),row=state.orientation==='row';active={id:e.pointerId,start:row?e.clientX:e.clientY,size:(row?r.width:r.height)-4,ratio:state.ratio,flip:state.swapped};el.setPointerCapture(e.pointerId);document.body.classList.add('resizing-workspace');el.classList.add('active');});
 el.addEventListener('pointermove',e=>{if(active?.id!==e.pointerId)return;const row=state.orientation==='row',d=((row?e.clientX:e.clientY)-active.start)/Math.max(1,active.size);state.ratio=clamp(active.ratio+d,.12,.88);apply();});
 const end=()=>{if(!active)return;active=null;document.body.classList.remove('resizing-workspace');el.classList.remove('active');save();};
 for(const ev of ['pointerup','pointercancel','lostpointercapture'])el.addEventListener(ev,end);
 el.addEventListener('dblclick',()=>{state.ratio=.5;apply();save();});
 el.addEventListener('keydown',e=>{if(!['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home','End'].includes(e.key))return;e.preventDefault();state.ratio=clamp(e.key==='Home'?.12:e.key==='End'?.88:state.ratio+(['ArrowRight','ArrowDown'].includes(e.key)?1:-1)*(e.shiftKey?.1:.02),.12,.88);apply();save();});
}
