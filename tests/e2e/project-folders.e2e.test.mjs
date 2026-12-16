// Feature 68: projects live in folders. The start screen (recent projects, make, open), the default folder and the first
// free name, changes written to the folder by themselves, a file changed by another program read again (or the user's
// pick when both sides changed), the list after a restart, and the work of an older version offered as a project.
// The tests turn the start screen on in their test profile and name their own default folder (a temporary one).
import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,rm,readFile,writeFile,readdir,rename,stat,mkdir} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import path from 'node:path';
import {launch} from './harness.mjs';

const text=(win,selector)=>win.textContent(selector);
const exists=p=>stat(p).then(()=>true,()=>false);
const until=async(check,what,ms=8000)=>{const end=Date.now()+ms;for(;;){const v=await check();if(v)return v;if(Date.now()>end)throw new Error('timed out: '+what);await new Promise(r=>setTimeout(r,100));}};
const setCode=(win,change)=>win.evaluate(source=>{const c=document.getElementById('code');c.value=new Function('code','return '+source)(c.value);c.dispatchEvent(new Event('input',{bubbles:true}));},change);
const focus=win=>win.evaluate(()=>window.dispatchEvent(new Event('focus')));
const start=(profile,projects)=>launch({profile,env:{STM_SIMULATOR_WELCOME:'1',STM_SIMULATOR_PROJECTS_DIR:projects}});

