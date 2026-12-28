// The tab row of the editor and the menus of a tab and of an edited file. Puts on ide: tabsView, closeAllTabs, treeMenu.
import {sourceFiles} from '../source-files.js';
import {esc} from '../render.js';
import {$} from '../common.js';

export function setupSourceTabs(ide){
  const {o,editor}=ide;
  // Feature 11's "프로젝트로 복사해 수정" became editing in place (feature 45, adoptExternal above).
  const tabIds=()=>[...$('source-tabs').querySelectorAll('[data-tab-id]')].map(el=>el.dataset.tabId);
  // Closes tabs by id (a project file or a board program by name, an SDK file as "sdk:<file>"). When the tab on screen
  // goes, the nearest tab left takes its place (the one to the right first); with none left the editor shows the note.
  function closeTabs(ids){
    const order=tabIds(),shownId=editor.externalFile()?'sdk:'+editor.externalFile().file:o.getSource(),at=order.indexOf(shownId);
    // The read-only tabs first: closing one redraws the row, and that redraw gives the file then on screen its tab back.
    for(const id of ids)if(id.startsWith('sdk:'))editor.closeExternal(id.slice(4));
    for(const id of ids)if(!id.startsWith('sdk:'))ide.closedTabs.add(id);
    if(ids.includes(shownId)){
      const left=order.filter(id=>!ids.includes(id)),next=left.find(id=>order.indexOf(id)>at)??left.at(-1);
      if(!next)ide.emptyTabs=true;else if(next.startsWith('sdk:'))editor.showExternal(next.slice(4));else{ide.select(next);return;}
    }
    tabsView();
  }
  const closeAllTabs=()=>closeTabs(tabIds());
  // The tab menu: on a tab (right click) or from the ⋯ button at the end of the row.
  const menu=document.createElement('div');menu.id='tab-menu';menu.className='tab-menu';menu.setAttribute('role','menu');menu.hidden=true;document.body.append(menu);
  const hideTabMenu=()=>{menu.hidden=true;};
  document.addEventListener('pointerdown',e=>{if(!menu.hidden&&!menu.contains(e.target))hideTabMenu();},true);
  document.addEventListener('keydown',e=>{if(e.key==='Escape'&&!menu.hidden)hideTabMenu();},true);
  function tabMenu(x,y,id){
    const order=tabIds(),at=order.indexOf(id),items=id?[['close','닫기',[id]],['others','다른 탭 닫기',order.filter(t=>t!==id)],['right','오른쪽 탭 닫기',order.slice(at+1)],['all','모두 닫기',order]]:[['all','모두 닫기',order]];
    menu.innerHTML=items.map(([key,label,list])=>`<button type="button" role="menuitem" data-tab-action="${key}" ${list.length?'':'disabled'}>${label}${key==='all'?'<small>Ctrl+K W</small>':''}</button>`).join('');
    for(const [key,,list]of items)menu.querySelector(`[data-tab-action="${key}"]`).onclick=()=>{hideTabMenu();
      // "다른 탭 닫기" leaves the tab that was right-clicked as the one on screen.
      if(key==='others'&&id){if(id.startsWith('sdk:'))editor.showExternal(id.slice(4));else if(editor.externalFile()||o.getSource()!==id)ide.select(id);}
      closeTabs(list);};
    menu.hidden=false;menu.style.left=Math.max(4,Math.min(x,innerWidth-menu.offsetWidth-4))+'px';menu.style.top=Math.max(4,Math.min(y,innerHeight-menu.offsetHeight-4))+'px';menu.querySelector('button:not([disabled])')?.focus();
  }
  // Open tabs: project files, then SDK files opened by go to definition (read only, ×).
  function tabsView(){
    const files=sourceFiles(o.getProject()),active=o.getSource(),ext=editor.externalFile(),base=f=>f.split('/').at(-1);
    const all=files.map(f=>({name:f.name,label:ide.shown(f.name)}));
    for(const name of [...ide.closedTabs])if(!all.some(f=>f.name===name))ide.closedTabs.delete(name);
    // The file on screen always has its tab (a jump from the debugger or the problems list opens it).
    if(!ide.emptyTabs)ide.closedTabs.delete(active);
    const on=name=>!ext&&!ide.emptyTabs&&name===active;
    $('source-tabs').innerHTML=all.filter(f=>!ide.closedTabs.has(f.name)).map(f=>`<span class="source-tab${on(f.name)?' active':''}" data-tab-id="${esc(f.name)}"><button data-source="${esc(f.name)}" class="${on(f.name)?'active':''}">${esc(f.label)}</button><button class="source-tab-close" data-tab-close="${esc(f.name)}" aria-label="${esc(f.label)} 닫기" title="닫기">×</button></span>`).join('')
      +editor.externalFiles().map(f=>`<span class="source-tab-sdk${ext?.file===f.file?' active':''}" data-tab-id="sdk:${esc(f.file)}"><button data-sdk-file="${esc(f.file)}" title="${esc(f.sdk+' › '+f.file)}${ide.canEditExternal(f.file)?' · 고치면 이 파일만 프로젝트에 저장':' · 읽기 전용'}">${esc(base(f.file))}</button><button class="source-tab-close" data-sdk-close="${esc(f.file)}" aria-label="${esc(base(f.file))} 닫기" title="닫기">×</button></span>`).join('');
    for(const el of $('source-tabs').querySelectorAll('[data-source]'))el.onclick=()=>ide.select(el.dataset.source);
    for(const el of $('source-tabs').querySelectorAll('[data-sdk-file]'))el.onclick=()=>editor.showExternal(el.dataset.sdkFile);
    for(const el of $('source-tabs').querySelectorAll('[data-sdk-close]'))el.onclick=e=>{e.stopPropagation();closeTabs(['sdk:'+el.dataset.sdkClose]);};
    for(const el of $('source-tabs').querySelectorAll('[data-tab-close]'))el.onclick=e=>{e.stopPropagation();closeTabs([el.dataset.tabClose]);};
    for(const el of $('source-tabs').querySelectorAll('[data-tab-id]'))el.oncontextmenu=e=>{e.preventDefault();tabMenu(e.clientX,e.clientY,el.dataset.tabId);};
    $('source-tabs').insertAdjacentHTML('beforeend','<button type="button" id="tabs-more" class="tabs-more" title="탭 메뉴 (모두 닫기 Ctrl+K W)" aria-label="탭 메뉴" aria-haspopup="menu">⋯</button>');
    $('tabs-more').onclick=e=>{const r=e.currentTarget.getBoundingClientRect();tabMenu(r.left,r.bottom,null);};
    $('code-panel').classList.toggle('no-tabs',ide.emptyTabs&&!ext);
    // Where the file lives in the SDK (CubeIDE shows it in the title bar), like the Drivers folder of a Cube project.
    $('source-path').hidden=!ext;$('code-panel').classList.toggle('sdk-open',!!ext);$('source-path').innerHTML=ext?`<span>${esc(ext.sdk)}</span>${ext.file.split('/').map(p=>`<span>${esc(p)}</span>`).join('')}<em>${[ide.externalNote(ext.file),'Alt+← 돌아가기'].filter(Boolean).join(' · ')}</em>`:'';
    ide.buildFilesView();ide.assistView();ide.outlineView();
  }
  // The project tree's menu on an edited file: "원본으로 되돌리기".
  function treeMenu(x,y,name){
    menu.innerHTML='<button type="button" role="menuitem" data-tree-action="revert">원본으로 되돌리기</button>';
    menu.querySelector('[data-tree-action="revert"]').onclick=()=>{hideTabMenu();ide.revertToOriginal(name);};
    menu.hidden=false;menu.style.left=Math.max(4,Math.min(x,innerWidth-menu.offsetWidth-4))+'px';menu.style.top=Math.max(4,Math.min(y,innerHeight-menu.offsetHeight-4))+'px';menu.querySelector('button')?.focus();
  }
  Object.assign(ide,{closeAllTabs,tabsView,treeMenu});
}
