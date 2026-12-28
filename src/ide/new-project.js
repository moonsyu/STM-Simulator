// The "new project" window: board and template cards, the folder, and making the project. Puts on ide: openProjectDialog.
import {blankProject,validateProject} from '../project.js';
import {applyHalExample} from '../hal-examples.js';
import {searchHalExamples} from '../hal-example-search.js';
import {DEFAULT_BOARD_ID,getBoard} from '../boards.js';
import {familyProfile} from '../mcu-family.js';
import {esc} from '../render.js';
import {$} from '../common.js';
import {iocName} from '../ioc-export.js';
import {isRaFamily} from '../ra-config.js';
import {raExample} from '../ra-examples.js';
import {raHalEntry} from '../ra-generator.js';

export function setupNewProject(ide){
  const {o}=ide;
  // Templates follow the chosen board: examples that need F4-only peripherals are hidden for the F103RB.
  // A Renesas RA board has e² studio's templates (Bare Metal - Minimal / Blinky) and the FSP examples; an STM32 board the
  // HAL ones.
  const filterTemplates=()=>{const board=getBoard($('new-project-board').value)??getBoard(DEFAULT_BOARD_ID),ra=isRaFamily(board.mcuFamily),rows=new Map(ra?[]:searchHalExamples('',board.mcuFamily).map(r=>[r.id,r])),select=$('new-project-template');
    for(const option of select.options)if(option.dataset.ra!==undefined||option.value==='blank'){const show=(option.dataset.ra!==undefined)===ra;option.hidden=option.disabled=!show;}
    if(ra){for(const option of select.options)if(option.dataset.ra===undefined&&option.value!=='blank')option.hidden=option.disabled=true;if(select.selectedOptions[0]?.hidden)select.value='ra-minimal';return;}
    for(const option of select.options)if(!['blank','native-host'].includes(option.value)&&option.dataset.ra===undefined){option.hidden=option.disabled=!rows.has(option.value);if(rows.has(option.value))option.textContent=rows.get(option.value).name;}if(select.selectedOptions[0]?.hidden)select.value='blank';};
  // The page shows the two selects as cards (the boards on the left, the templates as a grid). The selects stay in the
  // page as the values themselves — out of sight and out of the tab order — and the cards are drawn from their options.
  const card=(kind,value,on,body)=>`<button type="button" role="radio" aria-checked="${on}" tabindex="${on?0:-1}" class="pick-card${on?' on':''}" data-pick="${kind}" data-value="${esc(value)}">${body}</button>`;
  const drawCards=()=>{const bs=$('new-project-board'),ts=$('new-project-template'),name=$('new-project-name').value.trim();
    $('new-project-boards').innerHTML=[...bs.options].map(op=>{const b=getBoard(op.value);return card('board',op.value,op.value===bs.value,`<strong>${esc(b?.name??op.value)}</strong><small>${esc(b?.mcu??'')}</small><small>${esc(b?.description??'')}</small>`);}).join('');
    $('new-project-templates').innerHTML=[...ts.options].filter(op=>!op.hidden).map(op=>card('template',op.value,op.value===ts.value,`<strong>${esc(op.textContent)}</strong>`)).join('');
    $('new-project-summary').textContent=[getBoard(bs.value)?.name,ts.selectedOptions[0]?.textContent].filter(Boolean).join(' · ');
    $('new-project-tree').innerHTML=`<li class="project-tree-root">${esc(name||'프로젝트 이름')}</li>`+[['project.stm32lab','회로와 핀 설정'],['stm-project.json','프로젝트 정보'],...(getBoard(bs.value)?.vendor==='renesas'?[]:[[iocName(name||'project')+'.ioc','CubeMX 설정'],['CMakeLists.txt','CLion(CMake) 프로젝트']]),['main.c','펌웨어 소스'],['*.c, *.h','템플릿의 보조 소스']].map(([file,what])=>`<li><code>${file}</code><span>${what}</span></li>`).join('');};
  const pick=(el,focus)=>{const select=$(el.dataset.pick==='board'?'new-project-board':'new-project-template');if(select.value!==el.dataset.value){select.value=el.dataset.value;if(el.dataset.pick==='board')filterTemplates();}drawCards();if(focus)$('project-dialog').querySelector(`[data-pick="${el.dataset.pick}"].on`)?.focus();};
  for(const id of ['new-project-boards','new-project-templates']){
    $(id).addEventListener('click',e=>{const el=e.target.closest('[data-pick]');if(el)pick(el,true);});
    // Arrow keys move the choice inside a group, as in a group of radio buttons.
    $(id).addEventListener('keydown',e=>{const step={ArrowRight:1,ArrowDown:1,ArrowLeft:-1,ArrowUp:-1}[e.key];if(!step)return;const all=[...$(id).querySelectorAll('[data-pick]')],at=all.findIndex(el=>el.classList.contains('on')),next=all[(at+step+all.length)%all.length];if(next){e.preventDefault();pick(next,true);}});
  }
  $('new-project-board').onchange=()=>{filterTemplates();drawCards();};$('new-project-template').onchange=drawCards;$('new-project-name').addEventListener('input',drawCards);
  // Feature 68 (the desktop app with its start screen): a project is always made in a folder — the default one
  // (<home>/STMSimulatorProjects) or the one picked last — and the window shows the path it will have.
  const foldered=()=>!!window.desktop?.startScreen;let separator='/';
  const showPath=()=>{const parent=$('new-project-folder').value,name=$('new-project-name').value.trim(),el=$('new-project-path');el.hidden=!foldered()||!parent;el.textContent=parent?`만들어질 위치: ${parent}${parent.endsWith(separator)?'':separator}${name}`:'';};
  const openProjectDialog=async()=>{$('project-form-error').textContent='';filterTemplates();
    if(foldered()){$('new-project-folder').placeholder='폴더를 선택하세요';try{const d=await window.desktop.projectDefaults();separator=d.separator;$('new-project-name').value=d.name;$('new-project-folder').value=d.parent;}catch(e){$('project-form-error').textContent=e.message;}}
    $('new-project-note').hidden=!foldered();showPath();drawCards();$('project-dialog').showModal();$('new-project-name').select();};
  $('new-project-name').addEventListener('input',showPath);
  const makeFolder=async(name,text)=>{const parent=$('new-project-folder').value;if(foldered()){if(!parent)throw new Error('프로젝트를 만들 폴더를 선택하세요.');return window.desktop.createWorkspace({name,text,parent});}return parent?window.desktop.createWorkspace({name,text}):'';};
  $('new').onclick=()=>o.requestReplace(openProjectDialog);$('project-cancel').onclick=()=>$('project-dialog').close();
  $('project-folder-choose').disabled=!window.desktop?.chooseProjectParent;
  $('project-folder-choose').onclick=async()=>{try{const path=await window.desktop.chooseProjectParent();if(path)$('new-project-folder').value=path;showPath();}catch(e){$('project-form-error').textContent=e.message;}};
  $('project-form').onsubmit=async e=>{e.preventDefault();$('project-create').disabled=true;try{const name=$('new-project-name').value.trim();if(!name)throw new Error('프로젝트 이름을 입력하세요.');const board=getBoard($('new-project-board').value)??getBoard(DEFAULT_BOARD_ID),template=$('new-project-template').value;
    // An RA project: the board's pins (LED1, LED2, S1) as Board Select gives them, with the template's hal_entry.c.
    if(isRaFamily(board.mcuFamily)){let q={...blankProject(board.mcuFamily),boardId:board.id,name};const ex=raExample(template);if(template==='ra-blinky')q.code=raHalEntry({blink:true});else if(ex){q.mcu=ex.mcu();q.code=ex.code;if(ex.files)q.firmware={...q.firmware,files:ex.files()};if(ex.circuit){const c=ex.circuit();q.components=c.components;q.wires=c.wires;delete q.surfaces;}}q=validateProject(q);const directory=await makeFolder(name,JSON.stringify(q));o.replaceProject(q,{preserveWorkspace:!!directory});ide.folder=directory;ide.sync();o.saveLocal();$('project-dialog').close();ide.select('main.c');o.onProjectOpened?.();return;}
    let p=['blank','native-host'].includes(template)?{...blankProject(board.mcuFamily),boardId:board.id}:applyHalExample({...blankProject(board.mcuFamily),boardId:board.id},template);p.name=name;p.firmware.files.push({name:'main.h',text:`#pragma once\n#include "${familyProfile(board.mcuFamily).hal.prefix}_hal.h"\nvoid Error_Handler(void);\n`});if($('new-project-template').value==='native-host'){p.code='#include <stdio.h>\nint main(void) {\n  int value=21;\n  printf("Hello from STM Simulator: %d\\n",value*2);\n  return 0;\n}\n';p.firmware.files=[{name:'main.h',text:'#pragma once\n'}];p.ide={breakpoints:[],watches:[],native:{target:'host',configuration:'Debug'}};}p=validateProject(p);const directory=await makeFolder(name,JSON.stringify(p));o.replaceProject(p,{preserveWorkspace:!!directory});ide.folder=directory;ide.sync();o.saveLocal();$('project-dialog').close();ide.select('main.c');o.onProjectOpened?.();}catch(e){$('project-form-error').textContent=e.message;}finally{$('project-create').disabled=false;}};
  Object.assign(ide,{openProjectDialog});
}