test('the start screen makes a project in the default folder; changes reach the folder; the list has it after a restart',{timeout:240000},async()=>{
 const profile=await mkdtemp(path.join(tmpdir(),'stm-e2e-')),projects=path.join(await mkdtemp(path.join(tmpdir(),'stm-projects-')),'STMSimulatorProjects');
 let s=await start(profile,projects);
 try{
  let {win}=s;
  // Nothing was opened yet: the two buttons, no list. The workbench behind takes no input.
  await win.waitForSelector('#start-screen:not([hidden])');
  assert.equal(await win.locator('#start-recent li').count(),0);assert.equal(await win.locator('#start-empty').isVisible(),true);
  assert.deepEqual(await win.evaluate(()=>[...document.querySelectorAll('#start-screen .start-actions button')].map(b=>b.textContent)),['프로젝트 만들기','프로젝트 열기','회로 파일(.stm32lab)에서 가져오기']);
  assert.equal(await win.evaluate(()=>document.querySelector('html[data-shell] body > :not(dialog):not(#start-screen):not(script)').inert),true);
  // The titles and buttons are on the right, the list on the left (feature 70). (The window's own start size is the
  // test at the end of this file: the harness gives this window its size.)
  const size=()=>s.app.evaluate(({BrowserWindow})=>{const b=BrowserWindow.getAllWindows()[0].getBounds();return [b.width,b.height];});
  assert.ok(await win.evaluate(()=>document.querySelector('.start-side').getBoundingClientRect().left>document.querySelector('.start-main').getBoundingClientRect().left));
  // "프로젝트 만들기": the default folder (not there yet), the first free name, and the path the project will have.
  await win.click('#start-create');await win.waitForSelector('#project-dialog[open]');
  assert.equal(await win.inputValue('#new-project-name'),'project1');assert.equal(await win.inputValue('#new-project-folder'),projects);
  assert.equal(await text(win,'#new-project-path'),'만들어질 위치: '+path.join(projects,'project1'));
  // The page: the boards and the templates as cards that follow the two selects, and the folder that will be made.
  assert.equal(await win.evaluate(()=>{const r=document.getElementById('project-dialog').getBoundingClientRect();return r.width===innerWidth&&r.height===innerHeight;}),true);
  const picked=kind=>win.evaluate(k=>[...document.querySelectorAll(`[data-pick="${k}"][aria-checked="true"]`)].map(el=>el.dataset.value),kind);
  assert.deepEqual(await picked('board'),['nucleo-f103rb']);assert.deepEqual(await picked('template'),['blank']);
  assert.equal(await win.locator('[data-pick="board"]').count(),3);
  await win.click('[data-pick="board"][data-value="fpb-ra6e1"]');
  assert.equal(await win.inputValue('#new-project-board'),'fpb-ra6e1');assert.deepEqual(await picked('template'),['ra-minimal']);
  assert.deepEqual(await win.evaluate(()=>[...document.querySelectorAll('[data-pick="template"]')].map(el=>el.dataset.value)),await win.$$eval('#new-project-template option',o=>o.filter(x=>!x.hidden).map(x=>x.value)));
  await win.click('[data-pick="template"][data-value="ra-blinky"]');assert.equal(await win.inputValue('#new-project-template'),'ra-blinky');
  await win.keyboard.press('ArrowLeft');assert.equal(await win.inputValue('#new-project-template'),'ra-minimal');
  assert.match(await text(win,'#new-project-summary'),/^FPB-RA6E1 · Bare Metal - Minimal/);
  await win.selectOption('#new-project-board','nucleo-f103rb');assert.deepEqual(await picked('board'),['nucleo-f103rb']);assert.deepEqual(await picked('template'),['blank']);
  await win.fill('#new-project-name','모터 제어');
  assert.equal(await text(win,'#new-project-tree .project-tree-root'),'모터 제어');
  assert.equal(await text(win,'#new-project-path'),'만들어질 위치: '+path.join(projects,'모터 제어'));
  await win.click('#project-create');
  await win.waitForSelector('#start-screen',{state:'hidden'});
  const folder=path.join(projects,'모터 제어');
  // … with the Pinout as a CubeMX file (feature 71). Its name has the letters a CubeMX project name can have: none of "모터 제어", so it is project.ioc.
  assert.deepEqual((await readdir(folder)).sort(),['CMakeLists.txt','main.c','main.h','project.ioc','project.stm32lab','stm-project.json','stm-simulator']);
  assert.equal(await text(win,'#workspace-path'),folder);
  await win.waitForFunction(()=>document.getElementById('save-state').textContent==='폴더에 저장됨',null,{timeout:10000});
  assert.deepEqual(await size(),[1540,1020],'a project has the working size');
  // A change in the editor is in the folder's main.c a moment later, without a save.
  await setCode(win,"code.replace('int main(void)','/* edited in the app */\\nint main(void)')");
  await until(async()=>(await readFile(path.join(folder,'main.c'),'utf8')).includes('/* edited in the app */'),'main.c written');
  await win.waitForFunction(()=>document.getElementById('save-state').textContent==='폴더에 저장됨',null,{timeout:10000});
  assert.equal(JSON.parse(await readFile(path.join(folder,'project.stm32lab'),'utf8')).name,'모터 제어');
  // Another program changes main.c: the app reads it again when its window is back.
  const disk=await readFile(path.join(folder,'main.c'),'utf8');
  await writeFile(path.join(folder,'main.c'),disk.replace('/* edited in the app */','/* edited outside */'),'utf8');
  await focus(win);
  await win.waitForFunction(()=>document.getElementById('code').value.includes('/* edited outside */'),null,{timeout:10000});
  assert.match(await text(win,'#console-output'),/폴더의 파일이 앱 밖에서 바뀌어 다시 읽었습니다: main\.c/);
  assert.equal(await text(win,'#workspace-path'),folder,'still the same folder');
  // Both sides changed: the user picks. Here the app's content stays and goes over the file.
  await win.waitForFunction(()=>document.getElementById('save-state').textContent==='폴더에 저장됨',null,{timeout:10000});
  await writeFile(path.join(folder,'main.c'),(await readFile(path.join(folder,'main.c'),'utf8'))+'\n/* outside again */\n','utf8');
  await setCode(win,"code+'\\n/* mine */\\n'");
  await focus(win);
  await win.waitForSelector('#folder-conflict-dialog[open]',{timeout:10000});
  assert.equal(await text(win,'#folder-conflict-files'),'main.c');
  await win.click('#folder-conflict-mine');
  await until(async()=>{const now=await readFile(path.join(folder,'main.c'),'utf8');return now.includes('/* mine */')&&!now.includes('/* outside again */');},'the app content over the file');
  // … and the other pick: the folder's content comes in.
  await win.waitForFunction(()=>document.getElementById('save-state').textContent==='폴더에 저장됨',null,{timeout:10000});
  await writeFile(path.join(folder,'main.c'),(await readFile(path.join(folder,'main.c'),'utf8')).replace('/* mine */','/* theirs */'),'utf8');
  await setCode(win,"code+'\\n/* dropped */\\n'");
  await focus(win);
  await win.waitForSelector('#folder-conflict-dialog[open]',{timeout:10000});
  await win.click('#folder-conflict-disk');
  await win.waitForFunction(()=>{const v=document.getElementById('code').value;return v.includes('/* theirs */')&&!v.includes('/* dropped */');},null,{timeout:10000});
  assert.deepEqual(s.errors,[]);
  await s.close({keep:true});

  // After a restart the start screen lists the project: its name, board, when and where. A click opens it.
  s=await start(profile,projects);win=s.win;
  await win.waitForSelector('#start-recent li');
  assert.equal(await win.locator('#start-recent li').count(),1);assert.equal(await win.locator('#start-empty').isVisible(),false);
  const row=await text(win,'#start-recent li .start-project');
  assert.match(row,/^모터 제어NUCLEO-F103RB · 오늘/);assert.ok(row.endsWith(folder),row);
  await win.click('#start-recent li .start-project');
  await win.waitForSelector('#start-screen',{state:'hidden'});
  assert.ok((await win.evaluate(()=>document.getElementById('code').value)).includes('/* theirs */'));
  assert.equal(await text(win,'#workspace-path'),folder);
  // A second project gets the next free name; "새 회로" inside the app opens the same window.
  await win.evaluate(()=>document.getElementById('new').click());await win.waitForSelector('#project-dialog[open]');
  assert.equal(await win.inputValue('#new-project-name'),'project1');
  await win.click('#project-create');
  await win.waitForFunction(dir=>document.getElementById('workspace-path').textContent===dir,path.join(projects,'project1'));
  assert.ok(await exists(path.join(projects,'project1','main.c')));
  assert.deepEqual(s.errors,[]);
  await s.close({keep:true});

  // A folder that is gone is shown as such and cannot be opened; × takes a row off the list (the folder stays).
  await rename(path.join(projects,'project1'),path.join(projects,'moved-away'));
  s=await start(profile,projects);win=s.win;
  await win.waitForSelector('#start-recent li');
  assert.deepEqual(await win.evaluate(()=>[...document.querySelectorAll('#start-recent li')].map(li=>[li.querySelector('strong').textContent,li.classList.contains('missing'),li.querySelector('.start-project').disabled])),[['project1',true,true],['모터 제어',false,false]]);
  assert.match(await text(win,'#start-recent li.missing small'),/폴더를 찾을 수 없음/);
  await win.click('#start-recent li.missing .start-forget');
  await win.waitForFunction(()=>document.querySelectorAll('#start-recent li').length===1);
  await win.click('#start-recent li .start-forget');
  await win.waitForFunction(()=>document.querySelectorAll('#start-recent li').length===0);
  assert.ok(await exists(folder),'the folder itself is not touched');
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();await rm(path.dirname(projects),{recursive:true,force:true}).catch(()=>{});}
});

