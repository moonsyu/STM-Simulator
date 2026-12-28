// The tools of the real-board side: their paths, what is missing, and installing it. Puts on ide:
// ensureSimTools, fspToolsMissing, and MB, progress and renderPlan for the install events.
import {$} from '../common.js';
import {TOOL_LABELS} from './chrome.js';

export function setupTools(ide){
 const {o,api}=ide;
 // fspFallback from the tools installed now: after the tools are installed or their settings saved, when the project or
 // the target changes, and before a run, a 20 ms step or a restart (app-run.js, app.js), so none of them keeps using the
 // interpreter once ARM GCC and FSP are there. The labels follow.
 // The simulator build of an FSP project needs the compiler and FSP only: ARM GDB (in the install plan's ARM GCC item) is
 // for real-board debugging, so a PC with GCC and FSP but no GDB found still builds.
 async function fspToolsMissing(){const tools=await api.settings();return !tools.armGcc||!tools.fsp;}
 $('native-artifacts').onclick=()=>ide.guard(()=>api.artifacts());
 async function openTools(install=false){const tools=await api.settings();for(const key of Object.keys(TOOL_LABELS))$('tool-'+key).value=tools[key]||'';$('native-tools-error').textContent='';if(!installing)$('native-install').hidden=true;$('native-tools-dialog').showModal();if(install)await showInstall();}
 $('native-tools').onclick=()=>ide.guard(()=>openTools());
 // 필요한 도구 설치: lists what is missing with download sizes first, downloads only after 설치 시작.
 const MB=n=>(n/1048576).toFixed(n<10485760?1:0)+' MB';
 let plan=[],installing=false;const progress={};
 const renderPlan=()=>{const html=plan.map(i=>`<li data-install="${i.id}"><span>${i.label}</span><small>${progress[i.id]||'약 '+MB(i.bytes)+' · '+i.source}</small></li>`).join('');$('native-install-plan').innerHTML=html;$('sim-tools-plan').innerHTML=html;};
 // Before a simulator run with ARM GCC: the compiler and the board's STM32Cube SDK must be installed. Missing ones are
 // offered for installation (the run goes on afterwards), or the run uses the built-in interpreter from now on.
 // Resolves 'ready', 'interpreter' or 'cancel'.
 async function ensureSimTools(){
  const family=o.getProject().mcu?.family,sdk=ide.fspProject()?'fsp':family==='STM32F103RB'?'cubeF1':'cube',need=(await api['install-plan']()).filter(i=>i.id==='gcc'||i.id===sdk);
  // An FSP project without the tools runs on the interpreter this time, with a note; the engine setting stays, so the
  // run after installing them is the ARM GCC build again.
  if(ide.fspProject()){const was=ide.fspFallback;ide.fspFallback=await fspToolsMissing();if(was!==ide.fspFallback){ide.buildStatus();ide.lockUpdate();}if(ide.fspFallback){o.log('ARM GCC와 Renesas FSP가 설치되어 있지 않아 FPB-RA6E1 프로젝트를 내장 해석기로 실행합니다(지원하는 FSP API만). 개발 도구에서 설치하면 ARM GCC 빌드로 실행합니다.','warning');}return ide.fspFallback?'interpreter':'ready';}
  if(!need.length)return 'ready';
  plan=need;for(const key of Object.keys(progress))delete progress[key];renderPlan();
  const dialog=$('sim-tools-dialog'),buttons=['sim-tools-install','sim-tools-interpreter'].map($);
  $('sim-tools-status').textContent=`${need.length}개 · 약 ${MB(need.reduce((n,i)=>n+i.bytes,0))}를 내려받습니다.`;buttons.forEach(b=>b.disabled=false);$('sim-tools-cancel').textContent='취소';
  return new Promise(resolve=>{
   const finish=value=>{dialog.close();resolve(value);};
   $('sim-tools-install').onclick=()=>ide.guard(async()=>{installing=true;buttons.forEach(b=>b.disabled=true);$('sim-tools-cancel').textContent='설치 중지';$('sim-tools-status').textContent='설치 중입니다. 끝나면 바로 실행합니다.';
    try{await api['install-tools'](need.map(i=>i.id));o.log(sdk==='fsp'?'시뮬레이터용 ARM GCC와 Renesas FSP를 설치했습니다.':'시뮬레이터용 ARM GCC와 STM32Cube SDK를 설치했습니다.');finish('ready');}
    catch(error){buttons.forEach(b=>b.disabled=false);$('sim-tools-status').textContent='설치하지 못했습니다: '+error.message;}finally{installing=false;$('sim-tools-cancel').textContent='취소';}});
   $('sim-tools-interpreter').onclick=()=>{ide.setEngine('interpreter');ide.change();o.log('시뮬레이터는 내장 C 해석기로 실행합니다. 실행 및 디버그의 시뮬레이터 실행 방식에서 ARM GCC 빌드로 다시 바꿀 수 있습니다.');finish('interpreter');};
   $('sim-tools-cancel').onclick=()=>{if(installing)void ide.guard(()=>api['install-cancel']());else finish('cancel');};
   dialog.oncancel=e=>{e.preventDefault();if(!installing)finish('cancel');};
   dialog.showModal();$('sim-tools-install').focus();
  });
 }
 async function showInstall(){
  plan=await api['install-plan']();for(const key of Object.keys(progress))delete progress[key];
  $('native-install').hidden=false;$('native-install-cancel').textContent='닫기';$('native-install-start').hidden=!plan.length;$('native-install-start').disabled=false;renderPlan();
  $('native-install-status').textContent=plan.length?`${plan.length}개 · 약 ${MB(plan.reduce((n,i)=>n+i.bytes,0))}를 내려받습니다.`:'필요한 도구가 모두 설치되어 있습니다.';
 }
 $('native-tools-install').onclick=()=>ide.guard(showInstall);
 $('native-install-cancel').onclick=()=>{if(installing)void ide.guard(()=>api['install-cancel']());else $('native-install').hidden=true;};
 $('native-install-start').onclick=()=>ide.guard(async()=>{
  installing=true;$('native-install-start').disabled=true;$('native-install-cancel').textContent='설치 중지';$('native-install-status').textContent='설치 중입니다. 창을 닫아도 계속됩니다.';
  try{
   const tools=await api['install-tools'](plan.map(i=>i.id));
   for(const key of Object.keys(TOOL_LABELS))$('tool-'+key).value=tools[key]||'';
   await api.configure(toolValues());await ide.recheckTools();$('native-install-start').hidden=true;$('native-install-status').textContent='설치를 마치고 도구 경로를 저장했습니다.';
  }catch(error){$('native-install-start').disabled=false;$('native-install-status').textContent='설치하지 못했습니다: '+error.message;}
  finally{installing=false;$('native-install-cancel').textContent='닫기';}
 });
 // At start-up (after installing or updating the EXE), say once per start which real-board tools are missing.
 const NOTICE_KEY='stm32lab.toolsNotice.v1';
 async function startupCheck(){
  let choice='';try{choice=localStorage.getItem(NOTICE_KEY)||'';}catch{}
  if(choice==='never'||document.getElementById('tools-notice'))return;
  // STM32CubeF1 matters only once an F103RB project is open, Renesas FSP once an RA project is.
  let family='';try{family=JSON.parse(ide.text()).mcu?.family||'';}catch{}
  const ra=family==='R7FA6E10F',missing=(await api['install-plan']()).filter(i=>i.id!=='clangd'&&(i.id!=='cubeF1'||family==='STM32F103RB')&&(i.id!=='fsp'||ra)&&!(ra&&['cube','cubeF1','openocd'].includes(i.id)));if(!missing.length)return;
  const box=document.createElement('section');box.id='tools-notice';box.setAttribute('role','status');
  box.innerHTML=`<p><strong>실물 보드 빌드에 필요한 도구가 없습니다.</strong><span>${missing.map(i=>i.label.split(' · ')[0]).join(', ')} · 회로 시뮬레이터는 도구 없이 사용할 수 있습니다.</span></p><div><button type="button" class="run-button" data-notice="install">설치</button><button type="button" data-notice="later">나중에</button><button type="button" data-notice="never">다시 묻지 않기</button></div>`;
  box.onclick=e=>{const action=e.target.closest('[data-notice]')?.dataset.notice;if(!action)return;box.remove();if(action==='never')try{localStorage.setItem(NOTICE_KEY,'never');}catch{}if(action==='install')void ide.guard(()=>openTools(true));};
  document.body.append(box);
 }
 if(api)setTimeout(()=>void startupCheck().catch(()=>{}),3000);
 $('native-tools-cancel').onclick=()=>$('native-tools-dialog').close();
 for(const button of document.querySelectorAll('[data-tool-pick]'))button.onclick=()=>ide.guard(async()=>{const value=await api['choose-tool'](button.dataset.toolPick);if(value)$('tool-'+button.dataset.toolPick).value=value;});
 const toolValues=()=>Object.fromEntries(Object.keys(TOOL_LABELS).map(key=>[key,$('tool-'+key).value.trim()]));
 $('native-tools-form').onsubmit=async e=>{e.preventDefault();try{await api.configure(toolValues());$('native-tools-dialog').close();ide.queueLanguage();await ide.recheckTools();}catch(error){$('native-tools-error').textContent=error.message;}};
 $('native-tools-detect').onclick=()=>ide.guard(async()=>{const tools=await api.detect();for(const key of Object.keys(TOOL_LABELS))if(!$('tool-'+key).value)$('tool-'+key).value=tools[key]||'';});
 $('native-tools-probe').onclick=async()=>{try{await api.configure(toolValues());void ide.recheckTools();$('native-tools-probe').disabled=true;const result=await api.probe();for(const key of Object.keys(TOOL_LABELS))$('tool-result-'+key).textContent=(result[key].ok?'확인됨 · ':'확인 필요 · ')+result[key].message;}catch(e){$('native-tools-error').textContent=e.message;}finally{$('native-tools-probe').disabled=false;}};
 Object.assign(ide,{fspToolsMissing,MB,progress,renderPlan,ensureSimTools});
}
