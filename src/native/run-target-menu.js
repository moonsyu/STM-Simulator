// The ▾ menu beside the run button. Puts on ide: renderRunTargets.
import {$} from '../common.js';

export function setupRunTargetMenu(ide){
 // The title bar's run button carries the run target too: ▾ next to it lists the same targets as the select.
 const runToggle=document.createElement('button');runToggle.type='button';runToggle.id='run-target-toggle';runToggle.className='run-target-toggle';runToggle.textContent='▾';runToggle.setAttribute('aria-haspopup','menu');runToggle.setAttribute('aria-controls','run-target-menu');runToggle.setAttribute('aria-expanded','false');
 const runMenu=document.createElement('div');runMenu.id='run-target-menu';runMenu.className='workbench-popover run-target-menu';runMenu.setAttribute('popover','manual');runMenu.setAttribute('role','menu');runMenu.setAttribute('aria-label','실행 대상');document.body.append(runMenu);
 $('run').after(runToggle);
 function renderRunTargets(){
  const select=$('native-target'),current=select.selectedOptions[0];
  runToggle.title=runToggle.ariaLabel=`실행 대상: ${current?.textContent??''} (바꾸기)`;runToggle.disabled=select.disabled;
  runMenu.replaceChildren(...[...select.options].map((option,i)=>{const b=document.createElement('button');b.type='button';b.setAttribute('role','menuitemradio');b.setAttribute('aria-checked',String(option===current));b.dataset.index=i;b.textContent=option.textContent;b.title=option.title||'';b.disabled=option.disabled;b.onclick=()=>{select.selectedIndex=i;ide.change();renderRunTargets();runMenu.hidePopover();};return b;}));
 }
 runMenu.addEventListener('toggle',e=>{if(e.newState!=='open')return;renderRunTargets();const a=runToggle.getBoundingClientRect(),r=runMenu.getBoundingClientRect();runMenu.style.left=Math.max(8,Math.min(a.right-r.width,innerWidth-r.width-8))+'px';runMenu.style.top=(a.bottom+4)+'px';void ide.refreshBoards().then(renderRunTargets);});
 // Opened and closed here rather than by the browser's light dismiss: a click outside the page (another window, the window
 // frame, the desktop) reaches no element, so the menu also closes when the window loses focus or changes size.
 const menuOpen=()=>runMenu.matches(':popover-open'),closeMenu=()=>{if(menuOpen())runMenu.hidePopover();};
 // The second click of a double click (a quick second press, or a mouse that chatters) would reopen the menu its first
 // click closed, so the menu looked as if ▾ could not close it: only the first click counts (keyboard clicks have detail 0).
 runToggle.onclick=e=>{if(e.detail>1)return;if(menuOpen())closeMenu();else runMenu.showPopover();};
 runMenu.addEventListener('toggle',e=>runToggle.setAttribute('aria-expanded',String(e.newState==='open')));
 document.addEventListener('pointerdown',e=>{if(menuOpen()&&!runMenu.contains(e.target)&&!runToggle.contains(e.target))closeMenu();},true);
 addEventListener('keydown',e=>{if(e.key==='Escape'&&menuOpen()){e.preventDefault();e.stopImmediatePropagation();closeMenu();runToggle.focus();}},true);
 addEventListener('blur',closeMenu);addEventListener('resize',closeMenu);
 $('native-target').addEventListener('change',renderRunTargets);
 Object.assign(ide,{renderRunTargets});
}