test('the work an older version kept without a folder is offered once and saved as a project',{timeout:180000},async()=>{
 const profile=await mkdtemp(path.join(tmpdir(),'stm-e2e-')),projects=path.join(await mkdtemp(path.join(tmpdir(),'stm-projects-')),'STMSimulatorProjects');
 // The older way (no start screen in the test profile): a circuit with a name and a changed main.c, kept by the app only.
 let s=await launch({profile});
 try{
  await s.win.evaluate(()=>{const n=document.getElementById('project-name');n.value='예전 회로';n.dispatchEvent(new Event('input',{bubbles:true}));n.dispatchEvent(new Event('change',{bubbles:true}));});
  await setCode(s.win,"code+'\\n/* old work */\\n'");
  await s.win.waitForFunction(()=>(localStorage.getItem('stm32lab.project.v2')||'').includes('/* old work */'),null,{timeout:10000});
  await s.close({keep:true});
  s=await start(profile,projects);const {win}=s;
  await win.waitForSelector('#start-legacy:not([hidden])');
  assert.match(await text(win,'#start-legacy'),/이전 버전에서 작업하던 회로/);
  await win.click('#start-legacy-save');
  await win.waitForSelector('#start-screen',{state:'hidden'});
  const made=(await readdir(projects));assert.equal(made.length,1);
  const folder=path.join(projects,made[0]);
  assert.ok((await readFile(path.join(folder,'main.c'),'utf8')).includes('/* old work */'));
  assert.equal(await text(win,'#workspace-path'),folder);
  assert.equal(await win.evaluate(()=>localStorage.getItem('stm32lab.legacyDraft.v1')),null,'offered once');
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();await rm(path.dirname(projects),{recursive:true,force:true}).catch(()=>{});}
});

