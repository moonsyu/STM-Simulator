// Feature 68: projects live in folders. The start screen (recent projects, make, open), the default folder and the first
// free name, changes written to the folder by themselves, a file changed by another program read again (or the user's
// pick when both sides changed), the list after a restart, and the work of an older version offered as a project.
// The tests turn the start screen on in their test profile and name their own default folder (a temporary one).
import test from 'node:test';
import assert from 'node:assert/strict';
import {mkdtemp,rm,readFile,writeFile,readdir,rename,stat} from 'node:fs/promises';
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
  // "프로젝트 만들기": the default folder (not there yet), the first free name, and the path the project will have.
  await win.click('#start-create');await win.waitForSelector('#project-dialog[open]');
  assert.equal(await win.inputValue('#new-project-name'),'project1');assert.equal(await win.inputValue('#new-project-folder'),projects);
  assert.equal(await text(win,'#new-project-path'),'만들어질 위치: '+path.join(projects,'project1'));
  await win.fill('#new-project-name','모터 제어');
  assert.equal(await text(win,'#new-project-path'),'만들어질 위치: '+path.join(projects,'모터 제어'));
  await win.click('#project-create');
  await win.waitForSelector('#start-screen',{state:'hidden'});
  const folder=path.join(projects,'모터 제어');
  assert.deepEqual((await readdir(folder)).sort(),['main.c','main.h','project.stm32lab','stm-project.json']);
  assert.equal(await text(win,'#workspace-path'),folder);
  await win.waitForFunction(()=>document.getElementById('save-state').textContent==='폴더에 저장됨',null,{timeout:10000});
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
