import {withKey} from './keybindings.js';
import {buildLevelFlag,withBuildLevel} from './build-level.js';
import {$} from './common.js';
import {setupBoards} from './native/boards.js';
import {setupRunTargetMenu} from './native/run-target-menu.js';
import {setupLanguage} from './native/language.js';
import {setupTools} from './native/tools.js';
import {setupNativeDebug} from './native/debug-view.js';
import {basename,projectFileName} from './native/file-names.js';

export function setupNativeIde({o,editor,select,showMonitor,points,watches,toggleBreakpoint}){
 const api=window.nativeIde;
 // What the parts in src/native share: this state, and the functions each part says it puts on it.
 const ide={o,editor,select,showMonitor,points,watches,toggleBreakpoint,api,state:'idle',lastStop:null,frame:0,sequence:0,language:false,languageReady:false,breakpointStates:[],connection:{server:'openocd',endpoint:'127.0.0.1:3333',flash:true},fspFallback:false,boards:[]};let building=false,working=false;
 try{ide.connection={...ide.connection,...JSON.parse(localStorage.getItem('stm32lab.debugConnection')||'{}')};}catch{}
 // 'emulator' builds with ARM GCC but runs the ELF in the renderer, so GDB/run flows stay off.
 // Simulator engine 'gcc' (the default): a HAL program is built with the board's ARM GCC like a real-board build (every
 // header and C library function) and runs on the firmware emulator in the circuit. 'interpreter' is the built-in C
 // interpreter; it also runs sketches and FatFs programs (the installed tools have no FatFs).
 const ENGINE_KEY='stm32lab.simEngine',FATFS=/#\s*include\s*[<"](?:ff|fatfs|ff_gen_drv|diskio|sd_diskio|user_diskio|bsp_driver_sd|fatfs_platform)\.h[>"]/;
 const engine=()=>{try{return localStorage.getItem(ENGINE_KEY)==='interpreter'?'interpreter':'gcc';}catch{return 'gcc';}},setEngine=value=>{try{localStorage.setItem(ENGINE_KEY,value);}catch{}};
 // An FSP project (Renesas RA) picks its engine like an STM32 one: the ARM GCC build on the RA6E1 emulator, or the
 // built-in interpreter (fsp-interp.js). Without ARM GCC and FSP installed the run uses the interpreter (fspFallback, set
 // by ensureSimTools for that run); `tools` asks whether the engine wants ARM GCC regardless.
 const fspProject=()=>o.getProject().firmware?.mode==='fsp';
 function gccSimulation(tools=false){if(!api||$('native-target').value!=='simulator')return false;if(engine()!=='gcc')return false;if(fspProject())return tools||!ide.fspFallback;const p=o.getProject();return p.firmware?.mode==='hal'&&![p.code||'',...(p.firmware.files||[]).map(f=>f.text)].some(text=>FATFS.test(text));}
 const emulator=()=>$('native-target').value==='emulator'||gccSimulation();
 const selected=()=>!['simulator','emulator'].includes($('native-target').value),config=()=>({target:$('native-target').value,configuration:$('native-config').value}),text=()=>JSON.stringify(o.getProject());
 const busy=()=>working||building||['starting','running','paused','finishing'].includes(ide.state);
 // clangd and GDB serve only the ARM and Windows targets.
 const gcc=()=>['arm','host'].includes($('native-target').value);
 const append=(id,value)=>{const el=$(id);el.textContent=(el.textContent+value).slice(-350000);el.scrollTop=el.scrollHeight;};
 function report(error){o.log(error.message,'error');append('native-output',error.message+'\n');if(selected())$('build-status').textContent=error.message;}
 async function guard(task){try{return await task();}catch(e){report(e);return null;}}
 function control(){
  const native=selected(),locked=busy(),paused=ide.state==='paused';
  $('sim-engine').hidden=!api||$('native-target').value!=='simulator';$('sim-engine').value=engine();$('sim-engine').disabled=locked||o.isSimulationRunning();
  $('native-config').hidden=!native&&!emulator();$('native-connection').hidden=config().target!=='arm';$('native-build-actions').hidden=!native;$('native-debug-details').hidden=!native&&!emulator();
  document.querySelector('.firmware-tools').hidden=native&&config().target==='host';
  $('sound').hidden=$('step').hidden=native;
  $('native-target').disabled=locked||o.isSimulationRunning();if($('run-target-toggle'))$('run-target-toggle').disabled=$('native-target').disabled;$('native-config').disabled=locked;$('native-tools').disabled=locked;$('native-connection').disabled=locked;
  if(emulator()){$('ide-build').title=withKey('ARM GCC 빌드 → 펌웨어 에뮬레이터','run.build');document.querySelector('.language-badge').textContent='ARM ELF · 에뮬레이터';return;}
  if(!native){$('ide-build').title=withKey('시뮬레이터용 빌드','run.build');return;}
  document.querySelector('.language-badge').textContent=config().target==='arm'?'ARM · STM32 HAL':'C/C++ · GCC';
  $('ide-build').title=withKey('GCC 컴파일 및 링크','run.build');
  $('code').readOnly=locked;for(const id of ['source-add','ide-build','debug-start','new','open','workspace-open','source-rename','source-delete'])$(id).disabled=locked||(['source-rename','source-delete'].includes(id)&&o.getSource()==='main.c');
  $('run').disabled=building||working;$('run').textContent=paused?'⏵ 계속':locked?'■ 실행 정지':'▶ 실행';$('step').disabled=true;
  $('run-status').textContent=building?'컴파일 중':({idle:'준비됨',starting:'디버거 연결 중',running:'실행 중',paused:'일시정지',exited:'실행 종료'})[ide.state]||ide.state;
  $('mode-label').textContent=config().target==='arm'?'STM32 보드 실행':'Windows 프로그램 실행';
 }
 function lockUpdate(){o.refresh();control();}
 function renderDiagnostics(items){items=items.map(i=>({...i,file:projectFileName(o.getProject(),i.file)}));editor.diagnostics(items);$('build-errors').replaceChildren();for(const item of items){const button=document.createElement('button');button.className='build-error '+(item.severity||'error');button.textContent=`${item.file}:${item.line}:${item.column||1} · ${item.message}`;button.onclick=()=>select(item.file,item.line,item.column);$('build-errors').append(button);}}
 async function build(override,source=text(),{reveal=true}={}){if(!api)return report(new Error('실제 빌드는 Windows 데스크톱 앱에서 사용할 수 있습니다.'));if(busy())return;working=true;lockUpdate();$('build-output').textContent='';$('build-errors').replaceChildren();$('native-artifact-list').textContent='';$('native-artifacts').disabled=true;if(reveal)showMonitor('build');try{return await api.build(source,override||config());}catch(e){report(e);return null;}finally{working=false;lockUpdate();}}
 // Build the ARM firmware for the in-app emulator and return the ELF bytes (`source`: another STM32 board's view).
 async function buildElf(source){if(!api)throw new Error('ARM GCC 빌드는 Windows 데스크톱 앱에서 사용할 수 있습니다. 대신 파일 → 펌웨어 ELF 열기를 사용하세요.');const result=await build({target:'arm',configuration:$('native-config').value},source??text(),{reveal:false});if(!result)throw new Error('ARM GCC 빌드에 실패했습니다. 빌드 탭의 오류를 확인하세요.');return await api.elf();}
 async function command(action){
  if(!selected())return false;
  if(!api){report(new Error('실제 빌드와 디버그는 데스크톱 앱에서 사용할 수 있습니다.'));return true;}
  if(action==='start'&&busy()||action==='pause'&&(ide.state!=='running'||working)||['into','over','out'].includes(action)&&(ide.state!=='paused'||working))return true;
  if(action==='stop'){await guard(()=>api.stop());ide.state='idle';building=false;working=false;ide.lastStop=null;editor.updateDebug(points(),null);lockUpdate();return true;}
  if(working)return true;working=true;lockUpdate();
  try{
   if(action==='start'){ide.state='starting';showMonitor('debug');if((o.stm32Runs?.()||[]).length>1)append('native-output',`디버그는 편집 중인 ${o.stm32Runs()[0].name}에만 연결합니다. 다른 STM32 보드는 실행(${'Ctrl+F5'})으로 기록하세요.\n`);await api.debug({text:text(),config:{...config(),configuration:'Debug'},connection:ide.connection,entry:true,breakpoints:points()});}
   else if(action==='run'){
    if(ide.state==='paused')await api.action('continue');else if(ide.state==='running'){await api.stop();ide.state='idle';}
    else {ide.state='starting';showMonitor('native');const boards=o.stm32Runs?.()||[];
     // More STM32 boards: each is built from its own sources and written through its own ST-LINK, one after another.
     if(config().target==='arm'&&ide.connection.server==='openocd'&&boards.length>1)await api['run-boards']({boards:boards.map(b=>({name:b.name,text:b.text,serial:b.serial||(b.main?ide.connection.serial||'':'')})),config:config(),connection:ide.connection});
     else await api.run({text:text(),config:config(),connection:ide.connection});}
   }else await api.action(action);
  }catch(e){if(action==='start'||action==='run')ide.state='idle';report(e);}finally{working=false;lockUpdate();}return true;
 }
 // A project without its own setting builds Release; debugging always builds Debug (see 'start').
 function sync(){const value=o.getProject().ide?.native||{target:'simulator',configuration:'Release'};$('native-target').value=value.target;ide.selectBoard();$('native-config').value=value.configuration;syncLevels();control();ide.queueLanguage();void recheckTools();}
 // Results of the previous target's build (problems, ELF/map list, build folder) do not belong to the new one.
 function clearBuild(){$('build-errors').replaceChildren();$('native-artifact-list').textContent='';$('native-artifacts').disabled=true;$('build-output').textContent='';}
 Object.assign(ide,{api,setEngine,fspProject,emulator,selected,config,text,gcc,report,guard,lockUpdate,change,buildStatus,recheckTools});
 $('native-target').onchange=change;
 $('sim-engine').onchange=()=>{setEngine($('sim-engine').value);change();o.log($('sim-engine').value==='gcc'?'시뮬레이터는 ARM GCC로 빌드해 실행합니다(실물 보드와 같은 헤더·C 라이브러리).':'시뮬레이터는 내장 C 해석기로 실행합니다(지원하는 헤더와 함수만).');};
 setupBoards(ide);setupRunTargetMenu(ide);setupLanguage(ide);setupTools(ide);setupNativeDebug(ide);
 // Feature 54: the optimisation levels chosen in 편집 → 설정 → 빌드 수준 stay with the project's run target.
 function syncLevels(){for(const el of document.querySelectorAll('[data-build-level]')){el.value=buildLevelFlag(o.getProject(),el.dataset.buildLevel);el.disabled=busy();}}
 function change(){ide.pickBoard();const p=o.getProject(),levels=p.ide?.native?.optimization;p.ide??={breakpoints:[],watches:[]};p.ide.native={...config(),...(levels?{optimization:levels}:{})};o.saveLocal();editor.diagnostics([]);clearBuild();editor.updateDebug(points(),null);
  // clangd serves only the ARM and Windows targets; its markers belong to the previous target's flags.
  editor.clearLanguageDiagnostics();if(ide.language&&!gcc()){ide.language=false;ide.languageReady=false;$('language-toggle').textContent='clangd 꺼짐';void guard(()=>api['language-stop']());}
  buildStatus();$('new').disabled=$('open').disabled=$('workspace-open').disabled=false;o.refresh();ide.queueLanguage();void recheckTools();}
 function buildStatus(){$('build-status').textContent=gccSimulation()?'ARM GCC → 시뮬레이터 · 빌드 준비':emulator()?'ARM GCC → 에뮬레이터 · 빌드 준비':selected()?`${config().target==='arm'?'ARM GCC':'Windows GCC'} · 빌드 준비`:'시뮬레이터용 빌드';}
 async function recheckTools(){
  const was=ide.fspFallback;
  if(!api||!fspProject()||engine()!=='gcc'||$('native-target').value!=='simulator')ide.fspFallback=false;
  else{try{ide.fspFallback=await ide.fspToolsMissing();}catch{return ide.fspFallback;}}
  if(was!==ide.fspFallback){buildStatus();lockUpdate();}return ide.fspFallback;
 }$('native-config').onchange=change;
 // A level picked in the settings window: stored in the project (undoable); the next build uses it.
 document.addEventListener('change',e=>{const el=e.target;if(!(el instanceof HTMLSelectElement)||!el.dataset.buildLevel)return;if(busy()){syncLevels();return;}
  const p=o.getProject();o.checkpoint();p.ide??={breakpoints:[],watches:[]};p.ide.native=withBuildLevel(p.ide.native??config(),el.dataset.buildLevel,el.value);change();syncLevels();});
 document.addEventListener('focusin',e=>{if(e.target instanceof Element&&e.target.closest('#settings-dialog'))syncLevels();});
 $('run').addEventListener('click',e=>{if(selected()){e.preventDefault();e.stopImmediatePropagation();void command('run');}},true);
 if(api)api.onEvent(event=>{
  if(event.type==='build-output')append('build-output',event.text);
  if(event.type==='build-state'){
   building=event.state==='building';const tool='GCC';$('build-status').textContent=building?`${tool} 컴파일 중`:event.state==='succeeded'?`${tool} 빌드 성공`:`${tool} 빌드 실패`;
   if(event.state==='succeeded'){renderDiagnostics(event.result.diagnostics);$('native-artifact-list').textContent=event.result.artifacts.map(a=>a.name).join(' · ');$('native-artifacts').disabled=false;}
   if(event.state==='failed'){renderDiagnostics(event.diagnostics||[]);append('build-output','\n'+event.message+'\n');$('native-artifacts').disabled=true;}
   lockUpdate();
  }
  if(event.type==='debug-output'||event.type==='run-output'||event.type==='terminal-output')append('native-output',event.text);
  if(event.type==='debug-state'){ide.state=event.state==='exited'?'finishing':event.state;ide.lastStop=event;ide.frame=0;if(ide.state==='paused'){showMonitor('debug');if(event.frame?.line)select(projectFileName(o.getProject(),basename(event.frame.file||event.frame.fullname||'main.c')),Number(event.frame.line));}lockUpdate();void ide.debugView();}
  if(event.type==='breakpoints')ide.breakpointStates=event.points;
  if(event.type==='tools-install'){ide.progress[event.id]=event.phase==='download'?`받는 중 ${ide.MB(event.received)}${event.total?' / '+ide.MB(event.total):''}`:event.phase==='extract'?'압축 해제 중':event.phase==='verify'?`파일 검증 ${event.received}/${event.total}`:event.phase==='skipped'?'이미 설치됨':'설치 완료';ide.renderPlan();}
  if(event.type==='run-state'){ide.state=event.state;lockUpdate();
   // A running Windows program takes the input line; the terminal gets it back when the program ends.
   if($('native-target').value==='host')$('native-input-target').value=event.state==='running'?'program':'terminal';if(event.state==='exited'&&event.code!==undefined)append('native-output',`\n프로그램 종료 · 코드 ${event.code}\n`);}
  if(event.type==='terminal-state'){$('terminal-start').disabled=event.state==='running';$('terminal-close').disabled=event.state!=='running';$('terminal-status').textContent=event.state==='running'?`명령 프롬프트 실행 중 · ${event.cwd||'앱 기본 폴더'}`:'터미널 종료';$('terminal-status').title=event.cwd||'';}
  if(event.type==='diagnostics'&&ide.language&&gcc())editor.languageDiagnostics(event.file,event.items);
 });
 if(!api){for(const id of ['native-tools','native-target','language-toggle','terminal-start'])$(id).disabled=true;}
 return {selected,emulator,gccSimulation,ensureSimTools:()=>api?ide.ensureSimTools():Promise.resolve('interpreter'),recheckTools,buildElf,config,busy,boards:()=>ide.boards,paused:()=>selected()&&ide.state==='paused',controls:control,sync,build,command,debugView:ide.debugView,queueLanguage:ide.queueLanguage,async syncBreakpoints(){if(!['paused','running'].includes(ide.state))return;await guard(()=>api.breakpoints(points()));},reset(){ide.state='idle';ide.lastStop=null;ide.sequence++;editor.clearLanguageDiagnostics();clearBuild();sync();}};
}
