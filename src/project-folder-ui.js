// Feature 68: every project lives in a folder (as an IntelliJ project does).
//   The start screen: the projects opened lately (name, board, when, where), "프로젝트 만들기" and "프로젝트 열기".
//   A project that is open is written to its folder a moment after each change (app-core.js `scheduleFolderSave`), and
//   when the window gets the focus back the folder is looked at: files another program changed are read again — or,
//   when the app has changes of its own that are not written yet, the user picks which side stays.
//   A circuit file (.stm32lab) is taken in as a new project folder; the work an older version kept only in the app's own
//   store is offered once on the start screen.
// All of this is on when the desktop app says so (`window.desktop.startScreen`): not in a browser, and not in a test
// profile unless the test asks for it.
import {$,esc} from './common.js';
import {getBoard} from './boards.js';

const LEGACY='stm32lab.legacyDraft.v1',MODE='stm32lab.folderMode.v1',DRAFT='stm32lab.project.v2';
const DAY=86400000;
/** When a project was last open, as the list says it: 오늘, 어제, 3일 전, 2개월 전 … */
export function agoText(then,now=Date.now()){
 if(!Number.isFinite(then)||then<=0)return '';
 const start=t=>{const d=new Date(t);d.setHours(0,0,0,0);return d.getTime();},days=Math.round((start(now)-start(then))/DAY);
 if(days<=0)return '오늘';if(days===1)return '어제';if(days<30)return `${days}일 전`;if(days<365)return `${Math.floor(days/30)}개월 전`;return `${Math.floor(days/365)}년 전`;
}
/** A project name a folder can have: what the file system refuses is taken out. */
export function folderName(name){
 const clean=String(name??'').replace(/[^\w가-힣 .-]/g,' ').replace(/\s+/g,' ').trim().replace(/^[ .-]+|[ .]+$/g,'').slice(0,60);
 return /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i.test(clean)?'':clean;
}

/** A circuit file's name without its ending, as a second choice for the folder's name. */
export function fileStem(name){return String(name??'').replace(/\.(stm32lab|json)$/i,'');}

