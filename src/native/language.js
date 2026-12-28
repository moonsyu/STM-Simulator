// clangd for the ARM and Windows targets. Puts on ide: queueLanguage.
import {$} from '../common.js';

export function setupLanguage(ide){
 const {editor,api}=ide;
 let languageTimer,languageQueued=false,languageRunning=false;
 function queueLanguage(){clearTimeout(languageTimer);if(!ide.language||!ide.gcc())return;languageDirty=true;languageTimer=setTimeout(()=>void updateLanguage(),500);}
 // Completion while typing sends the pending edit at once (flushLanguage) instead of after the 500 ms debounce.
 let languageDirty=false,languageRun=null;
 async function flushLanguage(){if(languageRunning)await languageRun;if(languageDirty){clearTimeout(languageTimer);await updateLanguage();}}
 async function updateLanguage(){if(!ide.language||!ide.gcc())return;if(languageRunning){languageQueued=true;return languageRun;}languageRunning=true;languageDirty=false;let done;languageRun=new Promise(r=>done=r);try{await api.language(ide.text(),ide.config());ide.languageReady=true;$('language-toggle').textContent='clangd 연결됨';}catch(e){ide.languageReady=false;$('language-toggle').textContent='clangd 설정 필요';$('language-toggle').title=e.message;}finally{languageRunning=false;done();if(languageQueued){languageQueued=false;queueLanguage();}}}
 const lsp={enabled:()=>ide.language&&ide.languageReady&&ide.gcc(),flush:flushLanguage,query:(method,file,position)=>api['language-query'](method,file,position)};editor.setLanguageService(lsp);
 $('language-toggle').onclick=()=>{ide.language=!ide.language;ide.languageReady=false;editor.clearLanguageDiagnostics();$('language-toggle').textContent=ide.language?'clangd 연결 중':'clangd 꺼짐';if(ide.language){if(!ide.gcc()){ide.language=false;$('language-toggle').textContent='ARM 또는 Windows 대상 선택';return;}queueLanguage();}else void ide.guard(()=>api['language-stop']());};
 $('code').addEventListener('input',queueLanguage);
 Object.assign(ide,{queueLanguage});
}
