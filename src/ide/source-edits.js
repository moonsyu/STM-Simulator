// Editing the generated and SDK files in place (feature 45): the first edit keeps a copy in the project.
// Puts on ide: canEditExternal, externalReadOnlyMessage, adoptExternal, revertToOriginal, externalNote.
import {validateProject} from '../project.js';
import {SOURCE_PATH,sourceFiles} from '../source-files.js';
import {regenerated} from '../project-overrides.js';

export function setupSourceEdits(ide){
  const {o,editor}=ide;
  // Feature 45: every file of the STM32 project tree is edited in place (as in CubeIDE). Not the .ioc view (the Pinout
  // writes it) and not a Renesas FSP project's generated / FSP files (e² studio writes them again; feature 20).
  const canEditExternal=file=>o.getProject().firmware?.mode==='hal'&&!/\.ioc$/.test(file);
  function externalReadOnlyMessage(file){
    if(/\.ioc$/.test(file))return '.ioc는 지금 Pinout 설정을 CubeMX 형식으로 보여 주는 파일입니다. 바꾸려면 보드/핀 설정(Pinout)에서 설정하세요.';
    if(o.getProject().firmware?.mode==='fsp')return /^ra\//.test(file)?'Renesas FSP 소스입니다. e² studio도 Generate Project Content 때 이 파일을 다시 덮어써서, 이 앱에서는 고치지 않습니다. 프로젝트 코드는 src/hal_entry.c에 쓰세요.':'RASC(FSP Configuration)가 Pins·Stacks 설정으로 만드는 파일입니다. 바꾸려면 Pins·Stacks에서 설정하세요 — 다시 생성할 때 덮어씁니다.';
    return '';
  }
  // The SDK files an edit may keep in the project (Drivers, CMSIS): their own budget, beside the 1 MB of sources.
  const SDK_BUDGET=4e6;
  // The first edit of a generated or SDK file: the file goes into the project under the path the tree shows it at, with
  // where it came from (only that file is stored); the editor then carries on in the project file. Returns its name.
  function adoptExternal(file,text,{generated}={}){
    try{
      if(o.isRunning())throw new Error('실행을 정지한 뒤 고치세요.');
      const p=structuredClone(o.getProject());if(p.firmware?.mode!=='hal')throw new Error('이 파일은 고칠 수 없습니다.');p.firmware.files??=[];
      const shownAs=ide.treeLabels.get(file),leaf=(shownAs||file).split('/').at(-1),name=shownAs&&SOURCE_PATH.test(shownAs)?shownAs:SOURCE_PATH.test(file)?file:leaf;
      if(leaf==='main.c'||!SOURCE_PATH.test(name))throw new Error(`${leaf}: 프로젝트에 둘 수 없는 경로의 파일이라 여기서 고칠 수 없습니다.`);
      // One file of a name: the build and the tree match files by name, so a second one would be compiled twice.
      const same=sourceFiles(p).find(f=>f.name.split('/').at(-1).toLowerCase()===leaf.toLowerCase());
      if(same)throw new Error(`${leaf}: 같은 이름의 파일(${same.name})이 이미 프로젝트에 있습니다. 그 파일을 고치세요.`);
      const sdkSize=p.firmware.files.filter(f=>f.origin==='sdk').reduce((n,f)=>n+f.text.length,0);
      if(!generated&&sdkSize+text.length>SDK_BUDGET)throw new Error(`${leaf}: 고친 SDK 파일은 모두 합쳐 4 MB까지 프로젝트에 둘 수 있습니다.`);
      const original=editor.externalOriginal?.(file);
      p.firmware.files.push({name,text,origin:generated?'gen':'sdk',...(generated?{}:{of:file}),...(generated&&typeof original==='string'&&regenerated(name,p.mcu.family)?{base:original}:{})});
      validateProject(p);
      ide.emptyTabs=false;ide.closedTabs.delete(name);
      o.applySources(p,name);
      return name;
    }catch(e){o.log(e.message,'error');return null;}
  }
  // "원본으로 되돌리기": the edited copy goes; the generated / SDK file is shown again (Ctrl+Z brings the edit back).
  function revertToOriginal(name){
    try{
      if(o.isRunning())throw new Error('실행을 정지한 뒤 되돌리세요.');
      const p=structuredClone(o.getProject()),file=p.firmware?.files?.find(f=>f.name===name);if(!file)return;
      p.firmware.files=p.firmware.files.filter(f=>f!==file);
      o.applySources(p,o.getSource()===name?'main.c':o.getSource());ide.closedTabs.delete(name);
      const row=ide.projectRows(o.getProject()).find(r=>r.kind!=='own'&&(r.label===name||file.of&&r.file===file.of));
      if(row){if(row.kind==='gen')editor.openGenerated(row.file);else editor.openSdk(row.file).catch(e=>o.log(e.message,'error'));}
      o.log(`${name}을 원본으로 되돌렸습니다. 고친 내용은 Ctrl+Z로 되돌릴 수 있습니다.`);
    }catch(e){o.log(e.message,'error');}
  }
  // What the path line says about the external file on screen (feature 45).
  function externalNote(file){
    // Feature 56: a file that can be edited has no note.
    return canEditExternal(file)?'':'읽기 전용';
  }
  Object.assign(ide,{canEditExternal,externalReadOnlyMessage,adoptExternal,revertToOriginal,externalNote});
}
