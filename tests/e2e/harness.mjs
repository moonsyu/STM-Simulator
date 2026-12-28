// Launches the real app (rust/app, a Tauri window) with an isolated profile for end-to-end checks.
import {chromium} from 'playwright';
import {mkdtemp,rm} from 'node:fs/promises';
import {existsSync} from 'node:fs';
import {tmpdir} from 'node:os';
import net from 'node:net';
import path from 'node:path';
import {fileURLToPath} from 'node:url';
import {spawn,execFile} from 'node:child_process';
export const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../..');
/** The program `npm run build:app` makes; STM_SIMULATOR_EXE names another one. */
export const executable=process.env.STM_SIMULATOR_EXE||path.join(process.env.CARGO_TARGET_DIR||path.join(root,'rust/app/target'),'release/stm-simulator.exe');
// The test window is dark and sits behind the user's windows: the app starts it hidden (CIRCUIT_LAB_TEST_BACKGROUND),
// then puts it at the bottom of the z-order and shows it without focus, so it really renders but never covers the
// screen. It opens on display 3 (\\.\DISPLAY3; E2E_DISPLAY names another number) when the PC has that display and
// stays where the app put it otherwise (the user's rule of 2026-12-07). Playwright's clicks and keys go to the page
// itself: the mouse pointer is not moved. E2E_SHOW=1 shows the window in front instead; CI only shows it.
const DISPLAY=/^[1-9]\d?$/.test(process.env.E2E_DISPLAY||'')?process.env.E2E_DISPLAY:'3';
const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const freePort=()=>new Promise((resolve,reject)=>{const s=net.createServer();s.on('error',reject);s.listen(0,'127.0.0.1',()=>{const {port}=s.address();s.close(()=>resolve(port));});});
const powershell=(script,env={})=>new Promise((resolve,reject)=>execFile('powershell.exe',['-NoProfile','-NonInteractive','-Command','[Console]::OutputEncoding=[Text.Encoding]::UTF8; '+script],{windowsHide:true,encoding:'utf8',env:{...process.env,...env}},(error,stdout)=>error?reject(error):resolve(stdout)));