export function setupProjectFolders({state,openProjectData,isRunning,log,saveFolderNow,folderPending,circuitData=d=>d}){
 const desktop=window.desktop,on=!!desktop?.startScreen;
 const api={on,show(){},adopt:async()=>{},check:async()=>{}};
 if(!on)return api;
 // The work of a version without project folders: kept aside before this version's own drafts replace it.
 try{if(!localStorage.getItem(MODE)){const old=localStorage.getItem(DRAFT);if(old)localStorage.setItem(LEGACY,old);localStorage.setItem(MODE,'1');}}catch{/* no store: nothing to keep */}

 document.body.insertAdjacentHTML('beforeend',`<div id="start-screen" class="start-screen" role="dialog" aria-modal="true" aria-labelledby="start-title" hidden><div class="start-panel">
  <section class="start-main">
   <section id="start-legacy" class="start-legacy" hidden></section>
   <h2>최근 프로젝트<small id="start-count"></small></h2>
   <ul id="start-recent" class="start-recent" aria-label="최근 프로젝트"></ul>
   <p id="start-empty" class="start-empty" hidden><strong>아직 연 프로젝트가 없습니다.</strong>프로젝트를 만들거나, 프로젝트 폴더를 열어 시작하세요.</p>
  </section>
  <aside class="start-side">
   <header><h1 id="start-title">STM Simulator</h1><p>프로젝트는 폴더에 저장되고, 고친 내용은 그 폴더에 바로 반영됩니다.</p></header>
   <div class="start-actions"><button type="button" id="start-create" class="run-button">프로젝트 만들기</button><button type="button" id="start-open">프로젝트 열기</button><button type="button" id="start-import" class="start-link">회로 파일(.stm32lab)에서 가져오기</button></div>
   <p id="start-error" class="form-error" role="alert"></p>
  </aside>
 </div></div>
 <dialog id="folder-conflict-dialog" aria-labelledby="folder-conflict-title"><form method="dialog" class="ide-form"><h2 id="folder-conflict-title">폴더의 파일이 앱 밖에서 바뀌었습니다</h2><p id="folder-conflict-files"></p><p class="form-hint">앱에도 아직 폴더에 쓰지 않은 변경이 있습니다. 어느 쪽을 남길지 고르세요.</p><div class="dialog-actions"><button type="button" id="folder-conflict-disk">폴더의 내용 불러오기</button><button type="button" id="folder-conflict-mine" class="run-button">내 내용으로 덮어쓰기</button></div></form></dialog>`);
 const screen=$('start-screen'),error=text=>{$('start-error').textContent=text||'';};
 // While the start screen is up the workbench behind it takes no keys and no focus.
 const shield=event=>{if(screen.hidden||event.target.closest?.('#start-screen, dialog[open]'))return;event.stopPropagation();event.preventDefault();};
 const behind=()=>[...document.body.children].filter(el=>el!==screen&&el.tagName!=='DIALOG'&&el.tagName!=='SCRIPT');
 const hide=()=>{if(screen.hidden)return;screen.hidden=true;desktop.startWindow?.(false)?.catch?.(()=>{});for(const el of behind())el.inert=false;document.removeEventListener('keydown',shield,true);};
 const opened=(data,directory)=>{openProjectData(JSON.parse(data),{preserveWorkspace:true});state.ide.setFolder(directory);hide();};
 const boardName=id=>getBoard(id)?.name??'';

 async function drawRecent(){
  let list=[];try{list=await desktop.recentProjects();}catch(e){error(e.message);}
  $('start-empty').hidden=list.length>0;$('start-count').textContent=list.length?`${list.length}개`:'';
  // The square with the name's first letter is drawn by the style sheet from data-initial: it is no part of the row's text.
  $('start-recent').innerHTML=list.map((r,i)=>`<li class="${r.exists?'':'missing'}"><button type="button" class="start-project" data-initial="${esc([...String(r.name).trim()][0]?.toUpperCase()??'')}" data-start-project="${i}" ${r.exists?'':'disabled'}><strong>${esc(r.name)}</strong><small>${esc([boardName(r.board),r.exists?agoText(r.openedAt):'폴더를 찾을 수 없음'].filter(Boolean).join(' · '))}</small><span class="start-path">${esc(r.directory)}</span></button><button type="button" class="start-forget" data-start-forget="${i}" title="목록에서 지우기 (폴더는 그대로 둡니다)" aria-label="${esc(r.name)} 목록에서 지우기">×</button></li>`).join('');
  $('start-recent').querySelectorAll('[data-start-project]').forEach(el=>el.onclick=async()=>{error('');el.disabled=true;try{const r=list[Number(el.dataset.startProject)],o=await desktop.openRecentProject(r.directory);opened(o.text,o.directory);}catch(e){error(e.message);drawRecent();}});
  $('start-recent').querySelectorAll('[data-start-forget]').forEach(el=>el.onclick=async()=>{error('');try{await desktop.forgetProject(list[Number(el.dataset.startForget)].directory);}catch(e){error(e.message);}drawRecent();});
 }
 // The work an older version kept without a folder: saved as a project, or thrown away (asked twice).
 function drawLegacy(){
  let old=null;try{old=JSON.parse(localStorage.getItem(LEGACY)||'null');}catch{old=null;}
  const box=$('start-legacy');box.hidden=!old;if(!old)return;
  box.innerHTML=`<div><strong>이전 버전에서 작업하던 회로</strong><small>${esc(String(old.name??'이름 없는 회로'))} · 이 PC의 앱 안에만 저장되어 있습니다.</small></div><button type="button" id="start-legacy-save" class="run-button">프로젝트로 저장</button><button type="button" id="start-legacy-drop">지우기</button>`;
  $('start-legacy-save').onclick=async()=>{error('');try{await api.adopt(old);localStorage.removeItem(LEGACY);}catch(e){error(e.message);}};
  $('start-legacy-drop').onclick=e=>{if(e.target.dataset.sure){localStorage.removeItem(LEGACY);drawLegacy();}else{e.target.dataset.sure='1';e.target.textContent='정말 지울까요? 다시 누르면 삭제';}};
 }
 api.show=()=>{error('');screen.hidden=false;desktop.startWindow?.(true)?.catch?.(()=>{});for(const el of behind())el.inert=true;document.addEventListener('keydown',shield,true);drawLegacy();drawRecent().then(()=>$('start-create').focus());};
 api.hide=hide;
 /** A project that has no folder yet (a circuit file, the older version's draft) becomes a new project folder. */
 // The folder's name: the circuit's own name, then the file's name, then the first free projectN.
 const make=async(data,file)=>{
  const d=await desktop.projectDefaults(),text=JSON.stringify(data),names=[...new Set([folderName(data?.name),folderName(fileStem(file)),d.name].filter(Boolean))];
  for(const name of names){
   try{return {text,directory:await desktop.createWorkspace({name,text,parent:d.parent})};}
   catch(e){if(!/이미 있습니다/.test(e.message)||name===d.name)throw e;}
  }
  throw new Error('프로젝트 폴더를 만들지 못했습니다.');
 };
 api.adopt=async data=>{
  const made=await make(data);
  opened(made.text,made.directory);log(`프로젝트 폴더를 만들었습니다: ${made.directory}`);
 };
 /** Several circuit files at once: each becomes a project folder, the last one made is opened; what failed is named. */
 api.adoptFiles=async files=>{
  const failed=[];let last=null,count=0;
  for(const file of files){
   try{if(file.error)throw new Error(file.error);last=await make(circuitData(JSON.parse(file.text)),file.name);count++;log(`프로젝트 폴더를 만들었습니다: ${last.directory}`);}
   catch(e){failed.push(`${file.name} (${e.message})`);}
  }
  if(last)opened(last.text,last.directory);
  if(count>1)log(`회로 파일 ${count}개를 프로젝트로 가져왔습니다. 마지막 것을 열었습니다.`);
  if(failed.length){const message='가져오지 못한 파일: '+failed.join(', ');if(last)log(message,'error');else throw new Error(message);}
 };
 $('start-create').onclick=()=>{error('');state.ide.openProjectDialog();};
 $('start-open').onclick=async()=>{error('');try{const o=await desktop.openWorkspace();if(o)opened(o.text,o.directory);}catch(e){error(e.message);}};
 $('start-import').onclick=async()=>{error('');try{const files=await desktop.openMany();if(files)await api.adoptFiles(files);}catch(e){error(/^가져오지 못한 파일/.test(e.message)?e.message:'회로 파일을 가져오지 못했습니다: '+e.message);}};

 // ---- the folder and the app: what another program changed is read again when the window comes back.
 // Two checks can run at once: the one of the window that is back and the one after a write that failed on the same
 // change. `settled` counts the picks, so a check that ends after the user has picked does not ask again.
 let checking=false,settled=0,retried=false;
 const reload=async changed=>{const o=await desktop.reloadWorkspace();if(!o)return;openProjectData(JSON.parse(o.text),{preserveWorkspace:true,keepFolder:true});log(`폴더의 파일이 앱 밖에서 바뀌어 다시 읽었습니다: ${changed.join(', ')}`);};
 const conflict=changed=>{
  state.folderConflict=true;$('folder-conflict-files').textContent=changed.join(', ');
  const done=()=>{settled++;state.folderConflict=false;$('folder-conflict-dialog').close();};
  $('folder-conflict-disk').onclick=async()=>{try{done();await reload(changed);}catch(e){log('폴더를 다시 읽지 못했습니다: '+e.message,'error');}};
  $('folder-conflict-mine').onclick=async()=>{try{await desktop.overwriteWorkspace(JSON.stringify(state.project,null,2));done();state.dirty=false;log('앱의 내용으로 폴더의 파일을 덮어썼습니다.');await saveFolderNow();}catch(e){done();log('폴더에 쓰지 못했습니다: '+e.message,'error');}};
  if(!$('folder-conflict-dialog').open)$('folder-conflict-dialog').showModal();
 };
 api.check=async()=>{
  if(checking||!state.ide?.hasFolder()||isRunning()||state.folderConflict||!screen.hidden)return;
  checking=true;const turn=settled;
  try{const changed=await desktop.checkWorkspace();if(!changed.length||turn!==settled)return;if(state.dirty||folderPending())conflict(changed);else await reload(changed);}
  catch(e){log('폴더를 확인하지 못했습니다: '+e.message,'error');}
  finally{checking=false;}
 };
 state.onFolderConflict=()=>{
  const turn=settled;
  desktop.checkWorkspace().then(async changed=>{
   // Settled meanwhile, or nothing is different any more: the write that failed is done again (once) instead of asking.
   if(turn!==settled||!changed.length&&!retried){retried=true;if(await saveFolderNow())retried=false;return;}
   retried=false;conflict(changed.length?changed:['프로젝트 파일']);
  }).catch(()=>conflict(['프로젝트 파일']));
 };
 window.addEventListener('focus',()=>api.check());
 // Leaving the window writes what waits, so another program sees the latest files.
 window.addEventListener('blur',()=>{if(folderPending())saveFolderNow();});
 return api;
}
