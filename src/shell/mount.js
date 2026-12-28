// Builds the shell around the page's controls: side bar views, editor groups, panels, title bar and status bar.
import {$,clamp,esc} from '../common.js';
import {icon,button} from './icons.js';
import {VIEWS} from './views.js';
import {setupDock} from './dock.js';
import {setupSettingsDialog} from './settings-dialog.js';
import {popover,anchor,sash,ratioSash} from './panes.js';
import {registerCommands,buildMenus} from './commands.js';
import {setupPalette} from './palette.js';
import {keyboard,setupKeybindingsView} from './keys.js';
import {setupActivityTips,setupActivityDrag} from './activity-bar.js';

export function mountShell(layout,state,options,{apply,save,setPalette,setSettings}){
 const shell=$('shell');
 document.documentElement.setAttribute('data-shell','vscode');
 // ---- Relocate controls mounted by the IDE, Docs and settings modules ----
 const explorer=$('view-explorer');
 // The project name is edited at the top of the explorer (the title bar keeps only the command search).
 const project=document.createElement('label');project.className='explorer-project';project.innerHTML='<span>프로젝트</span>';project.append($('project-name'));explorer.append(project);
 const files=document.querySelector('.project-files');if(files)explorer.append(files);
 // The code Outline follows the source files (CubeIDE shows it beside the Project Explorer).
 const outline=document.querySelector('.outline-view');if(outline)explorer.append(outline);
 explorer.insertAdjacentHTML('beforeend','<section class="explorer-outline"><h3>회로 개요</h3><p id="explorer-circuit-summary" class="form-hint"></p><div class="explorer-links"><button type="button" data-goto-view="parts">부품 추가</button><button type="button" data-goto-view="examples">예제</button><button type="button" data-goto-view="board">핀 설정</button></div></section>');
 const debug=$('debug-panel');if(debug){debug.hidden=false;$('view-debug').append(debug);}
 const debugBar=document.createElement('div');debugBar.className='debug-toolbar';debugBar.setAttribute('role','toolbar');debugBar.setAttribute('aria-label','디버그 제어');
 const DEBUG_BUTTONS=[['start','디버그 시작','▶','run.debug'],['continue','계속','⏵','run.run'],['pause','일시정지','⏸','run.pause'],['over','한 줄 실행','↷','run.over'],['into','함수 안으로','↓','run.into'],['out','함수 밖으로','↑','run.out'],['stop','정지','■','run.stop']];
 for(const [cmd,label,glyph] of DEBUG_BUTTONS){const b=document.createElement('button');b.type='button';b.dataset.debug=cmd;b.setAttribute('aria-label',label);b.textContent=glyph;b.onclick=()=>{if(cmd==='start')$('debug-start')?.click();else if(cmd==='continue'){if($('run')?.textContent.includes('계속'))$('run').click();}else options.debugCommand?.(cmd);};debugBar.append(b);}
 const debugTitles=()=>{for(const [cmd,label,,id] of DEBUG_BUTTONS){const k=layout.keyFor(id);debugBar.querySelector(`[data-debug="${cmd}"]`).title=k?`${label} (${k})`:label;}};debugTitles();layout.onBindings(debugTitles);
 // The run target and build configuration live in the Run and Debug view.
 const runConfig=document.createElement('section');runConfig.className='run-config';runConfig.innerHTML='<h3>실행 환경</h3>';
 const targetLabel=document.querySelector('.native-target-label');if(targetLabel){[...targetLabel.childNodes].forEach(n=>{if(n.nodeType===3)n.remove();});runConfig.append(targetLabel);}if($('native-config'))runConfig.append($('native-config'));if($('sim-engine'))runConfig.append($('sim-engine'));
 $('view-debug').prepend(runConfig,debugBar);
 const docs=$('device-docs-panel');if(docs){docs.hidden=false;$('view-docs').append(docs);}
 document.querySelector('[data-monitor="debug"]')?.remove();
 const runArea=$('run-area'),toolbar=document.querySelector('.ide-toolbar');if(toolbar)runArea.append(toolbar);
 if($('debug-start'))$('debug-start').textContent='디버그';
 // Build, debug and the run tools are reached from the 실행 menu, the palette and the Run and Debug view, not the title bar.
 const holder=document.createElement('div');holder.id='hidden-controls';holder.hidden=true;document.body.append(holder);
 for(const id of ['ide-build','debug-start','step','native-tools','native-connection'])if($(id))holder.append($(id));
 // Source tabs become the editor group's tab strip.
 const group=$('group-code'),tabs=$('source-tabs');
 const tabRow=document.createElement('div');tabRow.className='group-tabs';const tabActions=document.createElement('div');tabActions.className='group-actions';tabActions.id='code-actions';
 if(tabs)tabRow.append(tabs);tabRow.append(tabActions);group.prepend(tabRow);
 // Code tools (import/check/export/reset/mode) live behind the editor "…" menu.
 const codeMenu=popover('code-tools-menu','코드 도구',[document.querySelector('.firmware-tools')]);
 const more=button('code-tools-menu-toggle','코드 도구','more','코드 도구 · 가져오기 · 검사 · 초기화');more.setAttribute('popovertarget','code-tools-menu');more.setAttribute('aria-haspopup','true');tabActions.append(more);anchor(codeMenu,more);
 // Bottom panel tabs: friendly labels and order.
 const tabLabels={issues:'문제',log:'출력',native:'터미널',bus:'직렬 모니터',wave:'파형',vars:'변수 그래프',signals:'로직 분석기',build:'빌드'};
 const strip=document.querySelector('.monitor-tabs');
 for(const name of ['issues','log','native','bus','wave','vars','signals','build']){const b=strip.querySelector(`[data-monitor="${name}"]`);if(b){if(!/\(\d+\)/.test(b.textContent))b.textContent=tabLabels[name];strip.append(b);}}
 // Panel actions
 const panelActions=$('panel-actions');
 const maxPanel=button('panel-maximize','패널 최대화','max','패널 최대화 / 복원');maxPanel.onclick=()=>layout.maximize('panel');
 const closePanel=button('panel-close','패널 닫기','close','패널 닫기 (Ctrl+J)');closePanel.onclick=()=>layout.toggle('panel');
 panelActions.append(maxPanel,closePanel);
 // Circuit group actions
 const circuitActions=$('circuit-actions');
 const maxCircuit=button('circuit-maximize','회로 최대화','max','회로 최대화 / 복원');maxCircuit.onclick=()=>layout.maximize('circuit');
 circuitActions.append(maxCircuit);
 const maxCode=button('code-maximize','편집기 최대화','max','편집기 최대화 / 복원');maxCode.onclick=()=>layout.maximize('code');tabActions.prepend(maxCode);
 // Wire colour palette behind a compact menu
 const palette=$('wire-palette'),wtool=document.querySelector('.workspace-toolbar');
 const paletteMenu=popover('wire-color-menu','배선 색상',[palette]);
 const paletteButton=document.createElement('button');paletteButton.type='button';paletteButton.id='wire-color-menu-toggle';paletteButton.className='workbench-menu-toggle';paletteButton.setAttribute('popovertarget','wire-color-menu');paletteButton.innerHTML='<span class="palette-current" aria-hidden="true"></span>배선 색상';
 wtool.querySelector('.tool-group').after(paletteButton);anchor(paletteMenu,paletteButton);
 const updateChip=()=>{const sel=palette.querySelector('.active');paletteButton.querySelector('.palette-current').style.setProperty('--swatch',sel?.dataset.color||'#23a68a');paletteButton.title=sel?.title||'배선 색상 선택';};
 new MutationObserver(updateChip).observe(palette,{subtree:true,attributes:true,attributeFilter:['class'],childList:true});updateChip();
 palette.addEventListener('click',e=>{if(e.target.closest('[data-color]'))paletteMenu.hidePopover();});
 // The buzzer sound switch belongs to the circuit, next to the wire colours.
 const sound=$('sound');if(sound){sound.classList.add('sound-toggle');paletteButton.after(sound);}
 const run=document.querySelector('.run-tools');
 // The run target menu (native-ide-ui.js) stays beside the run button.
 if(toolbar&&run){toolbar.prepend($('run'));const target=$('run-target-toggle');if(target)$('run').after(target);run.remove();}
 // ---- Activity bar ----
 const bar=$('activitybar');
 const top=document.createElement('div');top.className='activity-top';const bottom=document.createElement('div');bottom.className='activity-bottom';
 for(const id of state.activityOrder){const v=VIEWS.find(x=>x.id===id);const b=document.createElement('button');b.type='button';b.dataset.activity=v.id;b.className='activity-item';b.innerHTML=icon(v.id,24);b.setAttribute('aria-label',v.label);b.draggable=true;b.onclick=()=>layout.showView(v.id,{toggle:true});top.append(b);}
 bar.append(top,bottom);
 setupActivityTips(bar,id=>{const v=VIEWS.find(x=>x.id===id),k=layout.keyFor('view.'+id);return v?(k?`${v.label} (${k})`:v.label)+(v.hint?' · '+v.hint:''):'';});
 setupActivityDrag(top,order=>{state.activityOrder=order;save();});
 // Explorer quick links
 explorer.addEventListener('click',e=>{const b=e.target.closest('[data-goto-view]');if(b)layout.showView(b.dataset.gotoView);});
 // ---- Title bar layout toggles ----
 const actions=document.querySelector('.top-actions');
 const toggles=document.createElement('div');toggles.className='layout-toggles';toggles.setAttribute('role','group');toggles.setAttribute('aria-label','레이아웃');
 const tSide=button('toggle-sidebar','기본 사이드바 표시','sidebar','기본 사이드바 표시 / 숨기기 (Ctrl+B)');tSide.onclick=()=>layout.toggle('sidebar');
 const tPanel=button('toggle-panel','패널 표시','panel','패널 표시 / 숨기기 (Ctrl+J)');tPanel.onclick=()=>layout.toggle('panel');
 const tAux=button('toggle-aux','보조 사이드바 표시','aux','속성 패널 표시 / 숨기기 (Ctrl+Alt+B)');tAux.onclick=()=>layout.toggle('aux');
 toggles.append(tSide,tPanel,tAux);actions.insertBefore(toggles,$('save'));
 for(const id of ['new','workspace-open','open'])$(id)?.classList.add('titlebar-hidden');
 // Update appears left of the theme switch, and only while a new version is available.
 const appearance=actions.querySelector('.appearance-switch');if($('app-update'))actions.insertBefore($('app-update'),appearance||$('save'));
 $('auxbar-close').onclick=()=>layout.toggle('aux');
 // ---- Status bar ----
 const left=$('status-left'),right=$('status-right');
 const strip2=document.querySelector('.monitor-strip');
 const runState=strip2.firstElementChild;runState.classList.add('status-item','status-run');left.append(runState);
 const target=document.createElement('button');target.type='button';target.className='status-item status-button';target.id='status-target';target.title='실행 환경 선택 (실행 및 디버그)';target.onclick=()=>{layout.showView('debug');$('native-target')?.focus();};left.append(target);
 const problems=document.createElement('button');problems.type='button';problems.className='status-item status-button';problems.id='status-problems';problems.title='문제 보기';problems.onclick=()=>{const circuit=/\(\d+\)/.test(document.querySelector('[data-monitor="issues"]')?.textContent||'');layout.showPanel(!circuit&&$('build-errors')?.childElementCount?'build':'issues');};left.append(problems);
 for(const s of [...strip2.children]){s.classList.add('status-item');left.append(s);}
 const saveState=$('save-state');if(saveState){saveState.classList.add('status-item');left.append(saveState);}
 const buildStatus=$('build-status');if(buildStatus){buildStatus.classList.add('status-item');buildStatus.previousElementSibling?.classList.contains('toolbar-divider')&&buildStatus.previousElementSibling.remove();left.append(buildStatus);}
 strip2.remove();
 const position=document.querySelector('.editor-position');
 if(position){for(const child of [...position.children]){child.classList.add('status-item');if(child.tagName==='BUTTON')child.classList.add('status-button');right.append(child);}position.remove();}
 const badge=document.querySelector('.language-badge');if(badge){badge.classList.add('status-item');right.append(badge);}
 const board=document.createElement('span');board.className='status-item';board.id='status-board';board.textContent='NUCLEO-F446RE';right.append(board);
 const bell=document.createElement('button');bell.type='button';bell.className='status-item status-button';bell.id='status-notifications';bell.innerHTML=icon('bell',14);bell.title='알림';bell.setAttribute('aria-label','알림 보기');bell.onclick=()=>{const f=$('app-feedback');if(f&&f.dataset.scope)f.hidden=!f.hidden;else layout.showPanel('log');};right.append(bell);
 const update=()=>{
  const t=$('native-target');target.textContent=t?'⚙ '+(t.selectedOptions[0]?.textContent||''):'';
  // Circuit issues plus the build errors/warnings listed in the 빌드 panel.
  const issues=Number(document.querySelector('[data-monitor="issues"]')?.textContent.match(/\((\d+)\)/)?.[1]||0)+($('build-errors')?.querySelectorAll('.build-error:not(.note):not(.info)').length||0);problems.innerHTML=`<span aria-hidden="true">⊗</span> ${issues}`;problems.setAttribute('aria-label',`문제 ${issues}건`);
  const runningState=$('status-led')?.className==='running';shell.dataset.running=String(runningState);
  board.textContent=$('current-board-name')?.textContent||'NUCLEO-F446RE';
 };
 new MutationObserver(update).observe(document.querySelector('.monitor-tabs'),{subtree:true,characterData:true,childList:true});
 if($('build-errors'))new MutationObserver(update).observe($('build-errors'),{childList:true});
 if($('status-led'))new MutationObserver(update).observe($('status-led'),{attributes:true});
 $('native-target')?.addEventListener('change',update);$('native-target')?.addEventListener('boards',update);new MutationObserver(update).observe($('current-board-name'),{childList:true,characterData:true,subtree:true});update();
 // ---- HAL example list ----
 setupExampleList();
 // ---- Sashes ----
 sash($('sash-sidebar'),'x',()=>state.sidebar,v=>{state.sidebar=clamp(v,170,640);},1,apply,save);
 sash($('sash-aux'),'x',()=>state.aux,v=>{state.aux=clamp(v,200,640);},-1,apply,save);
 sash($('sash-panel'),'y',()=>state.panel,v=>{state.panel=clamp(v,90,Math.max(120,innerHeight-220));},-1,apply,save);
 ratioSash($('sash-editor'),state,apply,save);
 // ---- Menus, palette, keys ----
 registerCommands(layout,options);
 buildMenus(layout);
 setPalette(setupPalette(layout,options));
 keyboard(layout,options);
 setupKeybindingsView(layout);
 setSettings(setupSettingsDialog(layout));
 setupDock(layout,state,save);
 $('command-palette-open').onclick=()=>layout.openPalette('>');
 // Feedback banner becomes a toast with an icon.
 $('app-feedback')?.classList.add('toast');
 // Settings: keep the legacy tab hooks working (view.settings opens the settings view).
 for(const b of document.querySelectorAll('.panel-tabs [data-tab="settings"],.panel-tabs [data-tab="docs"]'))b.hidden=true;
}

