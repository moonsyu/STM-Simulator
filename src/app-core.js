// Actions every part of the app uses: the log, autosave and undo checkpoints, the editing mode, panel tabs.
import {pinSearch} from './app-canvas.js';
import {syncEditor} from './app-editor.js';
import {state} from './app-state.js';
import {refresh} from './app-view.js';
import {ui,uartLines} from './app-ui.js';
import {$} from './common.js';
import {keepBoardDataFlash} from './ra-data-flash.js';
import {uartLineText} from './uart-text.js';

export function uid(prefix){return prefix+crypto.randomUUID().replaceAll('-','').slice(0,12);}
export function running(){return state.status==='running'||state.status==='paused'||!!state.ide?.nativeBusy();}
export function log(message,type='info'){
 ui.diagnostic('console',{type,message:String(message).slice(0,8000),simulationMs:state.simTime,status:state.status});
 const div=document.createElement('div');div.className=`log-line ${type}`;
 const span=document.createElement('span');span.className='stamp';span.textContent=(state.simTime/1000).toFixed(3)+' s';div.append(span,document.createTextNode(message));
 $('console-output').append(div);while($('console-output').children.length>150)$('console-output').firstChild.remove();$('console-output').scrollTop=$('console-output').scrollHeight;
 return div;
}
export function logUart(event){
 ui.diagnostic('uart',{instance:event.instance,direction:event.direction,bytes:Array.from(event.bytes).slice(0,512),micros:event.micros});
 const key=event.instance+' '+event.direction;
 for(const byte of event.bytes){if(byte===13)continue;if(byte===10){uartLines.delete(key);continue;}
  let row=uartLines.get(key);if(!row?.node.isConnected||row.bytes.length>=512){row={node:log('['+key+'] ','serial'),text:'',bytes:[]};row.node.querySelector('.stamp').textContent=(event.micros/1e6).toFixed(3)+' s';uartLines.set(key,row);}
  // UTF-8 text (a Korean printf) is shown as text; other bytes as \\xNN (uart-text.js).
  row.bytes.push(byte);row.text=uartLineText(row.bytes);row.node.lastChild.textContent='['+key+'] '+row.text;
 }
 $('console-output').scrollTop=$('console-output').scrollHeight;
}
export function setSaveState(text,state){$('save-state').textContent=text;$('save-state').dataset.state=state;}
export function flushAutosave(){clearTimeout(state.saveTimer);state.saveTimer=null;localStorage.setItem('stm32lab.project.v2',JSON.stringify(state.project));const foldered=state.ide?.hasFolder?.();if($('save-state').dataset.state==='error-file'){if(!foldered)setSaveState('파일 저장 실패','error-file');}else if(!foldered)setSaveState('자동 저장됨','saved');ui.feedback.clear('autosave');ui.diagnostic('project.saved',{status:state.status},true);}
// Feature 68: a project in a folder is written there a second after the last change (and when the window is left, a
// run starts or the app closes). One write at a time; a change during a write is written right after it. A file that
// another program changed stops the writes until the user has picked a side (project-folder-ui.js).
let folderTimer=null,folderBusy=false,folderAgain=false,fileSaves=0;
// 파일 저장(Ctrl+S)이 프로젝트 폴더에 방금 썼다: 타이핑이 예약해 둔 폴더 저장은 같은 내용이라 취소하고, 이미 쓰는 중인
// 폴더 저장이 뒤늦게 끝나도 "파일 저장됨" 표시를 바꾸지 않는다.
export function fileSavedToFolder(){clearTimeout(folderTimer);folderTimer=null;fileSaves++;}
export const folderPending=()=>folderTimer!==null||folderBusy;
export function scheduleFolderSave(delay=1000){if(!state.ide?.hasFolder?.())return;clearTimeout(folderTimer);folderTimer=setTimeout(()=>{folderTimer=null;saveFolderNow();},delay);}
export async function saveFolderNow(){
 clearTimeout(folderTimer);folderTimer=null;if(!state.ide?.hasFolder?.()||state.folderConflict)return false;
 if(folderBusy){folderAgain=true;return false;}
 folderBusy=true;const project=state.project,data=JSON.stringify(project,null,2),saves=fileSaves;
 try{await state.ide.saveWorkspace(data);if(state.project===project&&JSON.stringify(state.project,null,2)===data)state.dirty=false;if(folderTimer===null&&!folderAgain&&saves===fileSaves)setSaveState('폴더에 저장됨','saved');ui.feedback.clear('save');return true;}
 catch(error){setSaveState('폴더 저장 실패','error-file');if(/앱 밖에서 변경/.test(error.message))state.onFolderConflict?.(error.message);else{log('폴더 저장 실패: '+error.message,'error');ui.feedback.show('프로젝트 폴더에 저장하지 못했습니다. 폴더와 쓰기 권한을 확인하세요.','save');}return false;}
 finally{folderBusy=false;if(folderAgain){folderAgain=false;saveFolderNow();}}
}
export function autosave(){scheduleFolderSave();clearTimeout(state.saveTimer);if($('save-state').dataset.state!=='error-file')setSaveState('저장 중…','saving');state.saveTimer=setTimeout(()=>{try{flushAutosave();}catch(error){setSaveState('자동 저장 실패',$('save-state').dataset.state==='error-file'?'error-file':'error');log('자동 저장 실패: '+error.message,'error');ui.feedback.show('자동 저장에 실패했습니다. 파일 저장으로 작업을 보관해 주세요.','autosave');}},200);}
// An undo step is the project as JSON; one that changes the RA data flash contents itself (`dataFlash`: clearing them,
// an FSP example) is marked, so only its undo / redo moves the contents (ra-data-flash.js keepBoardDataFlash).
const FLASH_STEP='\u0000dataFlash\u0000';
export function checkpoint({dataFlash=false}={}){state.undoStack.push((dataFlash?FLASH_STEP:'')+JSON.stringify(state.project));if(state.undoStack.length>80)state.undoStack.shift();state.redoStack=[];state.dirty=true;}
export function changed(){autosave();refresh();}
export function setMode(m){if(running()){log('편집하려면 시뮬레이션을 먼저 정지하세요.');return;}state.mode=m;state.pending=null;state.selection=null;$('preview-layer').innerHTML='';refresh();}
// The shell owns where each view lives: code in the editor group, the inspector in the
// secondary side bar, settings and device Docs in the primary side bar.
export function tab(name){if(name==='code')ui.layout.reveal('code');else if(name==='inspect')ui.layout.reveal('inspect');else if(['settings','docs'].includes(name))ui.layout.showView(name);}
export function inspectTab(options){ui.layout.reveal('inspect',options);}
export function editUndo(redo=false){if(running())return;const from=redo?state.redoStack:state.undoStack,to=redo?state.undoStack:state.redoStack;if(!from.length)return;
 let step=from.pop();const own=step.startsWith(FLASH_STEP);if(own)step=step.slice(FLASH_STEP.length);
 to.push((own?FLASH_STEP:'')+JSON.stringify(state.project));state.project=keepBoardDataFlash(JSON.parse(step),state.project,own);state.selection=null;state.pending=null;syncEditor();changed();pinSearch();}
