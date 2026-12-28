// The commands of the app, by id, and the menus that list them.
import {$,esc} from '../common.js';
import {VIEWS} from './views.js';
import {keyOf} from './keys.js';
const click=id=>()=>{const el=$(id);if(el&&!el.disabled)el.click();};

export function registerCommands(layout,options){
 const key=e=>e;
 const views=VIEWS.map(v=>({id:'view.'+v.id,label:`보기: ${v.label} 열기`,group:'보기',run:()=>layout.showView(v.id)}));
 layout.register([
  {id:'file.newProject',label:'새 프로젝트',group:'파일',run:click('new')},
  {id:'file.openProject',label:'프로젝트 폴더 열기',group:'파일',run:click('workspace-open')},
  {id:'file.openCircuit',label:'회로 파일 열기 (.stm32lab)',group:'파일',run:click('open')},
  {id:'file.save',label:'저장',keys:'Ctrl+S',group:'파일',run:click('save')},
  {id:'file.exportMain',label:'main.c 내보내기',group:'파일',run:click('main-export')},
  {id:'file.openElf',label:'펌웨어 ELF 열기 (에뮬레이터에서 실행)',group:'파일',run:()=>options.openElf?.()},
  {id:'file.import',label:'.ioc / C 소스 가져오기',group:'파일',run:click('firmware-import')},
  {id:'file.importFolder',label:'Cube 프로젝트 폴더 가져오기',group:'파일',run:click('firmware-folder')},
  {id:'file.addSource',label:'소스 파일 추가',group:'파일',run:click('source-add')},{id:'editor.closeAll',label:'편집기 탭 모두 닫기',keywords:'close all tabs',group:'파일',run:()=>options.closeAllTabs?.()},
  {id:'edit.undo',label:'실행 취소',keys:'Ctrl+Z',group:'편집',run:click('undo')},
  {id:'edit.redo',label:'다시 실행',keys:'Ctrl+Y',group:'편집',run:click('redo')},
  {id:'edit.find',label:'찾기',keys:'Ctrl+F',group:'편집',run:()=>options.find?.(false)},
  {id:'edit.format',label:'코드 정렬',group:'편집',run:()=>options.formatCode?.()},
  {id:'edit.formatSelection',label:'선택 영역 코드 정렬',group:'편집',run:()=>options.formatSelection?.()},
  {id:'edit.replace',label:'바꾸기',keys:'Ctrl+R',group:'편집',run:()=>options.find?.(true)},
  {id:'edit.rotate',label:'회로: 선택 항목 45° 회전',keys:'R',group:'편집',run:click('rotate')},
  {id:'edit.delete',label:'회로: 선택 항목 삭제',keys:'Delete',group:'편집',run:click('delete')},
  {id:'edit.codeReset',label:'코드 초기화',group:'편집',run:click('code-reset')},
  {id:'edit.boardReset',label:'보드 구성 초기화',group:'편집',run:click('board-reset')},
  {id:'view.palette',label:'명령 팔레트',group:'보기',run:()=>layout.openPalette('>')},
  {id:'view.quickOpen',label:'파일로 이동',group:'보기',run:()=>layout.openPalette('')},
  ...views,
  {id:'view.settings',label:'설정 (화면 · 테마 · 글꼴 · 단축키)',group:'편집',run:()=>options.openSettings?.('general')},
  {id:'view.keybindings',label:'설정: 단축키',keywords:'키보드 단축키 보기 keybindings shortcuts',group:'편집',run:()=>options.openSettings?.('keys')},
  {id:'view.toggleSidebar',label:'기본 사이드바 표시 전환',group:'보기',run:()=>layout.toggle('sidebar')},
  {id:'view.togglePanel',label:'패널 표시 전환',group:'보기',run:()=>layout.toggle('panel')},
  {id:'view.toggleAux',label:'속성 패널(보조 사이드바) 표시 전환',group:'보기',run:()=>layout.toggle('aux')},
  {id:'view.problems',label:'패널: 문제 보기',group:'보기',run:()=>layout.showPanel('issues')},
  {id:'view.output',label:'패널: 출력 보기',group:'보기',run:()=>layout.showPanel('log')},
  {id:'view.terminal',label:'패널: 터미널 보기',group:'보기',run:()=>layout.showPanel('native')},
  {id:'view.serial',label:'패널: 직렬 모니터 보기',group:'보기',run:()=>layout.showPanel('bus')},
  {id:'view.wave',label:'패널: 파형 보기',group:'보기',run:()=>layout.showPanel('wave')},
  {id:'view.logic',label:'패널: 로직 분석기 보기',group:'보기',run:()=>layout.showPanel('signals')},
  {id:'view.variables',label:'패널: 변수 그래프 보기',group:'보기',run:()=>layout.showPanel('vars')},
  {id:'view.theme',label:'화면 테마: Dark / White 전환',group:'보기',run:click('appearance-toggle')},
  {id:'run.run',label:'실행 / 계속',group:'실행',run:()=>options.runCommand?.('run')},
  {id:'run.debug',label:'디버그 시작 / 계속',group:'실행',run:()=>options.runCommand?.('debug')},
  {id:'run.stop',label:'디버그 및 실행 중지',keywords:'debug stop',group:'실행',run:()=>options.debugCommand?.('stop')},
  {id:'run.pause',label:'일시정지',keywords:'디버그 debug step',group:'실행',run:()=>options.debugCommand?.('pause')},
  {id:'run.over',label:'한 줄 실행',keywords:'디버그 debug step',group:'실행',run:()=>options.debugCommand?.('over')},
  {id:'run.into',label:'함수 안으로',keywords:'디버그 debug step',group:'실행',run:()=>options.debugCommand?.('into')},
  {id:'run.out',label:'함수 밖으로',keywords:'디버그 debug step',group:'실행',run:()=>options.debugCommand?.('out')},
  {id:'run.step',label:'20 ms 한 단계 실행',group:'실행',run:click('step')},
  {id:'run.build',label:'빌드',group:'실행',run:click('ide-build')},
  {id:'run.target.sim',label:'실행 대상: 시뮬레이터 (C 해석)',group:'실행',run:()=>options.setTarget?.('simulator')},
  {id:'run.target.emu',label:'실행 대상: 펌웨어 에뮬레이터 (ARM ELF)',group:'실행',run:()=>options.setTarget?.('emulator')},
  {id:'run.target.arm',label:'실행 대상: 연결된 보드 (ARM GCC)',group:'실행',run:()=>options.setTarget?.('arm')},
  {id:'run.target.host',label:'실행 대상: Windows · C/C++',group:'실행',run:()=>options.setTarget?.('host')},
  {id:'run.tools',label:'개발 도구 설정',group:'편집',run:click('native-tools')},
  {id:'run.pinout',label:'Pinout & Configuration 열기',group:'실행',run:click('pinout-open')},
  {id:'terminal.start',label:'터미널: 시작',group:'터미널',run:()=>{layout.showPanel('native');click('terminal-start')();}},
  {id:'terminal.stop',label:'터미널: 종료',group:'터미널',run:click('terminal-close')},
  {id:'terminal.clear',label:'출력 지우기',group:'터미널',run:click('clear-console')},
  {id:'help.guide',label:'사용 방법',group:'도움말',run:click('help')},
  {id:'help.changelog',label:'업데이트 로그',keywords:'변경 내역 릴리스 노트 changelog release notes',group:'도움말',run:()=>options.openUpdateLog?.()},
  {id:'help.about',label:'버전 정보 · 업데이트 상태',group:'도움말',run:click('app-update')},
  {id:'help.update',label:'업데이트 확인 · 설치',group:'도움말',run:()=>options.openSettings?.('update')}
 ].map(key));
}