/** The running program: its windows (Playwright pages) and what the page cannot be asked. */
class App{
 constructor(child,browser,address){this.child=child;this.browser=browser;this.address=address;this.others=[];this.page=browser.contexts()[0].pages()[0];this.ended=new Promise(resolve=>child.once('exit',resolve));}
 /** The names of the open windows: main, stm-unit-<panel>. */
 windows(){return this.ask('windows');}
 /** The page of the next panel window. Playwright does not follow a window WebView2 opens for a page (it is no page yet
  *  when it is announced), so a new connection looks for it once it is there. */
 async waitForWindow(){
  const before=new Set(await this.panels());
  for(let i=0;i<150;i++){
   await wait(100);const url=(await this.panels()).find(u=>!before.has(u));if(!url)continue;
   const other=await chromium.connectOverCDP(this.address,{noDefaults:true});this.others.push(other);
   for(const page of other.contexts()[0].pages())if('about:blank#'+await page.evaluate(()=>window.name)===url)return page;
  }
  throw new Error('no panel window opened');
 }
 async panels(){return (await fetch(this.address+'/json/list').then(r=>r.json())).filter(t=>t.type==='page'&&t.url.startsWith('about:blank#stm-unit-')).map(t=>t.url);}
 /** A channel only a test profile has (rust/app/src/test_channels.rs). */
 ask(name,...args){return this.page.evaluate(([channel,args])=>window.__TAURI_INTERNALS__.invoke('desk',{channel,args}),['test:'+name,args]);}
 /** The app's next file or folder windows get these paths (none: the user cancels); `asked` is what they were opened with. */
 answerOpen(...paths){return this.ask('open',paths);}
 answerSave(file){return this.ask('save',file);}
 async asked(){return (await this.ask('asked')).map(({folder,many,...rest})=>({...rest,properties:folder?['openDirectory']:['openFile',...(many?['multiSelections']:[])]}));}
 /** The size of the whole window, [width, height], and of the display's free area. */
 size(){return this.ask('bounds');}
 workArea(){return this.ask('area');}
 async clipboard(){return (await powershell('Get-Clipboard -Raw')).replace(/\r?\n$/,'');}
 async setClipboard(text){await powershell('Set-Clipboard -Value $env:E2E_TEXT',{E2E_TEXT:text});}
 /** Closes the window as its user does: the page saves its draft first. */
 async close(){
  await this.ask('close').catch(()=>{});
  const ended=await Promise.race([this.ended.then(()=>true),wait(15000).then(()=>false)]);
  if(!ended)this.child.kill();
  for(const browser of [this.browser,...this.others])await browser.close().catch(()=>{});
  if(!ended)throw new Error('the app did not close');
 }
}
export async function start({exe=executable,env={}}={}){
 if(!existsSync(exe))throw new Error(`${exe}: not built. Run: npm run build:app`);
 const port=await freePort(),address=`http://127.0.0.1:${port}`,child=spawn(exe,[],{env:{...process.env,CIRCUIT_LAB_TEST_PORT:String(port),...env},stdio:'ignore',windowsHide:true});
 let gone=false;child.once('exit',()=>{gone=true;});child.once('error',()=>{gone=true;});
 try{
  for(let i=0;i<300;i++){
   if(gone)throw new Error('the app ended while starting');
   const targets=await fetch(address+'/json/list').then(r=>r.json(),()=>[]);
   if(targets.some(t=>t.type==='page'&&t.url.startsWith('http://tauri.localhost')))return new App(child,await chromium.connectOverCDP(address,{noDefaults:true}),address);
   await wait(100);
  }
  throw new Error('the app did not start');
 }catch(error){child.kill();throw error;}
}
export async function launch({profile,env={},size={width:1600,height:900},toolsNotice=false,simEngine='interpreter'}={}){
 const dir=profile||await mkdtemp(path.join(tmpdir(),'stm-e2e-'));
 // The page's files come from this folder: a change of the page needs no new build of the program.
 const app=await start({env:{CIRCUIT_LAB_TEST_PROFILE:dir,CIRCUIT_LAB_TEST_BOARDS:'[]',CIRCUIT_LAB_TEST_BACKGROUND:process.env.E2E_SHOW==='1'?'0':'1',STM_SIMULATOR_WEB:root,...env}});
 try{return await ready(app,{dir,profile,size,toolsNotice,simEngine});}catch(error){await app.close().catch(()=>{});throw error;}
}
async function ready(app,{dir,profile,size,toolsNotice,simEngine}){
 const win=app.page,errors=[];
 win.on('pageerror',error=>errors.push(error.message));
 win.on('console',message=>{if(message.type()==='error')errors.push(message.text());});
 // The first look at the page can be earlier than the page.
 await win.waitForFunction(()=>window.__TAURI_INTERNALS__&&window.desktop);
 // size: null leaves the window at the size the app gave it (the test of the start window's own size).
 if(size)await app.ask('size',size.width,size.height);
 // At the bottom of the z-order (and on display 3) without activation.
 if(process.env.E2E_SHOW!=='1')await app.ask('show',process.env.CI?null:Number(DISPLAY));
 await win.waitForSelector('html[data-shell="vscode"]',{timeout:30000});
 await win.waitForFunction(()=>document.getElementById('status-left')?.children.length>0);
 // The start-up 'missing tools' notice (shown 3 s after start) would cover controls; only its own test turns it on.
 if(!toolsNotice)await win.evaluate(()=>localStorage.setItem('stm32lab.toolsNotice.v1','never'));
 // The simulator engine: tests use the built-in interpreter (fast, no tools) unless they ask for ARM GCC.
 await win.evaluate(engine=>{localStorage.setItem('stm32lab.simEngine',engine);},simEngine);
 return {app,win,profile:dir,errors,async close({keep=false}={}){await app.close().catch(()=>{});if(!keep&&!profile)await rm(dir,{recursive:true,force:true,maxRetries:10,retryDelay:100}).catch(()=>{});}};
}
export const visible=(win,selector)=>win.locator(selector).first().isVisible();
export async function applyExample(win,query){
 await win.click('[data-activity="examples"]');
 if(!await win.locator('#view-examples').isVisible())await win.click('[data-activity="examples"]');
 await win.fill('#hal-example-search',query);
 await win.locator('#hal-example-list [data-example]').first().click();
 await win.waitForFunction(()=>document.querySelectorAll('#part-layer [data-part]').length>0);
}
export function contrast(a,b){
 const lum=([r,g,b])=>{const c=[r,g,b].map(v=>{v/=255;return v<=.03928?v/12.92:((v+.055)/1.055)**2.4;});return .2126*c[0]+.7152*c[1]+.0722*c[2];};
 const [x,y]=[lum(a),lum(b)].sort((p,q)=>q-p);return (x+.05)/(y+.05);
}
