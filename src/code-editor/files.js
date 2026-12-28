// The files on screen: project files, SDK and generated files, go to definition between them, and back / forward.
// Puts on ed: sdkModel, genModel, refreshGenerated, showExternal, showProject, closeExternal.
import * as monaco from 'monaco-editor/editor/editor.api.js';
import {cSymbols,pickDefinitions,KIND_RANK} from '../c-symbols.js';

export function setupFiles(ed){
  const {textarea,getFiles,getFamily,getGenerated,sdk,onExternal,editor,models,states,externals}=ed;
const history=[],future=[];
  // Go to definition (Ctrl+click, F12, Alt+F12 peek) as in CubeIDE: the project's own files first, then the
  // STM32Cube SDK (HAL driver, CMSIS) of the project's MCU, opened as a read-only tab.
  const sdkModel=async file=>{let e=externals.get(file);if(e)return e;const r=await sdk['sdk-file'](getFamily(),file);e={model:monaco.editor.createModel(r.text,/\.(s|ld)$/.test(file)?'plaintext':'cpp',monaco.Uri.from({scheme:'inmemory',authority:'sdk',path:'/'+file})),sdk:r.sdk,file,original:r.text};externals.set(file,e);return e;};
  // The code the ARM build adds (CubeIDE's Core/Src/stm32xxxx_it.c, syscalls.c, sysmem.c): read only, regenerated from the project.
  const GENERATED='STM Simulator 빌드';
  const genModel=file=>{const g=getGenerated().find(x=>x.file===file);if(!g)return null;let e=externals.get(file);if(!e){e={model:monaco.editor.createModel(g.text,/\.(s|ld|ioc)$/.test(file)?'plaintext':'cpp',monaco.Uri.from({scheme:'inmemory',authority:'gen',path:'/'+file})),sdk:GENERATED,file,generated:true,original:g.text};externals.set(file,e);}else if(e.model.getValue()!==g.text){e.original=g.text;ed.syncing=true;e.model.setValue(g.text);ed.syncing=false;}return e;};
  const refreshGenerated=()=>{const now=getGenerated();for(const e of [...externals.values()])if(e.generated){if(ed.adopting===e.file)continue;const g=now.find(x=>x.file===e.file);if(g){if(e.model.getValue()!==g.text){e.original=g.text;ed.syncing=true;e.model.setValue(g.text);ed.syncing=false;}}else closeExternal(e.file);}};
  const sdkDefinitions=new Map();let sdkWarned=false;
  const sdkLookup=name=>{if(!sdk?.['sdk-definition'])return Promise.resolve([]);const key=getFamily()+':'+name;if(!sdkDefinitions.has(key))sdkDefinitions.set(key,sdk['sdk-definition'](getFamily(),name).catch(e=>{sdkDefinitions.delete(key);if(!sdkWarned){sdkWarned=true;document.dispatchEvent(new CustomEvent('ide-notice',{detail:e.message}));}return [];}));return sdkDefinitions.get(key);};
  const projectModel=name=>{let m=models.get(name);const file=getFiles().find(f=>f.name===name);if(!file)return null;if(!m){m=monaco.editor.createModel(file.text,'cpp',monaco.Uri.parse('inmemory://stm/'+encodeURIComponent(name)));models.set(name,m);}else if(!ed.external&&name===ed.active&&m.getValue()!==file.text)m.setValue(file.text);return m;};
  const at=(model,line,column,length)=>({uri:model.uri,range:new monaco.Range(line,column,line,column+length)});
  async function definitions(name){
    const own=getFiles().flatMap(f=>cSymbols(f.text).filter(s=>s.name===name&&s.kind!=='include').map(s=>({...s,file:f.name}))),best=pickDefinitions(own);
    // A project prototype (static void MX_GPIO_Init(void);) loses to a definition anywhere; HAL calls go to the SDK.
    if(best.length&&KIND_RANK[best[0].kind]<KIND_RANK.declaration)return best.map(s=>at(projectModel(s.file),s.line,s.column,name.length));
    // Then the build's added files (SysTick_Handler, _sbrk, _write …), then the SDK.
    for(const g of getGenerated()){const hit=pickDefinitions(cSymbols(g.text).filter(x=>x.name===name&&x.kind!=='include'));if(hit.length&&KIND_RANK[hit[0].kind]<KIND_RANK.declaration){const e=genModel(g.file);return hit.map(x=>at(e.model,x.line,x.column,name.length));}}
    const found=await sdkLookup(name);
    if(found.length){const out=[];for(const d of found){try{out.push(at((await sdkModel(d.file)).model,d.line,d.column,name.length));}catch{}}if(out.length)return out;}
    return best.map(s=>at(projectModel(s.file),s.line,s.column,name.length));
  }
  monaco.languages.registerDefinitionProvider('cpp',{async provideDefinition(model,position){if(ed.languageService?.enabled())return [];const name=model.getWordAtPosition(position)?.word;return name?definitions(name):[];}});
  const here=()=>({file:ed.external??ed.active,sdk:!!ed.external,position:editor.getPosition()});
  const remember=()=>{const h=here();if(h.file){history.push(h);if(history.length>50)history.shift();future.length=0;}};
  function showExternal(file,selection,{record=true}={}){
    const e=externals.get(file);if(!e)return false;if(record&&!(ed.external===file))remember();
    if(ed.external)externals.get(ed.external).view=editor.saveViewState();else if(ed.active)states.set(ed.active,editor.saveViewState());
    ed.external=file;editor.setModel(e.model);if(e.view&&!selection)editor.restoreViewState(e.view);ed.readOnly();ed.decorate();
    if(selection){const line=selection.startLineNumber||selection.lineNumber||1,column=selection.startColumn||selection.column||1;editor.setPosition({lineNumber:line,column});editor.revealLineInCenter(line);}
    editor.focus();onExternal?.();return true;
  }
  // Back to the project file on the textarea (a project tab, the file tree, debugging, or Alt+←).
  function showProject(){
    if(!ed.external)return;externals.get(ed.external).view=editor.saveViewState();ed.external=null;const model=models.get(ed.active)||projectModel(ed.active);
    if(model){if(model.getValue()!==ed.nativeValue.get.call(textarea))model.setValue(ed.nativeValue.get.call(textarea));editor.setModel(model);editor.restoreViewState(states.get(ed.active));}
    ed.readOnly();ed.decorate();onExternal?.();
  }
  function closeExternal(file){const e=externals.get(file);if(!e)return;if(ed.external===file)showProject();e.model.dispose();externals.delete(file);for(const list of [history,future])for(let i=list.length-1;i>=0;i--)if(list[i].sdk&&list[i].file===file)list.splice(i,1);onExternal?.();}
  const go=h=>{if(h.sdk){if(!showExternal(h.file,h.position,{record:false}))return false;}else{showProject();document.dispatchEvent(new CustomEvent('ide-open-source',{detail:{file:h.file,line:h.position?.lineNumber||1,column:h.position?.column||1}}));}return true;};
  // Alt+← / Alt+→: CubeIDE's Back / Forward through the definitions visited.
  const travel=(from,to)=>{while(from.length){const h=from.pop(),now=here();if(go(h)){to.push(now);return;}}};
  editor.addCommand(monaco.KeyMod.Alt|monaco.KeyCode.LeftArrow,()=>travel(history,future));
  editor.addCommand(monaco.KeyMod.Alt|monaco.KeyCode.RightArrow,()=>travel(future,history));
  // Route definition navigation: SDK files open as read-only tabs, project files through the project's file selection.
  monaco.editor.registerEditorOpener({openCodeEditor(_source,resource,selection){
    if(resource.authority==='sdk'||resource.authority==='gen')return showExternal(decodeURIComponent(resource.path.slice(1)),selection);
    const file=decodeURIComponent(resource.path.slice(1));if(!getFiles().some(f=>f.name===file))return false;
    remember();showProject();document.dispatchEvent(new CustomEvent('ide-open-source',{detail:{file,line:selection?.startLineNumber||selection?.lineNumber||1,column:selection?.startColumn||selection?.column||1}}));return true;}});
  Object.assign(ed,{sdkModel,genModel,refreshGenerated,showExternal,showProject,closeExternal});
}
