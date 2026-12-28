// The keyboard shortcuts and their editor.
import {createMatcher,eventKey,conflicts,bindingProblem,DEFAULT_KEYBINDINGS} from '../keybindings.js';
import {$,esc} from '../common.js';

export function keyboard(layout,options){
 const match=createMatcher(()=>layout.bindings());
 const byId=id=>layout.commands().find(c=>c.id===id);
 // Holding a step key (F11 …) keeps stepping; a step is ignored until the previous one pauses again.
 const REPEATABLE=['run.over','run.into','run.out','run.step'];
 window.addEventListener('keydown',e=>{
  if(e.defaultPrevented||e.isComposing)return;
  if(e.repeat){
   const key=eventKey(e),id=key&&REPEATABLE.find(id=>layout.keyFor(id)===key);
   if(id&&!document.querySelector('dialog[open]')){e.preventDefault();e.stopImmediatePropagation();byId(id)?.run();}
   return;
  }
  if(document.querySelector('dialog[open]:not(#command-palette)')||document.activeElement?.closest('.keybinding-capture'))return;
  const key=eventKey(e);if(!key)return;
  // Inside Monaco, the default Ctrl+Shift+letter view shortcuts give way to the editor's own commands;
  // a key the user bound on purpose still runs its command.
  const bound=Object.entries(layout.bindings()).find(([,k])=>k===key)?.[0];
  if(document.activeElement?.closest('.monaco-editor')&&/^Ctrl\+Shift\+[A-Z]$/.test(key)&&!['Ctrl+Shift+P','Ctrl+Shift+B'].includes(key)&&(!bound||DEFAULT_KEYBINDINGS[bound]===key))return;
  if(key==='F1'){e.preventDefault();e.stopImmediatePropagation();layout.openPalette('>');return;}
  const hit=match(e);if(!hit)return;
  e.preventDefault();e.stopImmediatePropagation();
  if(hit.id)byId(hit.id)?.run();
 },true);
}

export const keyOf=(layout,c)=>c?(layout.keyFor(c.id)||c.keys||''):'';

// Keyboard shortcut editor (편집 → 단축키 설정).
export function setupKeybindingsView(layout){
 const view=$('view-keybindings');if(!view)return;
 view.innerHTML='<div class="keybinding-head"><input id="keybinding-search" type="search" placeholder="명령 또는 키 검색" aria-label="단축키 검색" autocomplete="off"><button type="button" id="keybinding-reset-all" class="secondary" title="모든 단축키를 기본값으로">초기화</button></div><p class="form-hint">항목을 누른 뒤 원하는 키 조합을 입력하세요. Enter 저장 · Esc 취소 · Backspace 지우기. 두 단계 키(예: Ctrl+K Ctrl+S)도 연속으로 누르면 됩니다.</p><div id="keybinding-list" class="keybinding-list" role="list"></div>';
 const list=view.querySelector('#keybinding-list'),search=view.querySelector('#keybinding-search');
 const label=id=>layout.commands().find(c=>c.id===id)?.label?.replace(/^보기: /,'')||id;
 let editing=null,captured='',chordTimer=null;
 function render(){
  const q=search.value.trim().toLowerCase(),b=layout.bindings();
  const rows=Object.keys(DEFAULT_KEYBINDINGS).filter(id=>!q||label(id).toLowerCase().includes(q)||(b[id]||'').toLowerCase().includes(q)||id.includes(q));
  list.innerHTML=rows.map(id=>{const k=b[id],changed=k!==DEFAULT_KEYBINDINGS[id],clash=conflicts(b,id,k);
   return `<div class="keybinding-row" role="listitem" data-binding="${id}"><span class="keybinding-label" title="${esc(id)}">${esc(label(id))}${clash.length?`<small class="keybinding-conflict">충돌: ${esc(clash.map(label).join(', '))}</small>`:''}</span><button type="button" class="keybinding-key${editing===id?' keybinding-capture':''}" data-edit="${id}" aria-label="${esc(label(id))} 단축키 변경">${editing===id?esc(captured||'키 입력…'):(k?`<kbd>${esc(k)}</kbd>`:'<span class="form-hint">없음</span>')}</button>${changed?`<button type="button" class="keybinding-reset" data-reset="${id}" title="기본값 (${esc(DEFAULT_KEYBINDINGS[id])})" aria-label="${esc(label(id))} 기본값으로">↺</button>`:'<span class="keybinding-reset-spacer"></span>'}</div>`;}).join('')||'<p class="form-hint">일치하는 명령이 없습니다.</p>';
  if(editing)list.querySelector('.keybinding-capture')?.focus();
 }
 const stop=()=>{editing=null;captured='';clearTimeout(chordTimer);render();};
 list.addEventListener('click',e=>{const edit=e.target.closest('[data-edit]'),reset=e.target.closest('[data-reset]');
  if(edit){editing=edit.dataset.edit;captured='';render();}
  if(reset){layout.setBinding(reset.dataset.reset,DEFAULT_KEYBINDINGS[reset.dataset.reset]);render();}});
 list.addEventListener('keydown',e=>{
  if(!editing||!e.target.closest('.keybinding-capture'))return;
  e.preventDefault();e.stopPropagation();
  if(!e.ctrlKey&&!e.altKey&&!e.shiftKey){
   if(e.key==='Escape')return stop();
   if(e.key==='Enter'){const problem=bindingProblem(captured);if(problem){captured='';const btn=list.querySelector('.keybinding-capture');if(btn)btn.textContent=problem;return;}if(captured)layout.setBinding(editing,captured);return stop();}
   if(e.key==='Backspace'||e.key==='Delete'){layout.setBinding(editing,'');return stop();}
  }
  const key=eventKey(e);if(!key)return;
  captured=captured&&!captured.includes(' ')&&chordTimer?captured+' '+key:key;
  clearTimeout(chordTimer);chordTimer=setTimeout(()=>{chordTimer=null;},1200);
  const btn=list.querySelector('.keybinding-capture');if(btn)btn.textContent=captured;
 });
 list.addEventListener('focusout',e=>{if(editing&&e.target.closest('.keybinding-capture')&&!list.contains(e.relatedTarget))setTimeout(()=>{if(editing&&!list.querySelector('.keybinding-capture:focus'))stop();},0);});
 search.addEventListener('input',render);
 view.querySelector('#keybinding-reset-all').onclick=()=>{layout.resetBindings();render();};
 layout.onBindings(render);render();
}
