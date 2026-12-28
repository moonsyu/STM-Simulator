// Running and debugging: which boards run, starting and stopping a run, firmware builds for the emulator, step commands.
import {log,running,logUart,checkpoint,autosave,saveFolderNow,folderPending} from './app-core.js';
import {state} from './app-state.js';
import {refresh} from './app-view.js';
import {ui,uartLines} from './app-ui.js';
import {projectBoard} from './boards.js';
import {$} from './common.js';
import {FirmwareSession} from './firmware-session.js';
import {keyFor} from './keybindings.js';
import {compile} from './parser.js';
import {isCamera,applyCameraImage} from './part-media-ui.js';
import {esc} from './render.js';
import {SimulationSession} from './session.js';
import {stm32Boards,mainBoardName,createStm32Drivers,connectStm32Drivers,stm32View} from './stm32-boards.js';
import {PC,INTERNET} from './wireless.js';
// The other STM32 boards run with the main board by default. Choosing one board (or a circuit without the main board)
// runs only that board; the main board then runs an empty program so its pins stay inputs.
export const BOARD_ONLY_PROGRAM='void setup() {}\nvoid loop() { delay(1000); }';
export const runScope=()=>{const value=$('run-scope')?.value||'all';return value==='all'||value==='stm32'||state.project.components.some(p=>p.type==='devboard'&&p.id===value)?value:'all';};
export const boardOnlyRun=()=>state.project.components.some(p=>p.type==='devboard')&&(!!state.project.surfaces?.board?.hidden||!['all','stm32'].includes(runScope()));
// The build configuration and its optimisation level (feature 54) are part of what the cached ELF was built from.
export const firmwareKey=()=>JSON.stringify([state.project.code,state.project.firmware?.files,state.project.mcu,$('native-config')?.value,state.project.ide?.native?.optimization]);
// Other STM32 boards that run this time, and their ELFs for the emulator (built from each board's own view).
export const runStm32=()=>{const scope=runScope();return scope==='stm32'?[]:stm32Boards(state.project).filter(p=>scope==='all'||scope===p.id);};

