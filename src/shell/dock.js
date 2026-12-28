import {openUnitWindow} from '../popout.js';
import {$} from '../common.js';
import {DOCK_REGIONS,DOCK_HOME} from './views.js';
import {button} from './icons.js';

const DOCK_UNITS={
 sidebar:{label:'탐색기',header:'#sidebar > .sidebar-header',classes:['library']},
 code:{label:'코드',header:'#group-code > .group-tabs',classes:['editor-panel']},
 circuit:{label:'회로',header:'#group-circuit > .group-tabs',classes:['workbench']},
 panel:{label:'출력 · 터미널',header:'#bottom-panel > .console-header',classes:['console']},
 aux:{label:'속성',header:'#auxbar > .sidebar-header',classes:[]}
};
// Each region's content becomes a movable unit (wrapper with the content's classes); the grip in its header drags it
// onto another region, where the two units swap. ⧉ opens the unit in its own window (popout.js).
export function setupDock(layout,state,save){
 const units={},home=Object.fromEntries(Object.entries(DOCK_HOME).map(([r,u])=>[u,r]));
 for(const [id,u] of Object.entries(DOCK_UNITS)){
  const region=$(home[id]),header=document.querySelector(u.header),wrap=document.createElement('div');
  wrap.className='dock-unit';wrap.dataset.unit=id;wrap.append(...region.childNodes);for(const c of u.classes){region.classList.remove(c);wrap.classList.add(c);}region.append(wrap);units[id]=wrap;
  const grip=document.createElement('span');grip.className='dock-grip';grip.draggable=true;grip.title=`${u.label}: 끌어서 다른 영역으로 옮기기`;grip.setAttribute('aria-label',grip.title);grip.innerHTML='<svg viewBox="0 0 10 16" width="8" height="14" aria-hidden="true"><g fill="currentColor"><circle cx="2.5" cy="3" r="1.3"/><circle cx="7.5" cy="3" r="1.3"/><circle cx="2.5" cy="8" r="1.3"/><circle cx="7.5" cy="8" r="1.3"/><circle cx="2.5" cy="13" r="1.3"/><circle cx="7.5" cy="13" r="1.3"/></g></svg>';
  header?.prepend(grip);
  const out=button('',`${u.label} 새 창으로 분리`,'popout',`${u.label}: 새 창으로 분리`);out.classList.add('dock-popout');out.onclick=()=>popoutUnit(id);
  (header?.querySelector('.sidebar-actions,.group-actions,.panel-actions')||header)?.append(out);
  grip.addEventListener('dragstart',e=>{e.dataTransfer.setData('text/x-stm-unit',id);e.dataTransfer.effectAllowed='move';document.body.classList.add('dock-dragging');});
  grip.addEventListener('dragend',()=>{document.body.classList.remove('dock-dragging');for(const r of DOCK_REGIONS)$(r).classList.remove('dock-target');});
 }
 for(const r of DOCK_REGIONS){
  const region=$(r);
  region.addEventListener('dragover',e=>{if(!e.dataTransfer.types.includes('text/x-stm-unit'))return;e.preventDefault();e.dataTransfer.dropEffect='move';region.classList.add('dock-target');});
  region.addEventListener('dragleave',e=>{if(!region.contains(e.relatedTarget))region.classList.remove('dock-target');});
  region.addEventListener('drop',e=>{const unit=e.dataTransfer.getData('text/x-stm-unit');region.classList.remove('dock-target');document.body.classList.remove('dock-dragging');if(!units[unit])return;e.preventDefault();
   const from=layout.regionOf(unit);if(from===r)return;const dock={...state.dock,[r]:unit,[from]:state.dock[r]};layout.setDock(dock);});
 }
 const popped=new Map();
 function place(){for(const r of DOCK_REGIONS){const unit=state.dock[r],region=$(r);region.querySelector(':scope > .dock-placeholder')?.remove();if(popped.has(unit)){const ph=document.createElement('div');ph.className='dock-placeholder';ph.innerHTML=`<p>${DOCK_UNITS[unit].label}은(는) 새 창에서 표시 중입니다.</p><button type="button">여기로 되돌리기</button>`;ph.querySelector('button').onclick=()=>popped.get(unit)?.close();region.append(ph);}else if(units[unit].parentElement!==region)region.append(units[unit]);}window.dispatchEvent(new Event('resize'));}
 function popoutUnit(id){
  if(popped.has(id)){popped.get(id).focus();return;}
  const win=openUnitWindow(id,DOCK_UNITS[id].label,units[id],()=>{popped.delete(id);place();});
  if(!win)return;popped.set(id,win);place();
 }
 layout.popout={has:id=>popped.has(id),focus:id=>popped.get(id)?.focus(),close:id=>popped.get(id)?.close()};
 layout.onDock(place);place();
 window.addEventListener('beforeunload',()=>{for(const w of popped.values())w.close();});
}
