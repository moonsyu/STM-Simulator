const fs=require('node:fs/promises'),path=require('node:path'),{createHash}=require('node:crypto');
const hash=text=>createHash('sha256').update(text).digest('hex');
const transaction=require('./workspace-transaction.cjs'),pending=new Map();
function serial(directory,action){const key=path.resolve(directory).toLowerCase(),previous=pending.get(key)||Promise.resolve(),next=previous.catch(()=>{}).then(action);pending.set(key,next);next.finally(()=>{if(pending.get(key)===next)pending.delete(key);}).catch(()=>{});return next;}
const safeName=name=>typeof name==='string'&&/^[\w가-힣][\w가-힣 .-]{0,79}$/.test(name)&&!/[. ]$/.test(name)&&! /^(con|prn|aux|nul|com[1-9]|lpt[1-9])(?:\.|$)/i.test(name);
// A source kept in folders (Core/Src/app.c): every part of the path must be a safe name.
const safePath=name=>typeof name==='string'&&name.split('/').length<=7&&name.split('/').every(safeName);
async function filesFor(text){
  if(typeof text!=='string'||Buffer.byteLength(text)>12000000)throw new Error('프로젝트 크기 제한을 넘었습니다.');
  const {validateProject}=await import('../src/project.js');const project=validateProject(JSON.parse(text));
  const files=new Map([['project.stm32lab',JSON.stringify(project,null,2)+'\n'],['main.c',project.code]]);
  for(const f of project.firmware?.files||[]){if(!safePath(f.name))throw new Error('Windows에서 사용할 수 없는 소스 파일명입니다.');files.set(f.name,f.text);}
  for(const [name,source]of await boardSources(project)){if(!safeName(name)||files.has(name))throw new Error(`${name}: 다른 보드의 소스 파일명을 쓸 수 없습니다.`);files.set(name,source.get());}
  return files;
}
// The other STM32 boards' code sits beside main.c as board-<part id>-<file>. Files of ESP32 / Raspberry Pi boards an
// older version wrote there (board-<id>-sketch.ino, board-<id>-main.py) are not project files any more and stay as they are.
async function boardSources(project){
  const {devboardModel}=await import('../src/devboards.js'),out=new Map();
  for(const part of project.components.filter(p=>p.type==='devboard'&&typeof p.code==='string'&&devboardModel(p)?.kind==='stm32')){
    const prefix=`board-${part.id}-`;
    out.set(prefix+'main.c',{get:()=>part.code,set:text=>{part.code=text;}});
    for(const f of part.firmware?.files||[])out.set(prefix+f.name,{get:()=>f.text,set:text=>{f.text=text;}});
  }
  return out;
}
// Feature 71: an STM32 project's folder has the Pinout as a CubeMX file, <project name>.ioc, with the Project Manager
// lines for an STM32CubeIDE project. The app writes it at every save and when a folder is opened; it is not read back
// (the Pinout is in project.stm32lab), so it is no part of the files watched for outside changes. A Pinout that cannot
// be exported (open problems) and an RA project have none.
async function iocFor(text){
  try{
    const project=JSON.parse(text),{getBoard}=await import('../src/boards.js');
    if(getBoard(project.boardId)?.vendor==='renesas'||(project.firmware?.mode&&project.firmware.mode!=='hal'))return null;
    const {exportProjectIoc,iocName}=await import('../src/ioc-export.js');
    return {name:iocName(project.name)+'.ioc',text:exportProjectIoc(project.mcu,project.name)};
  }catch{return null;}
}
// Feature 72: the same folder is a CMake project (CLion opens it): CMakeLists.txt and, under stm-simulator/, the files
// the app's own ARM build adds to the project's sources (src/build-environment.js projectCmake). They are written with
// the .ioc and, like it, never read back. A CMakeLists.txt that is not the app's (no first line of ours) is left alone.
const CMAKE='CMakeLists.txt',CMAKE_MARK='# STM Simulator';
async function cmakeFor(text){
  try{
    const project=JSON.parse(text),{getBoard}=await import('../src/boards.js');
    if(getBoard(project.boardId)?.vendor==='renesas'||project.firmware?.mode!=='hal')return null;
    const {projectCmake}=await import('../src/build-environment.js'),{iocName}=await import('../src/ioc-export.js');
    const made=projectCmake(project,iocName(project.name));
    return new Map([[CMAKE,made.cmake],...made.files.map(file=>[file.name,file.text])]);
  }catch{return null;}
}
async function writeCmake(state,text){
  const files=await cmakeFor(text)??new Map(),at=name=>path.join(state.directory,name),read=name=>fs.readFile(at(name),'utf8').catch(()=>null);
  const present=await read(CMAKE);
  // Someone's own CMakeLists.txt: nothing of this is written.
  if(present!==null&&!present.startsWith(CMAKE_MARK)){state.cmake=[];return;}
  for(const name of state.cmake??[])if(!files.has(name))await fs.rm(at(name),{force:true});
  for(const [name,value]of files){if(await read(name)===value)continue;await fs.mkdir(path.dirname(at(name)),{recursive:true});await fs.writeFile(at(name),value,'utf8');}
  state.cmake=[...files.keys()];
}
async function writeIoc(state,text){
  try{await writeCmake(state,text);}catch{/* written again at the next save */}
  try{
    const ioc=await iocFor(text),at=name=>path.join(state.directory,name);
    // The file of the name the project had before (written by the app) goes when the name changes.
    if(state.ioc&&state.ioc!==ioc?.name)await fs.rm(at(state.ioc),{force:true});
    if(ioc&&await fs.readFile(at(ioc.name),'utf8').catch(()=>null)!==ioc.text)await fs.writeFile(at(ioc.name),ioc.text,'utf8');
    state.ioc=ioc?.name;
  }catch{/* the project itself is saved; the .ioc is written again at the next save */}
  return state;
}
async function snapshot(directory,names){const hashes=new Map();for(const name of names){try{const stat=await fs.lstat(path.join(directory,name));if(stat.isSymbolicLink()||!stat.isFile())throw new Error(`${name}: 일반 파일만 프로젝트 소스로 사용할 수 있습니다.`);hashes.set(name,hash(await fs.readFile(path.join(directory,name))));}catch(e){if(e.code!=='ENOENT')throw e;hashes.set(name,null);}}return hashes;}
async function createWorkspace(parent,name,text){
  if(!safeName(name))throw new Error('프로젝트 이름은 1~80자의 한글·영문·숫자·공백·밑줄·하이픈으로 입력하세요. Windows 예약 이름은 사용할 수 없습니다.');
  const directory=path.join(parent,name),files=await filesFor(text);
  await fs.mkdir(parent,{recursive:true});
  try{await fs.mkdir(directory);}catch(e){if(e.code==='EEXIST')throw new Error('같은 이름의 폴더가 이미 있습니다. 다른 프로젝트 이름을 선택하세요.');throw e;}
  for(const [name,value]of files){if(name.includes('/'))await fs.mkdir(path.dirname(path.join(directory,name)),{recursive:true});await fs.writeFile(path.join(directory,name),value,{encoding:'utf8',flag:'wx'});}
  await fs.writeFile(path.join(directory,'stm-project.json'),JSON.stringify({format:'stm-simulator-workspace',version:1,document:'project.stm32lab'},null,2)+'\n',{flag:'wx'});
  return writeIoc({directory,hashes:await snapshot(directory,files.keys())},text);
}
async function readWorkspace(directory){
  const marker=JSON.parse(await fs.readFile(path.join(directory,'stm-project.json'),'utf8'));
  if(marker.format!=='stm-simulator-workspace'||marker.document!=='project.stm32lab')throw new Error('STM Simulator 프로젝트 폴더가 아닙니다.');
  await transaction.recover(directory);
  const stat=await fs.stat(path.join(directory,'project.stm32lab'));if(stat.size>12000000)throw new Error('프로젝트 크기 제한을 넘었습니다.');
  const text=await fs.readFile(path.join(directory,'project.stm32lab'),'utf8'),files=await filesFor(text),hashes=await snapshot(directory,files.keys()),project=JSON.parse(text);
  const boards=await boardSources(project);
  for(const name of files.keys()){if(name==='project.stm32lab')continue;
    // Folders saved before 1.11.0 keep the other boards' code only in project.stm32lab.
    if(hashes.get(name)===null&&boards.has(name))continue;
    if(hashes.get(name)===null)throw new Error(`${name} 소스 파일이 없습니다.`);const stat=await fs.stat(path.join(directory,name));if(stat.size>4500000)throw new Error('소스 파일 크기 제한을 넘었습니다.');const value=await fs.readFile(path.join(directory,name),'utf8');if(name==='main.c')project.code=value;else if(boards.has(name))boards.get(name).set(value);else project.firmware.files.find(f=>f.name===name).text=value;}
  const updated=JSON.stringify(project);await filesFor(updated);return {text:updated,state:await writeIoc({directory,hashes},updated)};
}
async function writeWorkspace(state,text){
  if(!state)throw new Error('먼저 프로젝트 폴더를 생성하거나 여세요.');const files=await filesFor(text);
  await transaction.recover(state.directory);
  const names=new Set([...state.hashes.keys(),...files.keys()]),actual=await snapshot(state.directory,names);
  for(const name of names)if(actual.get(name)!==(state.hashes.get(name)??null))throw new Error(`${name} 파일이 앱 밖에서 변경되었습니다. 다른 위치에 저장하거나 원본을 확인한 뒤 다시 여세요.`);
  await transaction.commit(state.directory,files,names,actual);
  state.hashes=await snapshot(state.directory,files.keys());await writeIoc(state,text);return state.directory;
}
// The project's files whose content on disk is not what the app last read or wrote (feature 68: a file edited in
// another program while the project is open).
async function changedFiles(state){
  if(!state)return [];const actual=await snapshot(state.directory,state.hashes.keys());
  return [...state.hashes.keys()].filter(name=>actual.get(name)!==(state.hashes.get(name)??null));
}
// The app's content over whatever is on disk now: the folder's present files become the base of the write.
async function overwriteWorkspace(state,text){
  if(!state)throw new Error('먼저 프로젝트 폴더를 생성하거나 여세요.');const files=await filesFor(text);
  await transaction.recover(state.directory);
  state.hashes=await snapshot(state.directory,new Set([...state.hashes.keys(),...files.keys()]));
  return writeWorkspace(state,text);
}
const openWorkspace=directory=>serial(directory,()=>readWorkspace(directory));
const checkWorkspace=state=>state?serial(state.directory,()=>changedFiles(state)):Promise.resolve([]);
const forceWorkspace=(state,text)=>state?serial(state.directory,()=>overwriteWorkspace(state,text)):Promise.reject(new Error('먼저 프로젝트 폴더를 생성하거나 여세요.'));
const saveWorkspace=(state,text)=>state?serial(state.directory,()=>writeWorkspace(state,text)):Promise.reject(new Error('먼저 프로젝트 폴더를 생성하거나 여세요.'));
const flush=()=>Promise.allSettled([...pending.values()]);
module.exports={createWorkspace,openWorkspace,saveWorkspace,checkWorkspace,forceWorkspace,safeName,flush};