export function buildMenus(layout){
 const bar=$('menubar');
 const groups=['파일','편집','보기','실행','터미널','도움말'];
 const map={'파일':['file.newProject','file.openProject','file.openCircuit','-','file.save','file.exportMain','-','file.import','file.importFolder','file.addSource','-','file.openElf'],
  '편집':['edit.undo','edit.redo','-','edit.find','edit.replace','-','edit.format','edit.formatSelection','-','edit.rotate','edit.delete','-','edit.codeReset','edit.boardReset','-','view.settings','run.tools'],
  '보기':['view.palette','view.quickOpen','-','view.explorer','view.parts','view.examples','view.board','view.debug','view.docs','-','view.toggleSidebar','view.togglePanel','view.toggleAux','-','view.problems','view.output','view.terminal','view.serial','view.wave','view.logic'],
  '실행':['run.run','run.debug','run.stop','run.pause','-','run.over','run.into','run.out','run.step','-','run.build','-','run.target.sim','run.target.emu','run.target.arm','run.target.host','-','run.pinout'],
  '터미널':['terminal.start','terminal.stop','terminal.clear'],
  '도움말':['help.guide','help.changelog','-','help.about']};
 const byId=new Map(layout.commands().map(c=>[c.id,c]));
 let open=null;
 for(const g of groups){
  const b=document.createElement('button');b.type='button';b.className='menubar-item';b.textContent=g;b.setAttribute('aria-haspopup','menu');b.setAttribute('aria-expanded','false');
  const menu=document.createElement('div');menu.className='menu workbench-popover';menu.setAttribute('popover','auto');menu.setAttribute('role','menu');menu.setAttribute('aria-label',g);menu.id='menu-'+groups.indexOf(g);
  for(const id of map[g]){if(id==='-'){const hr=document.createElement('div');hr.className='menu-separator';hr.setAttribute('role','separator');menu.append(hr);continue;}const c=byId.get(id);if(!c)continue;const item=document.createElement('button');item.type='button';item.className='menu-item';item.setAttribute('role','menuitem');item.dataset.command=c.id;item.innerHTML=`<span>${esc(c.label.replace(/^보기: |^패널: /,''))}</span><kbd></kbd>`;item.onclick=()=>{menu.hidePopover();c.run();};menu.append(item);}
  document.body.append(menu);b.setAttribute('popovertarget',menu.id);bar.append(b);
  // Position and fill shortcuts before the menu is shown: 'toggle' fires after it is already visible.
  menu.addEventListener('beforetoggle',e=>{if(e.newState!=='open')return;open=menu;const r=b.getBoundingClientRect();menu.style.left=r.left+'px';menu.style.top=(r.bottom+2)+'px';refreshMenu(menu);});
  menu.addEventListener('toggle',e=>{b.setAttribute('aria-expanded',String(e.newState==='open'));if(e.newState!=='open'&&open===menu)open=null;});
  b.addEventListener('pointerenter',()=>{if(open&&open!==menu){open.hidePopover();menu.showPopover();}});
  menu.addEventListener('keydown',e=>{const items=[...menu.querySelectorAll('.menu-item:not(:disabled)')],i=items.indexOf(document.activeElement);if(e.key==='ArrowDown'||e.key==='ArrowUp'){e.preventDefault();items[(i+(e.key==='ArrowDown'?1:items.length-1))%items.length]?.focus();}if(e.key==='ArrowRight'||e.key==='ArrowLeft'){e.preventDefault();const menus=[...bar.children],j=menus.indexOf(b),next=menus[(j+(e.key==='ArrowRight'?1:menus.length-1))%menus.length];menu.hidePopover();next.click();requestAnimationFrame(()=>document.querySelector('#'+next.getAttribute('popovertarget')+' .menu-item')?.focus());}});
 }
 // Escape closes an open menu before the circuit editor's own Escape handling sees it.
 window.addEventListener('keydown',e=>{if(open&&e.key==='Escape'){e.preventDefault();e.stopImmediatePropagation();const b=bar.querySelector(`[popovertarget="${open.id}"]`);open.hidePopover();b?.focus();}},true);
 function refreshMenu(menu){
  // Mirror the enabled state of the controls each command clicks.
  const targets={'file.newProject':'new','file.openProject':'workspace-open','file.openCircuit':'open','file.save':'save','file.exportMain':'main-export','file.import':'firmware-import','file.importFolder':'firmware-folder','file.addSource':'source-add','edit.undo':'undo','edit.redo':'redo','edit.rotate':'rotate','edit.delete':'delete','edit.codeReset':'code-reset','edit.boardReset':'board-reset','run.debug':'debug-start','run.step':'step','run.build':'ide-build','run.tools':'native-tools','run.pinout':'pinout-open','terminal.start':'terminal-start','terminal.stop':'terminal-close'};
  for(const item of menu.querySelectorAll('[data-command]')){const k=keyOf(layout,byId.get(item.dataset.command)),kbd=item.querySelector('kbd');kbd.textContent=k;kbd.hidden=!k;const id=targets[item.dataset.command];const el=id&&$(id);item.disabled=!!id&&(!el||el.disabled||(el.hidden&&!['new','workspace-open','open','step','native-tools'].includes(id)));}
 }
}