export function recompute(){if(!state.runtime||!state.session)return;try{state.session.setPressed(state.pressed);state.result=state.session.viewResult;const warning=state.result.warnings.join('|');if(warning&&warning!==state.lastWarnings)state.result.warnings.forEach(w=>log(w,'error'));state.lastWarnings=warning;}catch(e){state.result=state.session.viewResult;state.status='error';log(e.message,'error');keepDataFlash();}}
export function updateRunScope(){
 const select=$('run-scope');if(!select)return;const boards=state.project.components.filter(p=>p.type==='devboard'),value=runScope();
 select.closest('label').hidden=!boards.length;
 select.innerHTML=`<option value="all">전체 보드</option><option value="stm32">${stm32Boards(state.project).length?esc(mainBoardName(state.project)):'STM32'}만</option>`+boards.map(p=>`<option value="${esc(p.id)}">${esc(p.name)}만</option>`).join('');select.value=value;select.disabled=running();
}
// Feature 39: what a run left in the RA data flash goes into the project (project.dataFlash), as a board keeps its data
// flash with the power off — so the next run finds it. Called where a session ends: stop, the board's RESET button
// (a new session of the same board), a run that stops on an error (at once, not at the next run), before a project
// replaces this one or the window closes. It is not an edit (no undo step, and undo keeps it: app-core.js editUndo);
// Stacks → g_flash0 → "데이터 플래시 지우기" erases it.
export function keepDataFlash(){
 const store=state.session?.dataFlash;if(!store?.changed)return;
 store.changed=false;const runs=store.encode();if(JSON.stringify(runs)===JSON.stringify(state.project.dataFlash??[]))return;
 if(runs.length)state.project.dataFlash=runs;else delete state.project.dataFlash;
 state.dirty=true;autosave();log(`데이터 플래시 내용(${store.used()}바이트)을 프로젝트에 저장했습니다. 다음 실행에도 남아 있습니다(지우려면 RA Configuration → Stacks → g_flash0의 "데이터 플래시 지우기").`);
}
export function initializeRuntime({debug=false,entry=false}={}){
 keepDataFlash();
 const scope=runScope(),boardOnly=boardOnlyRun(),emulate=!boardOnly&&!!state.ide?.emulator();
 if(emulate&&!state.firmware){state.status='error';state.runtime=null;state.session=null;log('펌웨어 ELF가 없습니다. 빌드하거나 파일 → 펌웨어 ELF 열기를 사용하세요.','error');return false;}
 const program=boardOnly?compile(BOARD_ONLY_PROGRAM):emulate?null:state.ide?.build({reveal:false});if(!boardOnly&&!emulate&&state.ide&&!program){state.status='error';state.runtime=null;state.session=null;log(`코드 검사에 실패해 실행하지 않았습니다: ${$('build-errors').textContent.trim()||'빌드 탭을 확인하세요.'} (편집기의 빨간 밑줄 위치)`,'error');return false;}
 try{state.simTime=0;state.pressed={};state.lastWarnings='';state.result=null;ui.monitor.clear();uartLines.clear();const options={debug:debug?{entry,breakpoints:state.ide?.breakpoints()||[]}:undefined,print:s=>log(s,'serial'),uart:logUart,
   // A low power mode entered or left (FPB-RA6E1, ra-lpm.js) is said in the 출력 log too, as a watchdog reset is.
   trace:event=>{ui.monitor.trace(event);if(event.protocol==='LPM')log(`[LPM] ${event.message}`);},channels:ui.monitor.channels(),
   // Program hints (e.g. ADC single conversion mode read again) go to the 출력 log as well as the protocol monitor.
   warn:message=>{log(message,'error');ui.monitor.trace({micros:state.session?.now??state.session?.runtime?.microTime??0,protocol:'경고',message});}};
  state.session=emulate?new FirmwareSession(state.project,{...options,elf:state.firmware.bytes}):new SimulationSession(boardOnly?{...state.project,code:BOARD_ONLY_PROGRAM,firmware:{mode:'sketch',files:[]}}:state.project,{...options,program});state.runtime=state.session.runtime;state.status='paused';state.pending=null;state.mode='select';// The start line comes before what the program prints in its first tick.
  log(boardOnly?'다른 보드만 실행합니다. STM32 코드는 실행하지 않습니다.':emulate?`${state.ide?.gccSimulation?.()?'시뮬레이터(ARM GCC 빌드)를 시작했습니다':'펌웨어 에뮬레이터를 시작했습니다'} · ${state.firmware.name} · ${projectBoard(state.project).mcu} (${projectBoard(state.project).core}) 명령어 실행`:state.project.firmware?.mode==='hal'?'HAL 프로그램을 시작했습니다.':state.project.firmware?.mode==='fsp'?'FSP 프로그램(hal_entry.c)을 내장 해석기로 시작했습니다.':'스케치를 시작했습니다.');
  state.overvoltageLogged=new Set();
  state.session.circuit.drivers=scope==='stm32'?[]:[...createStm32Drivers(state.project,{scope,emulate:!!state.ide?.emulator(),elfs:state.boardElfs,log:s=>log(s,'serial'),trace:event=>ui.monitor.trace(event)})];state.session.buses.boards=()=>state.session.circuit.drivers;connectStm32Drivers(state.session);state.result=state.session.tick(0);for(const p of state.project.components)if(isCamera(p))void applyCameraImage(p,state.session);ui.diagnostic('simulation.started',{debug,entry},true);state.ide?.debugView();return true;}
 catch(e){state.runtime=null;state.result=state.session?.viewResult??null;state.status='error';log(e.message,'error');keepDataFlash();return false;}
}
// Peers outside the circuit, for the serial monitor: a phone per Bluetooth module, the PC on the router.
export function outsideTargets(p){
 const bluetooth=p.components.filter(c=>c.type==='wireless'&&c.catalogVariant!=='esp01-wifi-8').map(c=>[c.id,c.name]),wifi=p.components.some(c=>c.type==='wireless'&&c.catalogVariant==='esp01-wifi-8');
 return bluetooth.map(([id,name])=>`<option value="outside:phone:${esc(id)}">스마트폰 → ${esc(name)}</option>`).join('')+(wifi?`<option value="outside:pc">공유기의 PC (${PC.ip}:${PC.port})</option><option value="outside:broker">인터넷 MQTT 브로커 (${INTERNET.broker.name})</option><option value="outside:web">인터넷 웹 서버 기록 (${INTERNET.web.name})</option>`:'');
}
export function resetBoard(id){const driver=state.session?.circuit?.drivers?.find(d=>d.part.id===id);if(!driver?.reset)return;try{driver.reset();log(`[${driver.part.name}] RESET · 프로그램을 처음부터 다시 실행합니다.`,'serial');}catch(e){state.status='error';log(e.message,'error');keepDataFlash();}refresh();}
export function recordSimulation(){if(state.result)ui.diagnostic('simulation.state',{status:state.status,simulationMs:state.simTime,pins:state.runtime?.gpio||{},parts:state.result.parts,fault:state.result.fault,warnings:state.result.warnings});}
export function resetRuntime(){
 if(!state.runtime||!state.session||!['running','paused'].includes(state.status))return false;
 const wasRunning=state.status==='running',debug=!!state.runtime.debug?.enabled||!!state.ide?.breakpoints().length;
 // An FSP run that went to the interpreter because ARM GCC / FSP were missing: once they are there, the restart builds
 // and runs the ARM GCC firmware instead (the tool check is asynchronous, so this restart is too).
 if(state.project.firmware?.mode==='fsp'&&state.ide?.gccSimulation?.(true)&&!boardOnlyRun()&&!(state.session instanceof FirmwareSession)&&state.ide.recheckTools){
  void state.ide.recheckTools().then(fallback=>{if(!state.runtime)return;if(fallback){restart(wasRunning,debug);return;}stop();void startRun({debug,entry:debug&&!wasRunning});});return true;
 }
 return restart(wasRunning,debug);
}
function restart(wasRunning,debug){
 recordSimulation();state.status='stopped';
 // End the previous run before compiling: manual builds remain blocked while running.
 const initialized=initializeRuntime({debug,entry:debug&&!wasRunning});
 if(initialized&&wasRunning)state.status=state.runtime.debug.paused?'paused':'running';
 refresh();return initialized;
}
export function stop(){recordSimulation();try{keepDataFlash();}catch(error){log('데이터 플래시 저장 실패: '+error.message,'error');}try{const before=JSON.stringify(state.project.components.map(p=>p.cardImage??null)),draft=structuredClone(state.project);state.session?.storage?.applyTo?.(draft);if(JSON.stringify(draft.components.map(p=>p.cardImage??null))!==before){checkpoint();state.project.components.forEach((p,i)=>{if(draft.components[i]?.cardImage!==undefined)p.cardImage=draft.components[i].cardImage;});autosave();log('SD 카드에 기록된 파일을 프로젝트에 저장했습니다.');}}catch(error){log('SD 카드 저장 실패: '+error.message,'error');}state.status='stopped';state.runtime=null;state.result=null;state.pressed={};state.pending=null;$('preview-layer').innerHTML='';log('시뮬레이션을 정지했습니다.');refresh();state.ide?.debugView();}
// The emulator target needs a built (or opened) ELF before the session can start.
export function cancelStart(){state.starting=false;state.startToken++;window.nativeIde?.stop?.().catch(()=>{});log('펌웨어 빌드를 취소했습니다.');refresh();}
export async function startRun(options){
 // A project in a folder (feature 68): what waits to be written goes to the folder as the run starts.
 if(folderPending())saveFolderNow();
 if(state.starting)return false;
 // The simulator builds with ARM GCC like the real board: missing tools are installed first (or the run falls back to
 // the built-in interpreter, or is cancelled).
 // gccSimulation(true): an FSP project that fell back to the interpreter on an earlier run checks the tools again.
 if(state.ide?.gccSimulation?.(true)&&!running()){state.starting=true;refresh();let tools;try{tools=await state.ide.ensureSimTools();}catch(error){log(error.message,'error');tools='cancel';}finally{state.starting=false;refresh();}if(tools==='cancel')return false;}
 if(state.ide?.emulator()&&(!boardOnlyRun()||runStm32().length)){const token=++state.startToken;state.starting=true;refresh();try{if(!boardOnlyRun())await ensureFirmware();await ensureBoardFirmware();}catch(error){if(token===state.startToken){log(error.message,'error');ui.feedback.show('펌웨어를 준비하지 못했습니다. 빌드 탭의 오류를 확인하거나 ELF 파일을 여세요.','firmware');}return false;}finally{
  // The run button reads state.starting ("■ 빌드 취소"), so it is redrawn when the build ends either way: a failed build
  // once left the button on "빌드 취소", and pressing it started a new build.
  if(token===state.startToken){state.starting=false;refresh();}}if(token!==state.startToken)return false;}
 if(running())return false;const ok=initializeRuntime(options);if(ok)state.status=state.runtime.debug.paused?'paused':'running';refresh();if(ok)state.ide?.debugView();return ok;
}
export async function ensureFirmware(force=false){
 if(!force&&state.firmware&&(state.firmware.source==='file'||state.firmware.key===firmwareKey()))return state.firmware;
 log('ARM GCC로 펌웨어를 빌드합니다…');
 const bytes=await state.ide.buildElf();state.firmware={bytes,name:'firmware.elf',key:firmwareKey(),source:'build'};ui.feedback.clear('firmware');
 log(`펌웨어 ELF 준비 완료 · ${(bytes.length/1024).toFixed(1)} KB`);return state.firmware;
}
export async function ensureBoardFirmware(){
 for(const p of runStm32()){
  const text=JSON.stringify(stm32View(state.project,p.id)),key=JSON.stringify([text,$('native-config')?.value]);if(state.boardElfs[p.id]&&state.boardElfKeys[p.id]===key)continue;
  log(`[${p.name}] ARM GCC로 펌웨어를 빌드합니다…`);state.boardElfs[p.id]=await state.ide.buildElf(text);state.boardElfKeys[p.id]=key;log(`[${p.name}] 펌웨어 ELF 준비 완료 · ${(state.boardElfs[p.id].length/1024).toFixed(1)} KB`);
 }
}
export async function openElf(){
 try{if(!window.desktop?.openElf)throw new Error('ELF 열기는 데스크톱 앱에서 사용할 수 있습니다.');const opened=await window.desktop.openElf();if(!opened)return;
  if(running())stop();state.firmware={bytes:opened.bytes,name:opened.name,key:null,source:'file'};
  const select=$('native-target');if(select&&select.value!=='emulator'){select.value='emulator';select.dispatchEvent(new Event('change'));}
  log(`펌웨어 ELF를 열었습니다 · ${opened.name} · ${(opened.bytes.length/1024).toFixed(1)} KB. ${keyFor('run.run')||'실행 버튼'}으로 에뮬레이터에서 실행합니다.`);
 }catch(error){log(error.message,'error');}
}
export function debugCommand(command){
 ui.diagnostic('debug.command',{command,status:state.status,location:state.runtime?.location??null});
 if(command==='stop'){if(running())stop();return;}
 if(command==='start'){if(running())return;void startRun({debug:true,entry:true});return;}
 if(!state.runtime)return;
 if(command==='pause'){if(state.status==='running'){state.runtime.debug.enabled=true;state.runtime.debug.mode='into';}return;}
 if(!state.runtime.debug.paused)return;if(command==='out'&&state.runtime.depth<=1)return;
 state.runtime.resume(command);state.simTime=state.runtime.microTime/1000;state.status='running';state.ide?.debugView();refresh();
}
// Keyboard/menu entry points: run (Ctrl+F5), start debugging (F10), stop (Ctrl+F2) and the step commands.
export function runCommand(kind){
 // Paused in the simulator, emulator or a GDB session: Ctrl+F5 and F10 both continue.
 if(state.runtime?.debug.paused||state.ide?.nativePaused?.()){$('run').click();return;}
 if(running()||state.starting)return;
 if(kind==='debug'){state.ide?.debug('start');return;}
 $('run').click();
}
export function shellDebugCommand(command){
 if(command==='stop'&&state.starting){cancelStart();return;}
 if(state.ide?.debug)state.ide.debug(command);else debugCommand(command);
}
