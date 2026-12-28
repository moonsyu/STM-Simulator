// The layout of the shell: the open view, the shown regions and their sizes, which unit sits in which region, and the
// key bindings. Kept in localStorage; other modules call it before the shell is mounted.
import {loadKeybindings,saveKeybindings,DEFAULT_KEYBINDINGS,setCurrentKeybindings} from '../keybindings.js';
import {$,clamp} from '../common.js';
import {VIEWS,HIDDEN_VIEWS,DOCK_REGIONS,DOCK_HOME} from './views.js';
import {mountShell} from './mount.js';
const KEY='stm32lab.shellLayout.v1';
const DEFAULT={sidebar:272,aux:300,panel:240,ratio:.5,orientation:'row',swapped:false,show:{sidebar:true,aux:true,panel:true},view:'explorer',maximized:null,activityOrder:VIEWS.map(v=>v.id),dock:{...DOCK_HOME}};
const validDock=d=>d&&typeof d==='object'&&DOCK_REGIONS.every(r=>Object.values(DOCK_HOME).includes(d[r]))&&new Set(DOCK_REGIONS.map(r=>d[r])).size===DOCK_REGIONS.length?Object.fromEntries(DOCK_REGIONS.map(r=>[r,d[r]])):{...DOCK_HOME};
const validOrder=o=>Array.isArray(o)&&o.length===VIEWS.length&&VIEWS.every(v=>o.includes(v.id))?[...o]:VIEWS.map(v=>v.id);
function loadState(){
 try{const s=JSON.parse(localStorage.getItem(KEY));if(!s||typeof s!=='object')return structuredClone(DEFAULT);
  const n=(v,a,b,d)=>Number.isFinite(v)?clamp(v,a,b):d;
  return {sidebar:n(s.sidebar,170,640,DEFAULT.sidebar),aux:n(s.aux,200,640,DEFAULT.aux),panel:n(s.panel,90,900,DEFAULT.panel),ratio:n(s.ratio,.12,.88,DEFAULT.ratio),orientation:s.orientation==='column'?'column':'row',swapped:s.swapped===true,
   show:{sidebar:s.show?.sidebar!==false,aux:s.show?.aux!==false,panel:s.show?.panel!==false},view:VIEWS.some(v=>v.id===s.view)?s.view:'explorer',maximized:null,activityOrder:validOrder(s.activityOrder),dock:validDock(s.dock)};
 }catch{return structuredClone(DEFAULT);}
}

