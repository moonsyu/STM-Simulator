// The outline of the file on screen. Puts on ide: outlineView.
import {esc} from '../render.js';
import {$} from '../common.js';
import {outlineLabel} from '../c-symbols.js';

// Outline marks and names (CubeIDE Outline icons: include, macro, typedef, enum, variable, function, prototype).
const OUTLINE_KIND={include:['#','include'],macro:['M','매크로'],typedef:['T','typedef'],enum:['E','enum 상수'],variable:['V','전역 변수'],function:['F','함수'],declaration:['D','함수 선언']};

export function setupOutline(ide){
  const {o,editor}=ide;
  let outlineTimer;
  function outlineView(){
    const ext=editor.externalFile(),q=$('outline-filter').value.trim().toLowerCase(),items=editor.outline().filter(s=>!q||s.name.toLowerCase().includes(q)),shown=items.slice(0,600);
    $('outline-file').textContent=ext?ext.file.split('/').at(-1):o.getSource();
    $('outline-list').innerHTML=shown.map(s=>`<button data-outline-line="${s.line}" data-outline-column="${s.column}" class="outline-${s.kind}" title="${esc(OUTLINE_KIND[s.kind]?.[1]||s.kind)} · ${s.line}행"><span class="outline-kind">${OUTLINE_KIND[s.kind]?.[0]||'?'}</span><span class="outline-label">${esc(outlineLabel(s))}</span></button>`).join('')
      +(items.length>shown.length?`<p class="outline-more">외 ${items.length-shown.length}개 · 검색으로 좁히세요</p>`:items.length?'':'<p class="outline-more">항목 없음</p>');
    for(const el of $('outline-list').querySelectorAll('[data-outline-line]'))el.onclick=()=>{o.layout.reveal('code');editor.goto(Number(el.dataset.outlineLine),Number(el.dataset.outlineColumn));};
  }
  $('outline-filter').oninput=outlineView;
  editor.onContent(()=>{clearTimeout(outlineTimer);outlineTimer=setTimeout(outlineView,400);});
  Object.assign(ide,{outlineView});
}
