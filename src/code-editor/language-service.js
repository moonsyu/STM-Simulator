// The answers of clangd (native/language.js) as completion, hover, definition, reference, signature and formatting.
import * as monaco from 'monaco-editor/editor/editor.api.js';

export function setupLanguageService(ed){
  const {getFiles,getFamily,sdk,models}=ed;
  const lspRange=r=>new monaco.Range(r.start.line+1,r.start.character+1,r.end.line+1,r.end.character+1);
  const lspPosition=p=>({line:p.lineNumber-1,character:p.column-1});
  const query=async(method,model,position)=>{if(!ed.languageService?.enabled())return null;try{if(method==='completion')await ed.languageService.flush?.();return await ed.languageService.query('textDocument/'+method,decodeURIComponent(model.uri.path.slice(1)),position?lspPosition(position):undefined);}catch{return null;}};
  const markdown=value=>typeof value==='string'?{value}:value?.language?{value:'```'+value.language+'\n'+value.value+'\n```'}:{value:value?.value||''};
  const targetModel=name=>{let model=models.get(name);const file=getFiles().find(f=>f.name===name);if(!file)return null;if(!model){model=monaco.editor.createModel(file.text,'cpp',monaco.Uri.parse('inmemory://stm/'+encodeURIComponent(name)));models.set(name,model);}return model;};
  monaco.languages.registerCompletionItemProvider('cpp',{triggerCharacters:['.','>',':'],async provideCompletionItems(model,position){const response=await query('completion',model,position),word=model.getWordUntilPosition(position);return {incomplete:!Array.isArray(response)&&!!response?.isIncomplete,suggestions:(Array.isArray(response)?response:response?.items||[]).map(item=>({label:item.label,kind:({2:monaco.languages.CompletionItemKind.Method,3:monaco.languages.CompletionItemKind.Function,5:monaco.languages.CompletionItemKind.Field,6:monaco.languages.CompletionItemKind.Variable,7:monaco.languages.CompletionItemKind.Class,14:monaco.languages.CompletionItemKind.Keyword,22:monaco.languages.CompletionItemKind.Struct})[item.kind]??monaco.languages.CompletionItemKind.Text,insertText:item.textEdit?.newText||item.insertText||item.label,detail:item.detail,sortText:item.sortText,filterText:item.filterText,documentation:markdown(item.documentation),range:item.textEdit?lspRange(item.textEdit.range||item.textEdit.replace):new monaco.Range(position.lineNumber,word.startColumn,position.lineNumber,word.endColumn)}))};}});
  monaco.languages.registerHoverProvider('cpp',{async provideHover(model,position){const result=await query('hover',model,position);if(!result)return null;return {contents:(Array.isArray(result.contents)?result.contents:[result.contents]).map(markdown),range:result.range?lspRange(result.range):undefined};}});
  // clangd answers with file paths: project files map to their tabs, SDK files (…/Drivers/…) to read-only SDK tabs.
  const locations=async items=>{const out=[];for(const item of Array.isArray(items)?items:items?[items]:[]){const uri=item.uri||item.targetUri,name=decodeURIComponent(uri.replaceAll('\\','/').split('/').at(-1)),range=lspRange(item.range||item.targetSelectionRange),model=targetModel(name);
    if(model){out.push({uri:model.uri,range});continue;}
    try{const rel=await sdk?.['sdk-relative']?.(getFamily(),decodeURIComponent(new URL(uri).pathname).replace(/^\/(\w:)/,'$1'));if(rel)out.push({uri:(await ed.sdkModel(rel)).model.uri,range});}catch{}}
    return out;};
  monaco.languages.registerDefinitionProvider('cpp',{async provideDefinition(model,position){return locations(await query('definition',model,position));}});
  monaco.languages.registerReferenceProvider('cpp',{async provideReferences(model,position){return locations(await query('references',model,position));}});
  monaco.languages.registerSignatureHelpProvider('cpp',{signatureHelpTriggerCharacters:['(',','],async provideSignatureHelp(model,position){const result=await query('signatureHelp',model,position);if(!result)return null;return {value:{...result,activeSignature:result.activeSignature||0,activeParameter:result.activeParameter||0,signatures:result.signatures.map(s=>({...s,documentation:markdown(s.documentation),parameters:(s.parameters||[]).map(p=>({...p,documentation:markdown(p.documentation)}))}))},dispose(){}};}});
  monaco.languages.registerDocumentFormattingEditProvider('cpp',{async provideDocumentFormattingEdits(model){return (await query('formatting',model)||[]).map(edit=>({range:lspRange(edit.range),text:edit.newText}));}});
}