test('circuit files are taken in several at once, from the folder used last',{timeout:180000},async()=>{
 const profile=await mkdtemp(path.join(tmpdir(),'stm-e2e-')),base=await mkdtemp(path.join(tmpdir(),'stm-projects-')),projects=path.join(base,'STMSimulatorProjects'),saved=path.join(base,'saved circuits');
 // The operating system's file window is answered by the test: it keeps what it was asked and gives these files.
 const answer=(s,files)=>s.app.evaluate(({dialog},paths)=>{globalThis.__asked=[];dialog.showOpenDialog=async(_win,options)=>{globalThis.__asked.push(options);return {canceled:!paths.length,filePaths:paths};};},files);
 const asked=s=>s.app.evaluate(()=>globalThis.__asked);
 let s=await launch({profile});
 try{
  // Three circuits an older version saved (two with the same name), one file that is no circuit.
  const blank=await s.win.evaluate(()=>localStorage.getItem('stm32lab.project.v2')||null)??JSON.stringify(await s.win.evaluate(async()=>(await import('./src/project.js')).blankProject()));
  await mkdir(saved);
  const circuit=(name,mark)=>{const p=JSON.parse(blank);p.name=name;p.code=`${p.code||''}\n/* ${mark} */\n`;return JSON.stringify(p);};
  await writeFile(path.join(saved,'led.stm32lab'),circuit('LED 회로','one'));
  await writeFile(path.join(saved,'second copy.stm32lab'),circuit('LED 회로','two'));
  await writeFile(path.join(saved,'motor.stm32lab'),circuit('모터','three'));
  await writeFile(path.join(saved,'broken.stm32lab'),'not a circuit');
  await s.close({keep:true});

  s=await start(profile,projects);let {win}=s;
  await win.waitForSelector('#start-screen:not([hidden])');
  await answer(s,['led.stm32lab','second copy.stm32lab','broken.stm32lab','motor.stm32lab'].map(f=>path.join(saved,f)));
  await win.click('#start-import');
  await win.waitForSelector('#start-screen',{state:'hidden'});
  // The first time no folder is named (Windows opens the one used last); several files may be picked.
  const first=(await asked(s))[0];
  assert.equal(first.defaultPath,undefined);assert.deepEqual(first.properties,['openFile','multiSelections']);
  // Each circuit is a folder: its own name, the file's name when that one is taken; the last one made is open.
  assert.deepEqual((await readdir(projects)).sort(),['LED 회로','second copy','모터']);
  assert.ok((await readFile(path.join(projects,'LED 회로','main.c'),'utf8')).includes('/* one */'));
  assert.ok((await readFile(path.join(projects,'second copy','main.c'),'utf8')).includes('/* two */'));
  assert.equal(await text(win,'#workspace-path'),path.join(projects,'모터'));
  assert.ok((await win.evaluate(()=>document.getElementById('code').value)).includes('/* three */'));
  const out=await text(win,'#console-output');
  assert.match(out,/회로 파일 3개를 프로젝트로 가져왔습니다/);assert.match(out,/가져오지 못한 파일: broken\.stm32lab/);
  assert.deepEqual(s.errors,[]);
  await s.close({keep:true});

  // After a restart all three are on the list, and the file window opens where the files were taken from.
  s=await start(profile,projects);win=s.win;
  await win.waitForSelector('#start-recent li');
  assert.deepEqual(await win.evaluate(()=>[...document.querySelectorAll('#start-recent li strong')].map(e=>e.textContent)),['모터','LED 회로','LED 회로']);
  // Only a file that is no circuit: nothing is made, the start screen stays and says which file.
  await answer(s,[path.join(saved,'broken.stm32lab')]);
  await win.click('#start-import');
  await win.waitForFunction(()=>/가져오지 못한 파일: broken\.stm32lab/.test(document.getElementById('start-error').textContent));
  assert.equal((await asked(s))[0].defaultPath,saved);
  assert.equal(await win.locator('#start-screen').isVisible(),true);assert.equal((await readdir(projects)).length,3);
  // The window closed without a pick: nothing happens.
  await answer(s,[]);
  await win.click('#start-import');
  await win.waitForFunction(()=>document.getElementById('start-error').textContent==='');
  assert.equal((await readdir(projects)).length,3);
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();await rm(base,{recursive:true,force:true}).catch(()=>{});}
});

