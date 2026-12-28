import {createCodeEditor} from './generated/code-editor.js';
import {compile} from './parser.js';
import {compileHal} from './hal-source.js';
import {compileFsp} from './fsp-interp.js';
import {sourceFiles} from './source-files.js';
import {esc} from './render.js';
import {withKey} from './keybindings.js';
import {setupCodeFormat} from './code-format-ui.js';
import {setupNativeIde} from './native-ide-ui.js';
import {$} from './common.js';
import {halFiles} from './peripheral-files.js';
import {setupSourceEdits} from './ide/source-edits.js';
import {setupAssistance} from './ide/assistance.js';
import {setupProjectTree} from './ide/project-tree.js';
import {setupSourceTabs} from './ide/source-tabs.js';
import {setupOutline} from './ide/outline.js';
import {setupDebugView} from './ide/debug-view.js';
import {setupSourceDialog} from './ide/source-dialog.js';
import {setupNewProject} from './ide/new-project.js';

export function setupIde(o){
  let built=null,sourceKey='';
  const points=()=>o.getProject().ide?.breakpoints||[],watches=()=>o.getProject().ide?.watches||[];
  const settings=()=>o.getProject().ide??=( {breakpoints:[],watches:[]} );
  // What the parts in src/ide share: this state, and the functions each part says it puts on it.
  const ide={o,folder:'',lastPause:'',native:null,emptyTabs:false,treeLabels:new Map()};
  const editor=createCodeEditor({textarea:$('code'),getFile:o.getSource,getFiles:()=>sourceFiles(o.getProject()),onBreakpoint:toggleBreakpoint,onBreakpointsMoved:(file,moved)=>{const unique=[...new Map(moved.map(b=>[b.line,b])).values()];settings().breakpoints=[...points().filter(b=>b.file!==file),...unique];o.saveLocal();ide.debugView();},onPosition:p=>{$('cursor-position').textContent=`줄 ${p?.lineNumber||1}, 열 ${p?.column||1}`;},getFamily:()=>o.getProject().mcu?.family||'STM32F446RE',getGenerated:()=>ide.generatedFiles(),onExternal:()=>ide.tabsView(),
    canEdit:file=>ide.canEditExternal(file),readOnlyMessage:file=>ide.externalReadOnlyMessage(file),onExternalEdit:(file,text,meta)=>ide.adoptExternal(file,text,meta)});
  // Features 25 and 26 — open tabs. A project starts with a tab for each of its files; a tab can be closed (×, the tab's
  // context menu, "모두 닫기") and comes back when the file is opened from the explorer. Closing is only about the tab
  // row: the file stays in the project and its text is kept, also while the program runs. closedTabs holds the closed
  // ones; emptyTabs is set when the last tab was closed (the editor then shows a note instead of a file).
  const closedTabs=new Set();
  function select(file,line,column){closedTabs.delete(file);ide.emptyTabs=false;editor.showProject();o.selectSource(file);o.layout.reveal('code');document.querySelector('[data-tab="code"]').click();if(line)editor.goto(line,column);}
  // The debug view lives in the side bar; every other monitor is a bottom-panel tab.
  function showMonitor(name){if(name==='debug'){o.layout.showView('debug');return;}o.layout.showPanel(name);}
  function toggleBreakpoint(file,line){if(!Number.isInteger(line)||line<1)return;o.checkpoint();const p=settings(),i=p.breakpoints.findIndex(b=>b.file===file&&b.line===line);if(i<0)p.breakpoints.push({file,line});else p.breakpoints.splice(i,1);const r=o.getSession()?.runtime;if(r)r.debug.breakpoints=new Set(points().map(b=>`${b.file}:${b.line}`));o.saveLocal();ide.native?.syncBreakpoints();ide.debugView();}
  // An FSP project's main source is e² studio's src/hal_entry.c (stored as the project's main file).
  const shown=name=>name==='main.c'&&o.getProject().firmware?.mode==='fsp'?'hal_entry.c':name;
  const sourceFolded=new Set();
  const wholeTree=()=>{const p=o.getProject();return ['hal','fsp'].includes(p.firmware?.mode)&&!!p.mcu;};
  Object.assign(ide,{points,watches,settings,editor,closedTabs,select,showMonitor,toggleBreakpoint,shown,wholeTree,sync,controls});
  setupSourceEdits(ide);setupAssistance(ide);setupProjectTree(ide);setupSourceTabs(ide);setupOutline(ide);setupDebugView(ide);setupSourceDialog(ide);setupNewProject(ide);
  function sync(){
    {const ext=editor.externalFile(),p=o.getProject();if(ext&&ide.canEditExternal(ext.file)){const leaf=ext.file.split('/').at(-1),own=(p.firmware?.files||[]).find(f=>(f.origin||ide.treeLabels.get(ext.file)===f.name)&&f.name.split('/').at(-1)===leaf&&(f.of===ext.file||f.name===(ide.treeLabels.get(ext.file)||ext.file)));if(own){editor.closeExternal(ext.file);select(own.name);return;}}}
    const focused=document.activeElement?.closest('[data-source]'),focusSource=focused?.dataset.source,focusContainer=focused?.parentElement.id;
    const files=sourceFiles(o.getProject()),active=o.getSource(),key=JSON.stringify([o.getProject().firmware?.mode,files]);if(sourceKey&&sourceKey!==key){built=null;$('build-status').textContent='변경됨 · 빌드 필요';editor.diagnostics([]);}sourceKey=key;
    // A file kept in a folder (Core/Src/app.c) shows its name with the folder beside it, as the build file list does.
    const folderOfFile=name=>name==='main.c'?(o.getProject().firmware?.mainFolder??''):name.split('/').slice(0,-1).join('/'),leaf=name=>shown(name).split('/').at(-1);
    // Feature 28: the project's files as a tree — a folder (Core, Core/Src, USER …) folds and its files sit one step in,
    // as in the project structure below. A folder is there because a file's name has it; main.c sits in the folder it
    // was imported from. The folders a user folded stay folded while the list is drawn again.
    const kind=name=>name.endsWith('.h')?'H':/\.s$/i.test(name)?'S':name.endsWith('.ld')?'L':'C';
    const fileRow=f=>`<button data-source="${esc(f.name)}" class="${f.name===active?'active':''}" title="${esc((folderOfFile(f.name)?folderOfFile(f.name)+'/':'')+leaf(f.name))}"><span class="file-kind">${kind(f.name)}</span><span class="file-label">${esc(leaf(f.name))}</span></button>`;
    const root={folders:new Map(),files:[]};
    for(const f of files){let node=root;for(const part of folderOfFile(f.name).split('/').filter(Boolean)){if(!node.folders.has(part))node.folders.set(part,{folders:new Map(),files:[]});node=node.folders.get(part);}node.files.push(f);}
    const drawTree=(node,path)=>[...[...node.folders].sort(([a],[b])=>a.localeCompare(b)).map(([name,child])=>{const full=path?path+'/'+name:name;return `<details class="tree-folder" data-src-folder="${esc(full)}"${sourceFolded.has(full)?'':' open'}><summary>${esc(name)}</summary><div class="tree-children">${drawTree(child,full)}</div></details>`;}),...node.files.map(fileRow)].join('');
    // Feature 56: a HAL or FSP project shows the whole project here as one tree (buildFilesView), as CubeIDE's Project
    // Explorer does; other projects list their files.
    if(wholeTree())ide.buildFilesView();else $('file-tree').innerHTML=drawTree(root,'');
    for(const el of $('file-tree').querySelectorAll('[data-src-folder]'))el.addEventListener('toggle',()=>{if(el.open)sourceFolded.delete(el.dataset.srcFolder);else sourceFolded.add(el.dataset.srcFolder);});
    for(const el of $('file-tree').querySelectorAll('[data-source]'))el.onclick=()=>select(el.dataset.source);editor.refreshGenerated();ide.tabsView();
    const wp=ide.folder||'미저장 프로젝트';$('workspace-path').textContent=wp;$('workspace-path').title=wp;editor.reset();if(!ide.native?.selected())editor.updateDebug(points(),o.getSession()?.runtime?.debug.paused?o.getSession().runtime.location:null);ide.native?.sync();controls();if(!o.isRunning())ide.debugView();
    if(focusSource&&focusContainer)[...$(focusContainer).querySelectorAll('[data-source]')].find(el=>el.dataset.source===focusSource)?.focus({preventScroll:true});
  }
  document.addEventListener('ide-notice',e=>o.log(e.detail,'error'));
  function controls(){const running=o.isRunning(),r=o.getSession()?.runtime,paused=!!r?.debug.paused;
    ide.native?.controls();if(ide.native?.selected())return;
    for(const id of ['source-add','source-rename','source-delete','ide-build','debug-start'])$(id).disabled=running;
    for(const id of ['source-rename','source-delete'])$(id).disabled=running||o.getSource()==='main.c';
  }
  function build({reveal=true}={}){
    if(o.isRunning())return null;editor.diagnostics([]);$('build-errors').replaceChildren();if(reveal)showMonitor('build');
    try{const p=o.getProject(),program=p.firmware?.mode==='fsp'?compileFsp(p.code,p.firmware.files,p.mcu):p.firmware?.mode==='hal'?compileHal(p.code,halFiles(p),p.mcu?.family):compile(p.code);built=program;$('build-status').textContent='빌드 통과';$('build-output').textContent=`빌드 성공 · ${sourceFiles(p).length}개 파일 · ${Object.keys(program.functions).length}개 함수\n시뮬레이터 실행 프로그램을 준비했습니다. 전원·배선·HAL 설정은 실행 시 검사합니다.`;return program;}
    catch(e){built=null;$('build-status').textContent='빌드 실패';$('build-output').textContent='빌드 실패 — 아래 항목을 누르면 오류 위치로 이동합니다.';const m=/^(?:(.+?):)?(\d+)(?:행)?:/.exec(e.message),loc=e.location||{file:m?.[1]||'main.c',line:Number(m?.[2]||1)},d={...loc,message:e.message};editor.diagnostics([d]);const b=document.createElement('button');b.className='build-error';b.textContent=e.message;b.onclick=()=>select(loc.file,loc.line);$('build-errors').append(b);return null;}
  }
  const doBuild=()=>ide.native?.selected()?ide.native.build():ide.native?.emulator()?o.buildFirmware?.():build(),doDebug=command=>{
    if(ide.native?.selected())return ide.native.command(command);
    const r=o.getSession()?.runtime,paused=!!r?.debug.paused;
    if(command==='start'&&o.isRunning()||command==='pause'&&(!r||paused)||command==='stop'&&!o.isRunning())return;
    if(['into','over','out'].includes(command)&&(!paused||command==='out'&&r.depth<=1))return;
    o.debugCommand(command);
  };
  $('ide-build').onclick=doBuild;$('firmware-check').onclick=doBuild;
  $('debug-start').onclick=()=>doDebug('start');$('debug-start').title=withKey('시작 위치에서 디버깅','run.debug');
  $('workspace-open').disabled=!window.desktop?.openWorkspace;$('workspace-open').onclick=()=>o.requestReplace(async()=>{try{const opened=await window.desktop.openWorkspace();if(!opened)return;o.openProjectData(JSON.parse(opened.text),{preserveWorkspace:true});ide.folder=opened.directory;sync();o.feedback.clear('open');}catch(e){o.log(e.message,'error');o.feedback.show('프로젝트를 열지 못했습니다. 현재 작업은 유지됩니다. 파일과 폴더를 확인해 다시 열어 주세요.','open');}});
  document.addEventListener('ide-open-source',e=>select(e.detail.file,e.detail.line));
  let languageService=null;const setService=editor.setLanguageService;editor.setLanguageService=service=>{languageService=service;setService(service);};
  const formatter=setupCodeFormat({code:editor,textarea:$('code'),lsp:{enabled:()=>!!languageService?.enabled()},log:o.log});
  ide.native=setupNativeIde({o,editor,select,showMonitor,points,watches,toggleBreakpoint});
  return {closeAllTabs:ide.closeAllTabs,sync,controls,build,editor,debugView:ide.debugView,debug:doDebug,format:()=>formatter.formatDocument(),formatSelection:()=>formatter.formatSelection(),emulator:()=>!!ide.native?.emulator(),gccSimulation:tools=>!!ide.native?.gccSimulation(tools),ensureSimTools:()=>ide.native?ide.native.ensureSimTools():Promise.resolve('interpreter'),recheckTools:()=>ide.native?ide.native.recheckTools():Promise.resolve(false),nativePaused:()=>!!ide.native?.paused(),buildElf:source=>ide.native.buildElf(source),connectedBoards:()=>ide.native?.boards?.()||[],nativeBusy:()=>ide.native.busy(),breakpoints:()=>points().map(b=>`${b.file}:${b.line}`),invalidate(){built=null;sourceKey=JSON.stringify([o.getProject().firmware?.mode,sourceFiles(o.getProject())]);$('build-status').textContent='변경됨 · 빌드 필요';editor.diagnostics([]);ide.native.queueLanguage();
    // The configuration changed (Pinout / RA Configuration applied): the project tree, Developer Assistance and an open
    // generated file follow the new stacks.
    editor.refreshGenerated();ide.buildFilesView();ide.assistView();},reset({preserveWorkspace=false,keepFolder=false}={}){closedTabs.clear();ide.emptyTabs=false;if(!preserveWorkspace&&!keepFolder)window.desktop?.clearWorkspace?.().catch(e=>o.log(e.message,'error'));if(!keepFolder)ide.folder='';built=null;ide.lastPause='';sourceKey='';$('build-status').textContent='시뮬레이터용 빌드';editor.diagnostics([]);ide.native.reset();sync();},async saveWorkspace(text){if(!ide.folder)return false;await window.desktop.saveWorkspace(text);return true;},
    // Feature 68: the project's folder ('' without one), a folder another part of the app opened, the "new project" window.
    hasFolder:()=>!!ide.folder,folderPath:()=>ide.folder,setFolder(directory){ide.folder=directory||'';sync();o.saveLocal();},openProjectDialog:ide.openProjectDialog};
}
