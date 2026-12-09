// Feature 68: where projects are made, the list of the ones opened lately, what another program changed in an open
// folder and writing over it — the main process's side (desktop/projects.cjs, desktop/workspace.cjs) and the start
// screen's two text helpers.
import {test,describe} from 'node:test';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import fs from 'node:fs/promises';
import path from 'node:path';
import {blankProject,validateProject} from '../../src/project.js';
import {importIoc} from '../../src/mcu-config.js';
import {agoText,folderName,fileStem} from '../../src/project-folder-ui.js';
import {withTempDir,readText} from './helpers/tmp.js';

const require=createRequire(import.meta.url);
const {Projects,FOLDER}=require('../../desktop/projects.cjs');
const workspace=require('../../desktop/workspace.cjs');

describe('project folders',()=>{
 test('the default parent is <home>/STMSimulatorProjects; a picked one is remembered; the first free projectN is offered',()=>withTempDir(async dir=>{
  const home=path.join(dir,'home'),data=path.join(dir,'data'),p=new Projects(data,{home});
  assert.equal(FOLDER,'STMSimulatorProjects');
  assert.deepEqual(await p.defaults(),{parent:path.join(home,FOLDER),name:'project1',separator:path.sep});
  // Names that are taken (whatever their case) are passed over; the folder need not be there yet.
  await fs.mkdir(path.join(home,FOLDER,'Project1'),{recursive:true});await fs.mkdir(path.join(home,FOLDER,'project2'));await fs.writeFile(path.join(home,FOLDER,'project4'),'');
  assert.equal((await p.defaults()).name,'project3');
  // A parent the user picks is the default from then on, also for a new instance (a restart).
  const picked=path.join(dir,'work');
  assert.equal(await p.knownParent(picked),false);
  await p.setParent(picked);
  assert.equal((await p.defaults()).parent,picked);assert.equal(await p.knownParent(picked),true);assert.equal(await p.knownParent(path.join(home,FOLDER)),true,'the default stays allowed');
  assert.equal((await new Projects(data,{home}).defaults()).parent,picked);
  await assert.rejects(p.setParent('relative/path'),/폴더를 확인하세요/);
  // Back to the default: nothing is kept in the file.
  await p.setParent(path.join(home,FOLDER));
  assert.equal(JSON.parse(await readText(path.join(data,'projects.json'))).parent,null);
  // The folder a circuit file was last taken from: none at first (Windows picks), remembered over a restart, dropped once it is gone.
  assert.equal(await p.importFolder(),undefined);
  const from=path.join(dir,'saved circuits');await fs.mkdir(from);
  await p.setImportFolder(from);await p.setImportFolder('relative');
  assert.equal(await p.importFolder(),from);await p.flush();
  assert.equal(await new Projects(data,{home}).importFolder(),from);
  assert.equal((await p.defaults()).parent,path.join(home,FOLDER),'the project parent is another thing');
  await fs.rm(from,{recursive:true});
  assert.equal(await p.importFolder(),undefined);
  // A test's own default folder.
  assert.equal((await new Projects(path.join(dir,'d2'),{defaultParent:path.join(dir,'x')}).defaults()).parent,path.join(dir,'x'));
 },'stm-projects-'));

 test('the recent list: newest first, one row a folder, whether the folder is still a project, forgetting a row',()=>withTempDir(async dir=>{
  const data=path.join(dir,'data'),p=new Projects(data,{home:dir}),a=path.join(dir,'a'),b=path.join(dir,'b');
  assert.deepEqual(await p.recent(),[]);
  for(const d of [a,b]){await fs.mkdir(d);await fs.writeFile(path.join(d,'stm-project.json'),'{}');}
  await p.record(a,{name:'A',board:'nucleo-f446re'});await p.record(b,{name:'B',board:'nucleo-f103rb'});
  assert.deepEqual((await p.recent()).map(r=>[r.name,r.board,r.exists]),[['B','nucleo-f103rb',true],['A','nucleo-f446re',true]]);
  // Opening A again moves it up: one row a folder.
  await p.record(a,{name:'A2'});
  assert.deepEqual((await p.recent()).map(r=>r.name),['A2','B']);
  assert.ok((await p.recent())[0].openedAt>0);
  assert.equal(await p.has(b),true);assert.equal(await p.has(path.join(dir,'c')),false);
  // A folder that is gone (or is no project any more) stays on the list, marked.
  await fs.rm(path.join(b,'stm-project.json'));
  assert.deepEqual((await p.recent()).map(r=>[r.name,r.exists]),[['A2',true],['B',false]]);
  await p.forget(b);
  assert.deepEqual((await p.recent()).map(r=>r.name),['A2']);
  // The list survives a restart; a file that cannot be read starts an empty one; at most 30 rows.
  await p.flush();
  assert.deepEqual((await new Projects(data,{home:dir}).recent()).map(r=>r.name),['A2']);
  await fs.writeFile(path.join(data,'projects.json'),'not json');
  assert.deepEqual(await new Projects(data,{home:dir}).recent(),[]);
  const many=new Projects(path.join(dir,'many'),{home:dir});for(let i=0;i<34;i++)await many.record(path.join(dir,'p'+i),{name:'p'+i});
  assert.equal((await many.recent()).length,30);assert.equal((await many.recent())[0].name,'p33');
 },'stm-projects-'));

 test('a project is made in a parent that is not there yet; files changed outside are named; the app can write over them',()=>withTempDir(async dir=>{
  const parent=path.join(dir,'not','yet'),p=blankProject();p.code='int main(void){return 1;}';p.firmware.files=[{name:'app.c',text:'int a;'}];
  const state=await workspace.createWorkspace(parent,'demo',JSON.stringify(p)),folder=path.join(parent,'demo');
  assert.equal(state.directory,folder);
  assert.deepEqual(await workspace.checkWorkspace(state),[]);
  assert.deepEqual(await workspace.checkWorkspace(null),[]);
  // Another program edits main.c and removes app.c.
  await fs.writeFile(path.join(folder,'main.c'),'int main(void){return 7;}');await fs.rm(path.join(folder,'app.c'));
  assert.deepEqual((await workspace.checkWorkspace(state)).sort(),['app.c','main.c']);
  // A normal save refuses (the file changed outside) and leaves the disk as it is.
  const mine=structuredClone(p);mine.code='int main(void){return 2;}';
  await assert.rejects(workspace.saveWorkspace(state,JSON.stringify(mine)),/앱 밖에서 변경/);
  assert.equal(await readText(path.join(folder,'main.c')),'int main(void){return 7;}');
  // Reading the folder again takes the outside content (main.c); a file that is gone is an error the user sees.
  await fs.writeFile(path.join(folder,'app.c'),'int a = 3;');
  const reread=await workspace.openWorkspace(folder);
  assert.equal(JSON.parse(reread.text).code,'int main(void){return 7;}');assert.equal(JSON.parse(reread.text).firmware.files.find(f=>f.name==='app.c').text,'int a = 3;');
  // Writing over: the app's content wins, and the folder is in step again.
  await workspace.forceWorkspace(state,JSON.stringify(mine));
  assert.equal(await readText(path.join(folder,'main.c')),'int main(void){return 2;}');assert.equal(await readText(path.join(folder,'app.c')),'int a;');
  assert.deepEqual(await workspace.checkWorkspace(state),[]);
  await workspace.saveWorkspace(state,JSON.stringify(p));
  assert.equal(await readText(path.join(folder,'main.c')),'int main(void){return 1;}');
  await assert.rejects(workspace.forceWorkspace(null,JSON.stringify(p)),/프로젝트 폴더를 생성하거나 여세요/);
  // Feature 71: the Pinout as <project name>.ioc for STM32CubeIDE, written at every save; it follows the project's
  // name, comes back when it is deleted, and is no file whose outside change stops a save.
  const named=structuredClone(p);named.name='모터 제어 v2';
  await workspace.saveWorkspace(state,JSON.stringify(named));
  assert.equal(state.ioc,'v2.ioc');
  const ioc=await readText(path.join(folder,'v2.ioc')),lines=ioc.split(/\r?\n/);
  for(const line of ['ProjectManager.ProjectName=v2','ProjectManager.ProjectFileName=v2.ioc','ProjectManager.TargetToolchain=STM32CubeIDE','ProjectManager.MainLocation=Core/Src'])assert.ok(lines.includes(line),line);
  assert.deepEqual([importIoc(ioc).config.family,importIoc(ioc).warnings],[named.mcu.family,[]],'the importer reads it back');
  named.name='blink';await workspace.saveWorkspace(state,JSON.stringify(named));
  assert.deepEqual((await fs.readdir(folder)).filter(n=>n.endsWith('.ioc')),['blink.ioc']);
  await fs.writeFile(path.join(folder,'blink.ioc'),'changed by another program');
  assert.deepEqual(await workspace.checkWorkspace(state),[]);
  await workspace.saveWorkspace(state,JSON.stringify(named));
  assert.ok((await readText(path.join(folder,'blink.ioc'))).includes('ProjectManager.ProjectName=blink'));
  // Feature 72: the folder is a CMake project too. CMakeLists.txt names the project's sources and the SDK's; the files
  // the build adds are under stm-simulator/. A CMakeLists.txt of the user's own is left alone, with nothing beside it.
  const cmake=await readText(path.join(folder,'CMakeLists.txt'));
  assert.ok(cmake.startsWith('# STM Simulator'));
  for(const part of ['project(blink LANGUAGES C ASM)','"main.c"','"app.c"','"stm-simulator/environment.c"','${STM_HAL}/Src/stm32f4xx_hal_gpio.c','startup_stm32f446xx.s','-mcpu=cortex-m4','"STM32F446xx"','"HSE_VALUE=8000000U"','stm-simulator/STM32F446RETX_FLASH.ld','--specs=nano.specs'])assert.ok(cmake.includes(part),part);
  assert.deepEqual((await fs.readdir(path.join(folder,'stm-simulator'))).sort(),['STM32F446RETX_FLASH.ld','environment.c','main.h']);
  assert.deepEqual(await workspace.checkWorkspace(state),[],'not watched for outside changes');
  await fs.writeFile(path.join(folder,'CMakeLists.txt'),'project(mine)\n');
  named.code+='\n';await workspace.saveWorkspace(state,JSON.stringify(named));
  assert.equal(await readText(path.join(folder,'CMakeLists.txt')),'project(mine)\n');assert.deepEqual(state.cmake,[]);
  await fs.rm(path.join(folder,'CMakeLists.txt'));named.code+='\n';await workspace.saveWorkspace(state,JSON.stringify(named));
  assert.ok((await readText(path.join(folder,'CMakeLists.txt'))).startsWith('# STM Simulator'));
  // A folder made before this version gets its .ioc when it is opened; an RA project has none.
  await fs.rm(path.join(folder,'blink.ioc'));
  assert.equal((await workspace.openWorkspace(folder)).state.ioc,'blink.ioc');assert.ok(await readText(path.join(folder,'blink.ioc')));
  const ra=validateProject({...blankProject('R7FA6E10F'),boardId:'fpb-ra6e1',name:'ra'}),made=await workspace.createWorkspace(parent,'ra',JSON.stringify(ra));
  assert.equal(made.ioc,undefined);assert.deepEqual(made.cmake,[]);assert.equal(await fs.stat(path.join(made.directory,'CMakeLists.txt')).then(()=>true,()=>false),false);assert.deepEqual((await fs.readdir(made.directory)).filter(n=>n.endsWith('.ioc')),[]);
 },'stm-projects-'));

 test('the start screen\'s texts: when a project was open, and a name a folder can have',()=>{
  const now=new Date(2026,11,8,15,0,0).getTime(),day=86400000;
  assert.equal(agoText(now-3600000,now),'오늘');
  assert.equal(agoText(new Date(2026,11,7,23,59).getTime(),now),'어제');
  assert.equal(agoText(now-3*day,now),'3일 전');assert.equal(agoText(now-29*day,now),'29일 전');
  assert.equal(agoText(now-65*day,now),'2개월 전');assert.equal(agoText(now-800*day,now),'2년 전');
  assert.equal(agoText(0,now),'');assert.equal(agoText(NaN,now),'');
  assert.equal(folderName('모터 제어'),'모터 제어');assert.equal(folderName('  a/b:c*?  '),'a b c');
  assert.equal(folderName('HAL · GPIO LED'),'HAL GPIO LED');assert.equal(folderName('...'),'');assert.equal(folderName('con'),'');assert.equal(folderName(undefined),'');
  assert.equal(fileStem('led test.stm32lab'),'led test');assert.equal(fileStem('a.b.JSON'),'a.b');assert.equal(fileStem('plain'),'plain');assert.equal(fileStem(undefined),'');
  assert.equal(folderName('x'.repeat(100)).length,60);assert.equal(folderName('name. '),'name');
 });
});