test('an app started with an RA project still opens the new-project page (the HAL templates are built with NUCLEO pins)',{timeout:180000},async()=>{
 const profile=await mkdtemp(path.join(tmpdir(),'stm-e2e-')),projects=path.join(await mkdtemp(path.join(tmpdir(),'stm-projects-')),'STMSimulatorProjects');
 let s=await start(profile,projects);
 try{
  await s.win.click('#start-create');await s.win.waitForSelector('#project-dialog[open]');
  await s.win.click('[data-pick="board"][data-value="fpb-ra6e1"]');await s.win.click('#project-create');
  await s.win.waitForSelector('#start-screen',{state:'hidden'});
  await s.win.waitForFunction(()=>document.getElementById('save-state').textContent==='폴더에 저장됨',null,{timeout:10000});
  await s.close({keep:true});
  // The RA project is the one the app starts with; the page lists the STM32 templates all the same.
  s=await start(profile,projects);
  await s.win.waitForSelector('#start-recent li');
  await s.win.click('#start-create');await s.win.waitForSelector('#project-dialog[open]');
  assert.ok(await s.win.locator('[data-pick="template"]').count()>10);
  // An STM32 example made from there has its wires on the NUCLEO's pins.
  const example=await s.win.$$eval('#new-project-template option',o=>o.find(x=>!x.hidden&&x.textContent.includes('5mm LED')).value);
  await s.win.click(`[data-pick="template"][data-value="${example}"]`);await s.win.click('#project-create');
  await s.win.waitForSelector('#start-screen',{state:'hidden'});
  const made=JSON.parse(await readFile(path.join(projects,'project2','project.stm32lab'),'utf8'));
  assert.equal(made.boardId,'nucleo-f103rb');assert.ok(made.wires.length>0);assert.ok(made.wires.every(w=>typeof w.from==='string'&&typeof w.to==='string'));
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();await rm(path.dirname(projects),{recursive:true,force:true}).catch(()=>{});}
});