function setupExampleList(){
 const select=$('hal-example'),list=$('hal-example-list');if(!select||!list)return;
 const render=()=>{
  // Board groups (<optgroup>) become headings; an option listed in two groups appears under both.
  const item=o=>{let text=o.textContent;const sim=/ · SIM$/.test(text);text=text.replace(/ · SIM$/,'');const arm=/ · ARM$/.test(text);text=text.replace(/ · ARM$/,'');const parts=text.split(' · ');const kind=parts.length>1?parts.shift():'';const name=parts.join(' · ');return `<button type="button" role="option" class="example-item" data-example="${o.value}" title="${esc(name)}"><strong>${esc(name)}</strong><span class="example-meta">${kind?`<span class="example-tag">${esc(kind)}</span>`:''}${arm?'<span class="example-tag arm">ARM 빌드</span>':''}${sim?'<span class="example-tag arm" title="FatFs를 시뮬레이터가 제공하므로 회로 시뮬레이터 대상에서 실행합니다">시뮬레이터 전용</span>':''}</span></button>`;};
  const groups=[...select.querySelectorAll('optgroup')];
  list.innerHTML=groups.length?groups.map(g=>`<p class="example-group" role="presentation">${esc(g.label)} <span>${g.children.length}</span></p>`+[...g.children].map(item).join('')).join(''):'<p class="form-hint">검색 결과가 없습니다.</p>';
 };
 new MutationObserver(render).observe(select,{childList:true});render();
 list.addEventListener('click',e=>{const b=e.target.closest('[data-example]');if(!b||select.disabled)return;select.value=b.dataset.example;select.dispatchEvent(new Event('change',{bubbles:true}));});
 list.addEventListener('keydown',e=>{const items=[...list.querySelectorAll('[data-example]')],i=items.indexOf(document.activeElement);if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();items[clamp(i+(e.key==='ArrowDown'?1:-1),0,items.length-1)]?.focus();}});
 $('hal-example-search').addEventListener('keydown',e=>{if(e.key==='ArrowDown'){e.preventDefault();list.querySelector('[data-example]')?.focus();}if(e.key==='Enter'){list.querySelector('[data-example]')?.click();}});
}
