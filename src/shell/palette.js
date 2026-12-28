// The command palette (Ctrl+Shift+P, Ctrl+P).
import {esc} from '../common.js';
import {keyOf} from './keys.js';

export function setupPalette(layout,options){
 const dialog=document.createElement('dialog');dialog.id='command-palette';dialog.className='command-palette';dialog.setAttribute('aria-label','명령 팔레트');
 dialog.innerHTML='<input id="command-palette-input" role="combobox" aria-expanded="true" aria-controls="command-palette-list" aria-autocomplete="list" autocomplete="off" spellcheck="false" placeholder="명령을 입력하세요 (> 명령, 파일 이름으로 이동)"><div id="command-palette-list" role="listbox"></div>';
 document.body.append(dialog);
 const input=dialog.querySelector('input'),list=dialog.querySelector('[role=listbox]');let items=[],index=0;
 const score=(text,query)=>{if(!query)return 1;text=text.toLowerCase();query=query.toLowerCase();if(text.includes(query))return 100-text.indexOf(query);let t=0,s=0;for(const ch of query){const i=text.indexOf(ch,t);if(i<0)return 0;s+=i===t?3:1;t=i+1;}return s;};
 function compute(){
  const value=input.value;
  if(value.startsWith('>')){const q=value.slice(1).trim();items=layout.commands().map(c=>({...c,score:score(c.group+' '+c.label+' '+(c.keywords||''),q)})).filter(c=>c.score>0).sort((a,b)=>b.score-a.score);}
  else{const q=value.trim();const files=options.files?.()||[];items=files.map(name=>({id:'file:'+name,label:name,group:'파일로 이동',score:score(name,q),run:()=>options.openFile?.(name)})).filter(c=>c.score>0).sort((a,b)=>b.score-a.score);
   if(q.startsWith(':')){const line=Number(q.slice(1));items=Number.isInteger(line)&&line>0?[{id:'line',label:`${line}행으로 이동`,group:'현재 파일',run:()=>options.gotoLine?.(line)}]:[{id:'hint',label:q.length>1?'줄 번호는 1 이상의 정수로 입력하세요 (예: :25)':'이동할 줄 번호를 입력하세요 (예: :25)',group:'현재 파일',run:()=>{input.value=':';compute();}}];}
   if(!items.length&&q)items=[{id:'hint',label:'> 를 입력하면 명령을 검색합니다',group:'',run:()=>{input.value='>'+q;compute();}}];}
  index=0;paint();
 }
 function paint(){list.innerHTML=items.map((c,i)=>`<div role="option" id="palette-item-${i}" class="palette-item ${i===index?'active':''}" aria-selected="${i===index}" data-index="${i}"><span class="palette-label">${esc(c.label)}</span><span class="palette-group">${esc(c.group||'')}</span>${keyOf(layout,c)?`<kbd>${esc(keyOf(layout,c))}</kbd>`:''}</div>`).join('')||'<div class="palette-empty">일치하는 명령이 없습니다.</div>';input.setAttribute('aria-activedescendant',items.length?'palette-item-'+index:'');list.querySelector('.active')?.scrollIntoView({block:'nearest'});}
 function run(i){const c=items[i];if(!c)return;dialog.close();setTimeout(()=>c.run(),0);}
 input.addEventListener('input',compute);
 input.addEventListener('keydown',e=>{if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();index=(index+(e.key==='ArrowDown'?1:items.length-1))%Math.max(1,items.length);paint();}if(e.key==='Enter'){e.preventDefault();run(index);}});
 list.addEventListener('click',e=>{const el=e.target.closest('[data-index]');if(el)run(Number(el.dataset.index));});
 dialog.addEventListener('click',e=>{if(e.target===dialog)dialog.close();});
 return {open(prefix=''){if(document.querySelector('dialog[open]'))return;input.value=prefix;dialog.showModal();compute();input.focus();input.setSelectionRange(input.value.length,input.value.length);}};
}