// Phase 1: a layout object that other modules can call before the shell is mounted.
export function createShell(){
 const state=loadState();let mounted=false,commands=[],palette=null,monitor=null,settingsDialog=null,dockApply=null,bindings=loadKeybindings();setCurrentKeybindings(bindings);const keyListeners=new Set();
 const save=()=>{try{localStorage.setItem(KEY,JSON.stringify({...state,maximized:null}));}catch{}};
 function apply(){
  if(!mounted)return;
  const shell=$('shell');
  shell.style.setProperty('--sidebar-width',state.sidebar+'px');shell.style.setProperty('--aux-width',state.aux+'px');shell.style.setProperty('--panel-height',state.panel+'px');
  shell.dataset.sidebar=String(state.show.sidebar);shell.dataset.aux=String(state.show.aux);shell.dataset.panel=String(state.show.panel);shell.dataset.maximized=state.maximized||'';
  const area=$('editor-area');area.dataset.orientation=state.orientation;area.dataset.swapped=String(state.swapped);
  const first=state.swapped?$('group-circuit'):$('group-code'),second=state.swapped?$('group-code'):$('group-circuit');
  if(area.firstElementChild!==first){area.prepend(first);first.after($('sash-editor'));$('sash-editor').after(second);}
  first.style.flex=`${state.ratio} 1 0px`;second.style.flex=`${1-state.ratio} 1 0px`;
  $('sash-editor').setAttribute('aria-orientation',state.orientation==='row'?'vertical':'horizontal');$('sash-editor').className='sash '+(state.orientation==='row'?'sash-v':'sash-h');
  for(const b of document.querySelectorAll('[data-activity]'))b.setAttribute('aria-pressed',String(state.show.sidebar&&b.dataset.activity===state.view));
  for(const v of document.querySelectorAll('.sidebar-view'))v.hidden=v.dataset.view!==state.view;
  $('sidebar-title').textContent=[...VIEWS,...HIDDEN_VIEWS].find(v=>v.id===state.view)?.label||'';
  for(const [id,key] of [['toggle-sidebar','sidebar'],['toggle-panel','panel'],['toggle-aux','aux']]){const b=$(id);if(b)b.setAttribute('aria-pressed',String(state.show[key]));}
  window.dispatchEvent(new Event('resize'));
 }
 const regionOf=unit=>DOCK_REGIONS.find(r=>state.dock[r]===unit);
 // Make the region holding `unit` visible (its show flag, and no other region maximized over it).
 // A unit that is out in its own window (⧉): asking for it from the main window brings that window to the front.
 // api.popout is set by setupDock.
 function showUnit(unit){
  if(api.popout?.has(unit))api.popout.focus(unit);
  const region=regionOf(unit),flag={sidebar:'sidebar','bottom-panel':'panel',auxbar:'aux'}[region];if(flag)state.show[flag]=true;
  const key={'group-code':'code','group-circuit':'circuit','bottom-panel':'panel'}[region];if(state.maximized&&state.maximized!==key)state.maximized=null;
 }
 function showView(view,{toggle=false}={}){
  // Settings and keybindings open in their own floating window.
  if(view==='settings'||view==='keybindings'){settingsDialog?.open(view==='keybindings'?'keys':'general');return;}
  // The activity bar (toggle): with the side bar out in its own window, the button brings it back into the main
  // window — before, the click only hid the empty place it left, and nothing came back. Pressing the button of the
  // view that is already open leaves it open: it used to fold the side bar away, which read as the view vanishing
  // (reported for 장치 Docs). The side bar is folded with Ctrl+B or the title bar button.
  if(toggle&&api.popout?.has('sidebar'))api.popout.close('sidebar');
  state.view=view;showUnit('sidebar');
  if(state.maximized&&state.maximized!=='panel')state.maximized=null;apply();save();
  if(state.show.sidebar&&!toggle){const view=document.querySelector(`.sidebar-view[data-view="${state.view}"]`);view?.querySelector('input,button,select,[tabindex="0"]')?.focus?.({preventScroll:true});}
 }
 function showPanel(tab){showUnit('panel');apply();save();if(tab&&monitor)monitor.select(tab);else if(tab)document.querySelector(`[data-monitor="${tab}"]`)?.click();}
 let auxClosedByUser=false;
 function toggle(key){state.show[key]=!state.show[key];if(key==='aux')auxClosedByUser=!state.show.aux;if(!state.show.panel&&state.maximized==='panel')state.maximized=null;apply();save();}
 function reveal(id,{force=false}={}){
  // Compatible with the previous dock API: project | code | simulator | terminal.
  if(id==='project'){showUnit('sidebar');if(!['explorer','parts','examples','board'].includes(state.view))state.view='explorer';}
  if(id==='terminal')showUnit('panel');
  // The properties panel stays closed once the user closed it — unless it is asked for on purpose (a double-click on a part).
  if(id==='inspect'){if(!force&&auxClosedByUser&&regionOf('aux')==='auxbar'&&!state.show.aux)return;if(force)auxClosedByUser=false;showUnit('aux');}
  if(id==='code')showUnit('code');
  if(id==='simulator')showUnit('circuit');
  apply();save();
 }
 // Maximize works on the center region that holds the unit (code, circuit or panel may have been moved).
 function maximize(id){const unit={code:'code',simulator:'circuit',circuit:'circuit',terminal:'panel',panel:'panel'}[id],target={'group-code':'code','group-circuit':'circuit','bottom-panel':'panel'}[regionOf(unit)]||null;if(!target)return;state.maximized=state.maximized===target?null:target;if(target==='panel')state.show.panel=true;apply();}
 const api={
  reveal,maximize,showView,showPanel,toggle,regionOf,
  snapshot:()=>structuredClone(state),
  state:()=>state,
  setMonitor(m){monitor=m;},
  commands:()=>commands,
  register(list){commands=commands.concat(list);},
  keyFor:id=>bindings[id]||'',
  bindings:()=>({...bindings}),
  setBinding(id,key){if(!(id in DEFAULT_KEYBINDINGS))return;bindings[id]=key;saveKeybindings(bindings);setCurrentKeybindings(bindings);for(const f of keyListeners)f();},
  resetBindings(){bindings={...DEFAULT_KEYBINDINGS};saveKeybindings(bindings);setCurrentKeybindings(bindings);for(const f of keyListeners)f();},
  onBindings(f){keyListeners.add(f);},
  openPalette(prefix=''){palette?.open(prefix);},
  openSettings(tab){settingsDialog?.open(tab);},
  reset(){Object.assign(state,structuredClone(DEFAULT));dockApply?.();apply();save();},
  setDock(dock){state.dock=validDock(dock);dockApply?.();apply();save();},
  onDock(f){dockApply=f;},
  setOrientation(o){state.orientation=o==='column'?'column':'row';apply();save();},
  swap(){state.swapped=!state.swapped;apply();save();},
  mount(options){if(mounted)return;mounted=true;mountShell(api,state,{...options,openSettings:tab=>settingsDialog?.open(tab)},{apply,save,setPalette:p=>palette=p,setSettings:d=>settingsDialog=d});apply();},
  get mounted(){return mounted;}
 };
 return api;
}