test('the window opens at the start size, 1280×960, and a project gives it the working size',{timeout:120000},async()=>{
 const profile=await mkdtemp(path.join(tmpdir(),'stm-e2e-')),projects=path.join(await mkdtemp(path.join(tmpdir(),'stm-projects-')),'STMSimulatorProjects');
 // The harness leaves the size alone here.
 const s=await launch({profile,size:null,env:{STM_SIMULATOR_WELCOME:'1',STM_SIMULATOR_PROJECTS_DIR:projects}});
 try{
  const {win}=s,size=()=>s.app.evaluate(({BrowserWindow})=>{const b=BrowserWindow.getAllWindows()[0].getBounds();return [b.width,b.height];});
  await win.waitForSelector('#start-screen:not([hidden])');
  // A display smaller than the start size (the CI runner's 1024×768) gives a new window what fits: the size is exact
  // only where it fits, and never above it.
  const area=await s.app.evaluate(({screen})=>screen.getPrimaryDisplay().workAreaSize),fits=area.width>=1280&&area.height>=960,start=await size();
  if(fits)assert.deepEqual(start,[1280,960],'the start screen');else assert.ok(start[0]<=1280&&start[1]<=960&&start[0]<=area.width,`the start screen on a ${area.width}×${area.height} display: ${start}`);
  await win.click('#start-create');await win.waitForSelector('#project-dialog[open]');
  assert.deepEqual(await size(),start,'the page that makes a project is in the same window');
  await win.click('#project-create');await win.waitForSelector('#start-screen',{state:'hidden'});
  assert.deepEqual(await size(),[1540,1020],'the project');
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();await rm(profile,{recursive:true,force:true}).catch(()=>{});await rm(path.dirname(projects),{recursive:true,force:true}).catch(()=>{});}
});

test('a conflict that is settled does not ask again when the check of a failed write ends later',{timeout:120000},async()=>{
 const profile=await mkdtemp(path.join(tmpdir(),'stm-e2e-')),projects=path.join(await mkdtemp(path.join(tmpdir(),'stm-projects-')),'STMSimulatorProjects'),s=await start(profile,projects),{win}=s;
 try{
  await win.waitForSelector('#start-screen:not([hidden])');await win.click('#start-create');await win.waitForSelector('#project-dialog[open]');
  await win.click('#project-create');await win.waitForSelector('#start-screen',{state:'hidden'});
  const main=path.join(projects,'project1','main.c');
  for(let i=0;i<4;i++){
   await win.waitForFunction(()=>document.getElementById('save-state').textContent==='폴더에 저장됨',null,{timeout:10000});
   await writeFile(main,(await readFile(main,'utf8'))+`\n/* outside ${i} */\n`,'utf8');
   // The window is back (a check) and a write fails on the same change, both at once; the side is picked as soon as it is asked.
   const seen=await win.evaluate(async n=>{
    const dialog=document.getElementById('folder-conflict-dialog'),c=document.getElementById('code');let asked=0;
    const watch=new MutationObserver(()=>{if(dialog.open){asked++;document.getElementById('folder-conflict-mine').click();}});watch.observe(dialog,{attributes:true,attributeFilter:['open']});
    c.value+=`\n/* mine ${n} */\n`;c.dispatchEvent(new Event('input',{bubbles:true}));
    window.dispatchEvent(new Event('focus'));window.dispatchEvent(new Event('blur'));
    await new Promise(r=>setTimeout(r,1500));watch.disconnect();return {asked,open:dialog.open,state:document.getElementById('save-state').textContent};
   },i);
   assert.deepEqual(seen,{asked:1,open:false,state:'폴더에 저장됨'});
   const now=await readFile(main,'utf8');assert.ok(now.includes(`/* mine ${i} */`)&&!now.includes(`/* outside ${i} */`));
  }
  assert.deepEqual(s.errors,[]);
 }finally{await s.close();}
});
