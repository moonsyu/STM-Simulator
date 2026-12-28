import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {createRequire} from 'node:module';
import {root,windows,wait,compileFixture,specialTemp} from './helpers.mjs';
import {start} from '../e2e/harness.mjs';
const require=createRequire(import.meta.url);
const pkg=require(path.join(root,'package.json'));
const portable=path.join(root,'outputs/artifact/STM-Simulator.exe'),web=path.join(root,'work/web');
const exists=p=>fs.access(p).then(()=>true,()=>false);
const missing=async t=>{if(await exists(portable))return false;if(process.env.CI)assert.fail('portable EXE missing: '+portable);t.skip('run npm run build && npm run build:artifact first');return true;};
const sha=bytes=>createHash('sha256').update(bytes).digest('hex');

test('packaged app opens the workbench and runs an example in the circuit simulator',{skip:!windows&&'Windows only',timeout:180000},async t=>{
 if(await missing(t))return;
 const temp=await specialTemp('packaged');
 const app=await start({exe:portable,env:{CIRCUIT_LAB_TEST_BACKGROUND:'1',CIRCUIT_LAB_TEST_PROFILE:path.join(temp.dir,'profile')}});
 try{
  const win=app.page;await win.waitForSelector('html[data-shell="vscode"]');await win.waitForSelector('.monaco-editor');
  await app.ask('show',null);
  // The built-in interpreter: the simulator's default ARM GCC engine would build first (or offer to install the tools).
  await win.evaluate(()=>localStorage.setItem('stm32lab.simEngine','interpreter'));
  await win.click('[data-activity="examples"]');await win.fill('#hal-example-search','5mm 단색 LED');await win.locator('#hal-example-list [data-example]').first().click();
  await win.keyboard.press('Control+F5');await win.waitForFunction(()=>/PA5=1/.test(document.getElementById('console-output').textContent),null,{timeout:20000});
  await win.keyboard.press('Control+F2');
  for(const target of ['simulator','emulator','arm','host'])assert.ok(await win.locator(`#native-target option[value="${target}"]`).count(),target);
 }finally{await app.close().catch(()=>{});await temp.cleanup();}
});

test('the files inside the EXE are the ones of this source',{skip:!windows&&'Windows only',timeout:180000},async t=>{
 if(await missing(t))return;
 const temp=await specialTemp('packaged files');
 const app=await start({exe:portable,env:{CIRCUIT_LAB_TEST_BACKGROUND:'1',CIRCUIT_LAB_TEST_PROFILE:path.join(temp.dir,'profile')}});
 try{
  await app.page.waitForSelector('html[data-shell="vscode"]');
  const files=(await fs.readdir(web,{recursive:true,withFileTypes:true})).filter(e=>e.isFile()).map(e=>path.relative(web,path.join(e.parentPath,e.name)).replaceAll('\\','/'));
  assert.ok(files.length>100,String(files.length));
  const inside=await app.page.evaluate(async files=>{const out={};for(const file of files){const bytes=await (await fetch('/'+file)).arrayBuffer();out[file]=[...new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))].map(b=>b.toString(16).padStart(2,'0')).join('');}return out;},files);
  const differ=[];for(const file of files)if(inside[file]!==sha(await fs.readFile(path.join(root,file))))differ.push(file);
  assert.deepEqual(differ,[]);
 }finally{await app.close().catch(()=>{});await temp.cleanup();}
});

test('update helper runs from the packaged app and survives its exit',{skip:!windows&&'Windows only',timeout:180000},async t=>{
 if(await missing(t))return;
 const temp=await specialTemp('update GUI helper');
 const directory=path.join(temp.dir,'updates'),source=path.join(temp.dir,'new.exe'),target=path.join(temp.dir,'old.exe');await fs.mkdir(directory);await fs.writeFile(target,'MZ original');
 compileFixture(source);const bytes=await fs.readFile(source),info={bytes:bytes.length,sha256:sha(bytes)};
 const app=await start({exe:portable,env:{CIRCUIT_LAB_SMOKE:'1',CIRCUIT_LAB_TEST_PROFILE:path.join(temp.dir,'profile')}});let closed=false;
 try{
  await app.page.waitForSelector('.monaco-editor');
  await app.ask('helper',{directory,source,target,info});
  await app.close();closed=true;
  let text=null;for(let i=0;i<150&&!text;i++){text=await fs.readFile(target+'.started','utf8').catch(()=>null);if(!text)await wait(100);}
  assert.equal(text,'updated');assert.equal(sha(await fs.readFile(target)),info.sha256);
 }finally{if(!closed)await app.close().catch(()=>{});await wait(300);await temp.cleanup();}
});

test('the single portable EXE starts with the updater enabled for its version',{skip:!windows&&'Windows only',timeout:240000},async t=>{
 if(await missing(t))return;
 const temp=await specialTemp('update-portable');
 const app=await start({exe:portable,env:{CIRCUIT_LAB_SMOKE:'0',CIRCUIT_LAB_TEST_BACKGROUND:'1',CIRCUIT_LAB_TEST_PROFILE:path.join(temp.dir,'profile')}});
 try{
  const page=app.page;await page.waitForSelector('html[data-shell="vscode"]');
  const state=await page.evaluate(()=>window.appUpdates.state());assert.equal(state.currentVersion,pkg.version);assert.notEqual(state.phase,'unsupported');
  await page.evaluate(()=>window.appUpdates.configure(false));
  const result=await page.evaluate(()=>window.appUpdates.check());assert.ok(['current','available','error'].includes(result.phase),JSON.stringify(result));
  assert.equal(JSON.parse(await fs.readFile(path.join(temp.dir,'profile/updates/settings.json'),'utf8')).automatic,false);
 }finally{await app.close().catch(()=>{});await temp.cleanup();}
});
