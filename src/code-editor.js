import 'monaco-editor/features/register.all.js';
import 'monaco-editor/editor/contrib/semanticTokens/browser/documentSemanticTokens.js';
import 'monaco-editor/languages/definitions/cpp/register.js';
import 'monaco-editor/languages/definitions/python/register.js';
import * as monaco from 'monaco-editor/editor/editor.api.js';
import {loadPreferences,selectedTheme} from './ide-preferences.js';
import {editorTheme} from './colorscheme.js';
import {cSymbols} from './c-symbols.js';
import {setupCompletion} from './code-editor/completion.js';
import {setupFiles} from './code-editor/files.js';
import {setupLanguageService} from './code-editor/language-service.js';

globalThis.MonacoEnvironment={getWorker:()=>new Worker(new URL('./editor.worker.js',import.meta.url),{name:'stm-editor'})};

// Feature 45: a generated or SDK file opens as an external model and is edited in place: on its first change
// onExternalEdit(file, text, {generated}) stores it as a project file and gives back its name, and the editor carries on
// in that project file. canEdit(file) says which external files can be edited (not the .ioc view, not Renesas FSP's);
// readOnlyMessage(file) explains the others.
export function createCodeEditor({textarea,getFile,getFiles,onBreakpoint,onBreakpointsMoved,onPosition,getFamily=()=>'STM32F446RE',getGenerated=()=>[],sdk=globalThis.window?.nativeIde,onExternal,onExternalEdit,canEdit=()=>false,readOnlyMessage=()=>''}){
  // What the parts in src/code-editor share: this state, and the functions each part says it puts on it.
  const ed={textarea,getFiles,getFamily,sdk,getGenerated,onExternal,active:'',syncing:false,languageService:null,external:null,adopting:null};
  const wrapper=textarea.parentElement,host=document.createElement('div');host.id='monaco-host';wrapper.append(host);wrapper.classList.add('monaco-ready');
  monaco.editor.defineTheme('stm-light',{base:'vs',inherit:true,rules:[{token:'comment',foreground:'567B60'},{token:'keyword',foreground:'8755A1'},{token:'string',foreground:'A34D2F'},{token:'number',foreground:'246D90'}],colors:{'editor.background':'#FCFDFC','editor.foreground':'#263E34','editorLineNumber.foreground':'#718579','editor.lineHighlightBackground':'#EFF5F1','editor.selectionBackground':'#CBE8D9','editorCursor.foreground':'#166E4E','editorGutter.background':'#F5F8F6'}});
  const editor=monaco.editor.create(host,{value:textarea.value,language:'cpp',theme:'stm-light',automaticLayout:true,editContext:false,fontSize:13,lineHeight:21,fontFamily:"Consolas, 'Malgun Gothic', monospace",minimap:{enabled:false},wordBasedSuggestions:'off',glyphMargin:true,scrollBeyondLastLine:false,tabSize:4,insertSpaces:true,wordWrap:'off',folding:true,bracketPairColorization:{enabled:true},padding:{top:9,bottom:9},fixedOverflowWidgets:true,ariaLabel:'C 소스 코드 편집기',readOnly:textarea.readOnly});
  let preferredTabSize=4;
  function preferences(value){
    preferredTabSize=value.tabSize;
    const theme=selectedTheme(value);host.style.colorScheme=theme.base;
    monaco.editor.defineTheme('stm-custom',editorTheme(theme));
    monaco.editor.setTheme('stm-custom');editor.updateOptions({fontSize:value.fontSize,fontFamily:value.fontFamily,lineHeight:value.lineHeight,tabSize:value.tabSize,wordWrap:value.wordWrap?'on':'off',lineNumbers:value.lineNumbers?'on':'off',minimap:{enabled:value.minimap},bracketPairColorization:{enabled:value.bracketColors},'semanticHighlighting.enabled':true});
    for(const model of monaco.editor.getModels())model.updateOptions({tabSize:value.tabSize,insertSpaces:true});
  }
  preferences(loadPreferences());
  monaco.languages.registerDocumentSemanticTokensProvider('cpp',{
    getLegend:()=>({tokenTypes:['function','type'],tokenModifiers:[]}),
    provideDocumentSemanticTokens(model){
      const lines=model.getLinesContent(),lexed=monaco.editor.tokenize(model.getValue(),'cpp'),data=[];
      let previousLine=0,previousStart=0;
      for(let line=0;line<lines.length;line++){
        const tokens=lexed[line]||[];let tokenIndex=0;
        for(const match of lines[line].matchAll(/\b[A-Za-z_]\w*\b/g)){
          const type=/^(void|bool|char|short|int|long|float|double|signed|unsigned|size_t|wchar_t|char16_t|char32_t|u?int(?:8|16|32|64)_t)$/.test(match[0])||/TypeDef$/.test(match[0]);
          if(!type&&!/^\s*\(/.test(lines[line].slice(match.index+match[0].length)))continue;
          while(tokenIndex+1<tokens.length&&tokens[tokenIndex+1].offset<=match.index)tokenIndex++;
          const token=tokens[tokenIndex];
          if(/comment|string/.test(token?.type||'')||!type&&(/keyword/.test(token?.type||'')||/^(if|for|while|switch|sizeof|return|alignof|decltype|static_assert)$/.test(match[0])))continue;
          const delta=line-previousLine;data.push(delta,delta?match.index:match.index-previousStart,match[0].length,type?1:0,0);previousLine=line;previousStart=match.index;
        }
      }
      return {data:new Uint32Array(data)};
    },releaseDocumentSemanticTokens(){}
  });
  const models=new Map(),states=new Map();let breakpoints=[],current=null,diagnostics=[];const languageMarkers=new Map();
  // SDK files opened by go to definition (CubeIDE's Drivers folder): read-only tabs that are not project files.
  // `external` is the one on screen; the project file stays the textarea's file meanwhile.
  const externals=new Map();
  const nativeValue=Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype,'value'),nativeSelect=textarea.setSelectionRange.bind(textarea);
  // Undo/redo and other outside changes: setValue resets the selection and scroll, so the cursor is put
  // back at the end of the changed text instead of the top. (Editing the model in place instead would
  // leave Monaco's type handlers, such as format-on-type for `}`, out of step with the text.)
  function replaceChanged(model,value){
    const old=model.getValue();let start=0,end=0;
    while(start<old.length&&start<value.length&&old[start]===value[start])start++;
    while(end<old.length-start&&end<value.length-start&&old[old.length-1-end]===value[value.length-1-end])end++;
    editor.setValue(value);
    const at=model.getPositionAt(value.length-end);editor.setPosition(at);editor.revealPositionInCenterIfOutsideViewport(at);
  }
  function sync(value){
    const name=getFile();ed.syncing=true;
    // An SDK file on screen: the project file's model follows the textarea without taking the editor back.
    if(ed.external){let model=models.get(name);if(!model){model=monaco.editor.createModel(value,name.endsWith('.py')?'python':'cpp',monaco.Uri.parse('inmemory://stm/'+encodeURIComponent(name)));models.set(name,model);}else if(model.getValue()!==value)model.setValue(value);ed.active=name;nativeValue.set.call(textarea,value);ed.syncing=false;return;}
    if(ed.active!==name){if(ed.active)states.set(ed.active,editor.saveViewState());let model=models.get(name);if(!model){model=monaco.editor.createModel(value,name.endsWith('.py')?'python':'cpp',monaco.Uri.parse('inmemory://stm/'+encodeURIComponent(name)));models.set(name,model);}ed.active=name;editor.setModel(model);if(model.getValue()!==value)model.setValue(value);editor.restoreViewState(states.get(name));}
    else if(editor.getValue()!==value)replaceChanged(editor.getModel(),value);
    editor.getModel()?.updateOptions({tabSize:preferredTabSize,insertSpaces:true});
    nativeValue.set.call(textarea,value);ed.syncing=false;decorate();
  }
  Object.defineProperty(textarea,'value',{configurable:true,get(){return nativeValue.get.call(this);},set(value){sync(String(value));}});
  textarea.setSelectionRange=(start,end,direction)=>{nativeSelect(start,end,direction);const model=editor.getModel(),a=model.getPositionAt(start),b=model.getPositionAt(end);editor.setSelection(new monaco.Range(a.lineNumber,a.column,b.lineNumber,b.column));editor.revealPositionInCenterIfOutsideViewport(a);};
  textarea.focus=()=>editor.focus();
  textarea.addEventListener('input',()=>{if(!ed.syncing)sync(nativeValue.get.call(textarea));});
  editor.onDidChangeModelContent(()=>{if(ed.external&&!ed.syncing&&canEdit(ed.external))adoptSoon(ed.external);if(ed.syncing||ed.external)return;const moved=breakpoints.filter(b=>b.file===ed.active).map((b,i)=>({...b,line:decorations.getRange(i)?.startLineNumber||b.line}));nativeValue.set.call(textarea,editor.getValue());textarea.dispatchEvent(new Event('input',{bubbles:true}));if(moved.some((b,i)=>b.line!==breakpoints.filter(p=>p.file===ed.active)[i]?.line))onBreakpointsMoved?.(ed.active,moved);});
  editor.onDidChangeCursorSelection(e=>{if(ed.external){onPosition?.(editor.getPosition());return;}const m=editor.getModel();nativeSelect(m.getOffsetAt(e.selection.getStartPosition()),m.getOffsetAt(e.selection.getEndPosition()));onPosition?.(editor.getPosition());});
  const readOnly=()=>editor.updateOptions(ed.external&&!canEdit(ed.external)?{readOnly:true,readOnlyMessage:{value:readOnlyMessage(ed.external)||`${externals.get(ed.external).sdk} 파일이라 여기서 고칠 수 없습니다.`}}:{readOnly:textarea.readOnly,readOnlyMessage:{value:textarea.dataset.readOnlyMessage||'이 파일은 읽기 전용입니다.'}});
  new MutationObserver(readOnly).observe(textarea,{attributes:true,attributeFilter:['readonly','data-read-only-message']});
  editor.onMouseDown(e=>{if(!ed.external&&e.target.type===monaco.editor.MouseTargetType.GUTTER_GLYPH_MARGIN&&e.target.position)onBreakpoint(ed.active,e.target.position.lineNumber);});
  editor.addCommand(monaco.KeyCode.F9,()=>{if(!ed.external)onBreakpoint(ed.active,editor.getPosition().lineNumber);});
  editor.addCommand(monaco.KeyMod.CtrlCmd|monaco.KeyCode.KeyZ,()=>document.dispatchEvent(new CustomEvent('ide-undo',{detail:false})));
  editor.addCommand(monaco.KeyMod.CtrlCmd|monaco.KeyCode.KeyY,()=>document.dispatchEvent(new CustomEvent('ide-undo',{detail:true})));
  editor.addCommand(monaco.KeyMod.CtrlCmd|monaco.KeyMod.Shift|monaco.KeyCode.KeyZ,()=>document.dispatchEvent(new CustomEvent('ide-undo',{detail:true})));
  // The app has its own find/replace bar; Monaco's find widget would open as a second, older one.
  // In an SDK file (not the textarea's text) Monaco's own find widget searches what is on screen.
  const find=replace=>()=>{if(ed.external){editor.getAction('actions.find')?.run();return;}document.dispatchEvent(new CustomEvent('ide-find',{detail:replace}));};
  for(const key of [monaco.KeyMod.CtrlCmd|monaco.KeyCode.KeyF,monaco.KeyCode.F3,monaco.KeyMod.Shift|monaco.KeyCode.F3,monaco.KeyMod.CtrlCmd|monaco.KeyCode.F3])editor.addCommand(key,find(false));
  editor.addCommand(monaco.KeyMod.CtrlCmd|monaco.KeyCode.KeyH,find(true));
  const decorations=editor.createDecorationsCollection();
  // The first edit of an external file: it becomes a project file (stored by the app), and the editor follows it there
  // with the cursor and scroll where they were. Keys typed before the switch are in the text it takes along.
  
  function adoptSoon(file){if(ed.adopting)return;ed.adopting=file;setTimeout(()=>{ed.adopting=null;adopt(file);},0);}
  function adopt(file){
    const e=externals.get(file);if(!e||!onExternalEdit)return;
    const text=e.model.getValue(),view=ed.external===file?editor.saveViewState():e.view;
    if(ed.external===file)ed.showProject();
    const name=onExternalEdit(file,text,{generated:!!e.generated,sdk:e.sdk});
    if(!name){if(e.original!==undefined&&!e.model.isDisposed())e.model.setValue(e.original);ed.showExternal(file,null,{record:false});return;}
    if(view)editor.restoreViewState(view);ed.closeExternal(file);readOnly();editor.focus();
  }
  function decorate(){
    for(const [name,model] of models)monaco.editor.setModelMarkers(model,'clangd',languageMarkers.get(name)||[]);
    if(ed.external){decorations.set([]);return;}
    const ds=breakpoints.filter(b=>b.file===ed.active).map(b=>({range:new monaco.Range(b.line,1,b.line,1),options:{isWholeLine:false,stickiness:monaco.editor.TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges,glyphMarginClassName:'debug-breakpoint',glyphMarginHoverMessage:{value:'중단점 — 클릭하여 해제'}}}));
    if(current?.file===ed.active)ds.push({range:new monaco.Range(current.line,1,current.line,1),options:{isWholeLine:true,className:'debug-current-line',glyphMarginClassName:'debug-current-glyph'}});
    decorations.set(ds);for(const [file,model]of models)monaco.editor.setModelMarkers(model,'stm-build',diagnostics.filter(d=>d.file===file).map(d=>({severity:d.severity==='warning'?monaco.MarkerSeverity.Warning:d.severity==='info'?monaco.MarkerSeverity.Info:monaco.MarkerSeverity.Error,message:d.message,startLineNumber:d.line,startColumn:d.column||1,endLineNumber:d.line,endColumn:Math.max(2,model.getLineMaxColumn(Math.min(d.line,model.getLineCount())))})));
  }
  Object.assign(ed,{editor,models,states,externals,nativeValue,readOnly,decorate});
  setupCompletion(ed);setupFiles(ed);setupLanguageService(ed);
  sync(textarea.value);
  return {editor,sync,preferences,
    externalFile:()=>ed.external?{file:ed.external,sdk:externals.get(ed.external).sdk}:null,externalOriginal:file=>externals.get(file)?.original,externalText:()=>ed.external?externals.get(ed.external).model.getValue():null,externalFiles:()=>[...externals.values()].map(e=>({file:e.file,sdk:e.sdk})),
    showExternal:file=>ed.showExternal(file),openGenerated:file=>!!ed.genModel(file)&&ed.showExternal(file),openSdk:async file=>ed.showExternal((await ed.sdkModel(file)).file),refreshGenerated:ed.refreshGenerated,showProject:ed.showProject,closeExternal:ed.closeExternal,outline:()=>cSymbols(editor.getModel()?.getValue()||''),onContent:fn=>editor.onDidChangeModelContent(fn),onModel:fn=>editor.onDidChangeModel(fn),setLanguageService(service){ed.languageService=service;},clearLanguageDiagnostics(){languageMarkers.clear();decorate();},languageDiagnostics(file,items){languageMarkers.set(file,items.map(d=>({severity:({1:monaco.MarkerSeverity.Error,2:monaco.MarkerSeverity.Warning,3:monaco.MarkerSeverity.Info,4:monaco.MarkerSeverity.Hint})[d.severity]||monaco.MarkerSeverity.Error,message:d.message,startLineNumber:d.range.start.line+1,startColumn:d.range.start.character+1,endLineNumber:d.range.end.line+1,endColumn:d.range.end.character+1})));decorate();},focus:()=>editor.focus(),
    // Puts text at the cursor of the project file being edited (Developer Assistance); following lines take the indent of
    // the cursor's line. With a point (client x, y of a drop) the text goes to the position under it.
    insert(text,point){ed.showProject();if(point){const at=editor.getTargetAtClientPoint(point.x,point.y);if(at?.position)editor.setPosition(at.position);}const selection=editor.getSelection(),indent=/^\s*/.exec(editor.getModel().getLineContent(selection.startLineNumber))[0];editor.executeEdits('assistance',[{range:selection,text:text.replace(/\n(?=[^\n])/g,'\n'+indent),forceMoveMarkers:true}]);editor.focus();},position:()=>editor.getPosition(),goto(line,column=1){editor.revealLineInCenterIfOutsideViewport(line);editor.setPosition({lineNumber:line,column:Math.max(1,column)});editor.focus();},updateDebug(points,loc){breakpoints=points;current=loc;decorate();},diagnostics(items){diagnostics=items;decorate();},reset(){for(const [file,m]of models)if(file!==ed.active&&!getFiles().some(f=>f.name===file)){m.dispose();models.delete(file);states.delete(file);}},dispose(){editor.dispose();for(const m of models.values())m.dispose();}};
}
