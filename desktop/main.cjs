const {app,BrowserWindow,ipcMain,dialog,shell,nativeTheme,Menu,powerMonitor,screen}=require('electron');
const fs=require('node:fs/promises');
const path=require('node:path');
// Keep the existing profile so renaming the app retains auto-saved circuits.
const legacyUserData=path.join(app.getPath('appData'),'STM32 Circuit Lab');
app.setName('STM Simulator');
app.setAppUserModelId('local.stm32.circuitlab');
app.setPath('userData',process.env.CIRCUIT_LAB_TEST_PROFILE||legacyUserData);
let win;
let chosenProjectParent=null,workspaceState=null;
const workspace=require('./workspace.cjs');
const {Projects}=require('./projects.cjs');
const {NativeIde,listBoards}=require('./native-ide.cjs');
const {PortableUpdater,RELEASES}=require('./updater.cjs');
const updater=new PortableUpdater({version:app.getVersion(),directory:path.join(app.getPath('userData'),'updates'),target:process.env.PORTABLE_EXECUTABLE_FILE,enabled:app.isPackaged&&process.platform==='win32'&&!!process.env.PORTABLE_EXECUTABLE_FILE});
updater.on('state',state=>{if(win&&!win.isDestroyed())win.webContents.send('update:state',state);});
let updaterReady;
const {TOOL_KEYS,detectTools,probeTools}=require('./native-build.cjs');
const nativeIde=new NativeIde(app.getPath('userData'));
// Feature 68: the default project folder and the start screen's list. A test names its own default folder; the start
// screen is off in a test profile unless the test asks for it.
const projects=new Projects(app.getPath('userData'),{defaultParent:process.env.STM_SIMULATOR_PROJECTS_DIR||undefined});
const startScreen=!process.env.CIRCUIT_LAB_TEST_PROFILE&&process.env.CIRCUIT_LAB_SMOKE!=='1'||process.env.STM_SIMULATOR_WELCOME==='1';
// Feature 70: the start screen is shown in a smaller window; a project that is made or opened gets the working size
// back (the size the window had before the start screen, when it was shown from a project).
const WORK_SIZE={width:1540,height:1020},START_SIZE={width:1280,height:800};let startWindow=startScreen,workBounds=null;
const resizeAround=({width,height})=>{
  // The window keeps its middle where it was, and its top-left corner stays on its display.
  const b=win.getBounds(),area=screen.getDisplayMatching(b).workArea;
  win.setBounds({x:Math.max(area.x,Math.round(b.x+(b.width-width)/2)),y:Math.max(area.y,Math.round(b.y+(b.height-height)/2)),width,height});
};
ipcMain.handle('window:start-screen',(event,on)=>{
  own(event);on=!!on;if(!win||win.isDestroyed()||on===startWindow)return;startWindow=on;
  if(win.isMaximized()||win.isFullScreen())return;
  if(on){workBounds=win.getBounds();resizeAround(START_SIZE);}
  else{if(workBounds)win.setBounds(workBounds);else resizeAround(WORK_SIZE);workBounds=null;}
});
const projectInfo=text=>{try{const p=JSON.parse(text);return {name:p.name,board:p.boardId};}catch{return {};}};
const {Diagnostics}=require('./diagnostics.cjs');
const diagnostics=new Diagnostics(app.getPath('userData'),app.getVersion());
ipcMain.handle('diagnostics:record',(event,input)=>{
 if(event.sender!==win?.webContents||!event.senderFrame||event.senderFrame!==win.webContents.mainFrame)throw new Error('허용하지 않는 요청입니다.');
 return diagnostics.record(input);
});
nativeIde.on('event',data=>{if(win&&!win.isDestroyed())win.webContents.send('native:event',data);});
let quitting=false,closing=null;
app.on('before-quit',event=>{
 if(quitting)return;event.preventDefault();
 // Let the renderer synchronously persist its latest draft before its window dies.
 // A failed draft write may veto close; keep the app and tools usable in that case.
 if(win&&!win.isDestroyed()){win.close();return;}
 if(!closing){updater.close();closing=Promise.allSettled([nativeIde.close(),workspace.flush(),projects.flush(),diagnostics.flush()]).finally(()=>{quitting=true;app.quit();});}
});
function updateHandle(name,handler){ipcMain.handle('update:'+name,async(event,...args)=>{if(event.sender!==win?.webContents||event.senderFrame?.parent)throw new Error('허용하지 않는 요청입니다.');await updaterReady;return handler(...args);});}
updateHandle('state',()=>updater.snapshot());
updateHandle('check',()=>updater.check());
updateHandle('download',()=>updater.download());
updateHandle('configure',automatic=>updater.configure(automatic));
updateHandle('releases',()=>shell.openExternal(RELEASES));
updateHandle('install',async()=>{await updater.install();setImmediate(()=>app.quit());return true;});
function nativeHandle(name,handler){ipcMain.handle('native:'+name,async(event,...args)=>{if(event.sender!==win?.webContents||event.senderFrame?.parent)throw new Error('허용하지 않는 요청입니다.');return handler(...args);});}
nativeHandle('settings',()=>nativeIde.settings());
nativeHandle('detect',async()=>detectTools(await nativeIde.settings()));
nativeHandle('configure',value=>nativeIde.configure(value));
nativeHandle('probe',async()=>probeTools(await nativeIde.settings()));
nativeHandle('install-plan',()=>nativeIde.installPlan());
nativeHandle('install-tools',ids=>nativeIde.installTools(ids));
nativeHandle('install-cancel',()=>nativeIde.cancelInstall());
nativeHandle('choose-tool',async key=>{if(!TOOL_KEYS.includes(key))throw new Error('지원하지 않는 도구입니다.');const folder=['cube','cubeF1','fsp','buildRoot'].includes(key);const r=await dialog.showOpenDialog(win,{title:{cube:'STM32CubeF4 SDK 폴더 선택',cubeF1:'STM32CubeF1 SDK 폴더 선택',buildRoot:'빌드 작업 폴더 선택'}[key]||'개발 도구 실행 파일 선택',properties:[folder?'openDirectory':'openFile'],...(folder?{}:{filters:[{name:'실행 파일',extensions:['exe']}]})});return r.canceled?null:r.filePaths[0];});
nativeHandle('build',(text,config)=>nativeIde.compile(text,config));
nativeHandle('sdk-definition',(family,name)=>nativeIde.sdkDefinition(family,name));
nativeHandle('sdk-names',(family,prefix)=>nativeIde.sdkNames(family,prefix));
nativeHandle('sdk-members',(family,typeName)=>nativeIde.sdkMembers(family,typeName));
nativeHandle('sdk-file',(family,file)=>nativeIde.sdkFile(family,file));
nativeHandle('sdk-relative',(family,absolute)=>nativeIde.sdkRelative(family,absolute));
// Tests (a test profile) give the connected boards themselves, so a NUCLEO on the test machine changes nothing.
nativeHandle('boards',()=>process.env.CIRCUIT_LAB_TEST_PROFILE&&process.env.CIRCUIT_LAB_TEST_BOARDS?JSON.parse(process.env.CIRCUIT_LAB_TEST_BOARDS):listBoards());
nativeHandle('run',data=>nativeIde.run(data));
nativeHandle('run-boards',data=>nativeIde.runOnBoards(data));
nativeHandle('debug',data=>nativeIde.startDebug(data));
nativeHandle('stop',()=>nativeIde.stop());
nativeHandle('action',action=>nativeIde.gdb.action(action));
nativeHandle('inspect',frame=>nativeIde.gdb.inspect(frame));
nativeHandle('evaluate',expression=>nativeIde.gdb.evaluate(expression));
nativeHandle('memory',(address,count)=>nativeIde.gdb.memory(address,count));
nativeHandle('breakpoints',points=>nativeIde.gdb.setBreakpoints(points));
nativeHandle('input',text=>nativeIde.input(text));
nativeHandle('language',(text,config)=>nativeIde.language(text,config));
nativeHandle('language-stop',()=>nativeIde.lsp.stop());
nativeHandle('language-query',(method,file,position)=>nativeIde.lsp.query(method,file,position));
nativeHandle('artifacts',async()=>{if(!nativeIde.result)throw new Error('먼저 빌드를 완료하세요.');return shell.openPath(nativeIde.result.directory);});
// The firmware emulator runs the ELF of the latest successful ARM build inside the renderer.
nativeHandle('elf',async()=>{const r=nativeIde.result;if(!r||r.target!=='arm'||!r.elf)throw new Error('먼저 STM32 · ARM GCC 빌드를 완료하세요.');const data=await fs.readFile(r.elf);if(data.length>16_000_000)throw new Error('ELF 파일이 너무 큽니다.');return new Uint8Array(data);});
nativeHandle('terminal-open',()=>nativeIde.openTerminal(workspaceState?.directory));
nativeHandle('terminal-input',text=>nativeIde.terminalInput(text));
nativeHandle('terminal-close',()=>nativeIde.closeTerminal());
// Right-click on selected text (문제·출력·터미널 panels, any window) or in a text field: Electron shows no menu by
// default. Places with their own menu (the circuit, Monaco) prevent the event, so this does not open there.
app.on('web-contents-created',(_event,contents)=>contents.on('context-menu',(_e,params)=>{
  const f=params.editFlags||{},items=params.isEditable?[{role:'cut',label:'잘라내기',enabled:!!f.canCut},{role:'copy',label:'복사',enabled:!!f.canCopy},{role:'paste',label:'붙여넣기',enabled:!!f.canPaste},{type:'separator'},{role:'selectAll',label:'모두 선택'}]:params.selectionText?.trim()?[{role:'copy',label:'복사'}]:[];
  if(items.length)Menu.buildFromTemplate(items).popup({window:BrowserWindow.fromWebContents(contents)||undefined});
}));
app.whenReady().then(()=>{
  // The default Electron menu stays active while hidden and steals F11 (full screen), Ctrl+R (reload) and Ctrl+W;
  // the renderer owns every shortcut (편집 → 단축키 설정), so remove it.
  Menu.setApplicationMenu(null);
  updaterReady=updater.init().catch(error=>updater.set('error',{message:'업데이트 설정을 읽지 못했습니다: '+error.message}));
  // New releases are also noticed while the IDE is in use: when any of its windows comes to the front or the PC wakes.
  app.on('browser-window-focus',()=>updater.wake());powerMonitor.on('resume',()=>updater.wake());
  // E2E in the background (test profile and CIRCUIT_LAB_TEST_BACKGROUND=1): windows stay hidden but keep rendering, in the
  // dark theme, so a test run does not take over the screen.
  const testBackground=!!process.env.CIRCUIT_LAB_TEST_PROFILE&&process.env.CIRCUIT_LAB_TEST_BACKGROUND==='1';
  if(testBackground)nativeTheme.themeSource='dark';
  win=new BrowserWindow({icon:path.join(__dirname,'icons/stm-simulator.ico'),...(startScreen?START_SIZE:WORK_SIZE),minWidth:900,minHeight:560,show:process.env.CIRCUIT_LAB_SMOKE!=='1'&&!testBackground,backgroundColor:nativeTheme.shouldUseDarkColors?'#202020':'#f3f3f3',title:'STM Simulator',webPreferences:{preload:path.join(__dirname,'preload.cjs'),additionalArguments:startScreen?['--stm-start-screen']:[],contextIsolation:true,nodeIntegration:false,sandbox:true,backgroundThrottling:!testBackground}});
  win.setMenuBarVisibility(false);
  // Only the renderer's own panel windows (popout.js: a blank page named stm-unit-<panel>) may open; the panel DOM is moved into it.
  win.webContents.setWindowOpenHandler(({url,frameName})=>(url===''||url==='about:blank')&&/^stm-unit-\w+$/.test(frameName)?{action:'allow',overrideBrowserWindowOptions:{icon:path.join(__dirname,'icons/stm-simulator.ico'),show:!testBackground,autoHideMenuBar:true,minWidth:320,minHeight:240,backgroundColor:nativeTheme.shouldUseDarkColors?'#202020':'#f3f3f3',webPreferences:{sandbox:true,contextIsolation:true,nodeIntegration:false}}}:{action:'deny'});
  win.webContents.on('did-create-window',child=>{child.setMenu(null);child.webContents.on('will-navigate',e=>e.preventDefault());child.webContents.setWindowOpenHandler(()=>({action:'deny'}));});
  win.webContents.on('will-navigate',e=>e.preventDefault());
  win.loadFile(path.join(__dirname,'../index.html'));
});
app.on('window-all-closed',()=>app.quit());
const own=event=>{if(event.sender!==win?.webContents||event.senderFrame?.parent)throw new Error('허용하지 않는 요청입니다.');};
ipcMain.handle('workspace:choose-parent',async()=>{const r=await dialog.showOpenDialog(win,{title:'프로젝트를 생성할 상위 폴더',defaultPath:await projects.parent().catch(()=>undefined),properties:['openDirectory','createDirectory']});if(r.canceled)return null;chosenProjectParent=r.filePaths[0];return chosenProjectParent;});
// A project folder is made in the folder the user picked, or (with `parent`) in the default / remembered one.
ipcMain.handle('workspace:create',async(event,{name,text,parent})=>{
  own(event);let target=chosenProjectParent;
  if(parent!==undefined){if(!(parent===chosenProjectParent||await projects.knownParent(parent)))throw new Error('프로젝트를 만들 폴더를 다시 선택하세요.');target=parent;}
  if(!target)throw new Error('저장할 상위 폴더를 먼저 선택하세요.');
  const created=await workspace.createWorkspace(target,name,text);await nativeIde.closeTerminal();workspaceState=created;
  if(parent!==undefined){await projects.setParent(target);await projects.record(created.directory,projectInfo(text));}
  return workspaceState.directory;
});
const openFolder=async directory=>{const opened=await workspace.openWorkspace(directory);await nativeIde.closeTerminal();workspaceState=opened.state;await projects.record(workspaceState.directory,projectInfo(opened.text));return {text:opened.text,directory:workspaceState.directory};};
ipcMain.handle('workspace:open',async()=>{const r=await dialog.showOpenDialog(win,{title:'STM Simulator 프로젝트 폴더 열기',defaultPath:await projects.parent().catch(()=>undefined),properties:['openDirectory']});if(r.canceled)return null;return openFolder(r.filePaths[0]);});
// Feature 68: the start screen. A folder is opened by its path only when it is one of the list's.
ipcMain.handle('workspace:defaults',async event=>{own(event);return projects.defaults();});
ipcMain.handle('workspace:recent',async event=>{own(event);return projects.recent();});
ipcMain.handle('workspace:forget',async(event,directory)=>{own(event);await projects.forget(String(directory));return projects.recent();});
ipcMain.handle('workspace:open-recent',async(event,directory)=>{own(event);if(!await projects.has(directory))throw new Error('최근 프로젝트 목록에 없는 폴더입니다.');return openFolder(directory);});
// The files of the open folder that another program changed; the folder read again; the app's content written over it.
ipcMain.handle('workspace:check',async event=>{own(event);return workspace.checkWorkspace(workspaceState);});
ipcMain.handle('workspace:reload',async event=>{own(event);if(!workspaceState)return null;const opened=await workspace.openWorkspace(workspaceState.directory);workspaceState=opened.state;return {text:opened.text,directory:workspaceState.directory};});
ipcMain.handle('workspace:overwrite',async(event,text)=>{own(event);return workspace.forceWorkspace(workspaceState,text);});
ipcMain.handle('workspace:save',async(_event,text)=>workspace.saveWorkspace(workspaceState,text));
ipcMain.handle('workspace:clear',async event=>{if(event.sender!==win?.webContents||event.senderFrame?.parent)throw new Error('허용하지 않는 요청입니다.');workspaceState=null;await nativeIde.closeTerminal();});
ipcMain.handle('firmware:import',async(_event,folder)=>{
  const result=await dialog.showOpenDialog(win,{title:folder?'Cube 프로젝트 루트 폴더 선택':'.ioc, main.c와 필요한 .c/.h 선택',properties:folder?['openDirectory']:['openFile','multiSelections'],...(!folder?{filters:[{name:'Cube 소스와 설정',extensions:['ioc','c','h','s','ld']}]}:{})});
  if(result.canceled)return null;
  let paths=result.filePaths;
  if(folder){
    const root=paths[0];paths=[];
    // The project's own sources with their folders (Core/Src, Core/Inc, user folders); the SDK (Drivers, Middlewares),
    // build output and IDE folders are left out: the app builds with its own SDK copy.
    const SKIP=new Set(['drivers','middlewares','debug','release','build','.git','.settings','.metadata','node_modules']),relativeOf=new Map();
    const walk=async(directory,relative,depth)=>{let entries;try{entries=await fs.readdir(directory,{withFileTypes:true});}catch(error){if(error.code==='ENOENT')return;throw error;}
      for(const entry of entries){const rel=relative?relative+'/'+entry.name:entry.name;
        if(entry.isDirectory()){if(depth<6&&!SKIP.has(entry.name.toLowerCase())&&/^[A-Za-z0-9_][\w.-]{0,40}$/.test(entry.name))await walk(path.join(directory,entry.name),rel,depth+1);continue;}
        if(!entry.isFile())continue;
        // The project's *_hal_conf.h is kept: its HSE_VALUE (8 MHz ST-LINK clock on a NUCLEO) drives the ARM build; the SDK template says 25 MHz.
        // Also the project's startup code (Core/Startup/startup_….s) and its linker script in the root (…_FLASH.ld).
        if((relative?/\.(c|h|s)$/:/\.(ioc|c|h|ld)$/).test(entry.name)&&/^[A-Za-z0-9_][\w.-]{0,70}$/.test(entry.name)&&!['syscalls.c','sysmem.c','system_stm32f4xx.c','system_stm32f1xx.c'].includes(entry.name)){const full=path.join(directory,entry.name);paths.push(full);relativeOf.set(full,rel);}}
    };
    await walk(root,'',0);
    if(paths.length>121)throw new Error(`소스 파일이 ${paths.length}개입니다. 프로젝트 폴더의 .c/.h는 120개까지 가져옵니다(Drivers·Middlewares·빌드 폴더 제외).`);
    const files=[];let total=0;
    for(const filename of paths){const stat=await fs.stat(filename);total+=stat.size;if(total>1000000)throw new Error('소스는 합계 1 MB 이하여야 합니다.');files.push({name:relativeOf.get(filename),text:await fs.readFile(filename,'utf8')});}
    if(!files.length)throw new Error('이 폴더에서 .ioc나 .c/.h 소스를 찾지 못했습니다.');
    return files;
  }
  if(!paths.length||paths.length>121)throw new Error('소스 파일 1~121개를 선택하세요.');
  const files=[];let total=0;
  for(const filename of paths){if(!/\.(ioc|c|h)$/.test(filename))throw new Error('.ioc 및 .c/.h 파일만 읽을 수 있습니다.');const stat=await fs.stat(filename);total+=stat.size;if(total>1000000)throw new Error('소스는 합계 1 MB 이하로 선택하세요.');files.push({name:path.basename(filename),text:await fs.readFile(filename,'utf8')});}
  return files;
});
ipcMain.handle('project:save',async(_event,text)=>{
  if(typeof text!=='string'||Buffer.byteLength(text)>12_000_000)throw new Error('회로 파일이 너무 큽니다.');
  JSON.parse(text);
  const result=await dialog.showSaveDialog(win,{title:'회로 저장',defaultPath:'my-circuit.stm32lab',filters:[{name:'STM Simulator',extensions:['stm32lab']}]});
  if(result.canceled)return null;
  await fs.writeFile(result.filePath,text,'utf8');return result.filePath;
});
ipcMain.handle('preferences:export',async(event,text)=>{
  if(event.sender!==win?.webContents||event.senderFrame?.parent||typeof text!=='string'||Buffer.byteLength(text)>4000000)throw new Error('IDE 설정 내보내기 요청을 확인하세요.');
  const {validatePreferences}=await import('../src/ide-preferences.js');const preferences=validatePreferences(JSON.parse(text));
  const result=await dialog.showSaveDialog(win,{title:'IDE 설정 내보내기',defaultPath:'stm-ide-settings.json',filters:[{name:'IDE 설정',extensions:['json']}]});
  if(result.canceled)return null;await fs.writeFile(result.filePath,JSON.stringify(preferences,null,2),'utf8');return result.filePath;
});
ipcMain.handle('colorscheme:export',async(event,text)=>{
  if(event.sender!==win?.webContents||event.senderFrame?.parent||typeof text!=='string'||Buffer.byteLength(text)>500000)throw new Error('Colorscheme 내보내기 요청을 확인하세요.');
  const {validateEditorTheme}=await import('../src/colorscheme.js');const data=JSON.parse(text),theme=validateEditorTheme(data);
  const result=await dialog.showSaveDialog(win,{title:'Colorscheme 내보내기',defaultPath:'colorscheme.json',filters:[{name:'Monaco colorscheme',extensions:['json']}]});
  if(result.canceled)return null;await fs.writeFile(result.filePath,JSON.stringify({name:typeof data.name==='string'?data.name.slice(0,50):'Colorscheme',...theme},null,2),'utf8');return result.filePath;
});
// The circuit-file window opens in the folder a file was last taken from (projects.cjs importFolder).
const pickCircuitFiles=async many=>{
  const result=await dialog.showOpenDialog(win,{title:many?'가져올 회로 파일 선택 (여러 개 선택 가능)':'회로 불러오기',defaultPath:await projects.importFolder().catch(()=>undefined),properties:many?['openFile','multiSelections']:['openFile'],filters:[{name:'STM Simulator',extensions:['stm32lab','json']}]});
  if(result.canceled||!result.filePaths.length)return null;
  await projects.setImportFolder(path.dirname(result.filePaths[0])).catch(()=>{});
  return result.filePaths;
};
const readCircuitFile=async file=>{const stat=await fs.stat(file);if(stat.size>12_000_000)throw new Error('12 MB 이하의 회로 파일만 열 수 있습니다.');return fs.readFile(file,'utf8');};
ipcMain.handle('project:open',async()=>{const files=await pickCircuitFiles(false);return files?readCircuitFile(files[0]):null;});
// Several circuit files at once (the start screen): each with its file name; one that cannot be read carries the reason.
const IMPORT_LIMIT=50;
ipcMain.handle('project:open-many',async event=>{
  own(event);const files=await pickCircuitFiles(true);if(!files)return null;
  if(files.length>IMPORT_LIMIT)throw new Error(`한 번에 ${IMPORT_LIMIT}개까지 가져올 수 있습니다.`);
  const out=[];for(const file of files){const name=path.basename(file);try{out.push({name,text:await readCircuitFile(file)});}catch(e){out.push({name,error:e.message});}}
  return out;
});
ipcMain.handle('waveform:export',async(_event,text)=>{
  if(typeof text!=='string'||Buffer.byteLength(text)>2_000_000||!text.startsWith('time_ms,'))throw new Error('파형 데이터가 올바르지 않습니다.');
  const result=await dialog.showSaveDialog(win,{title:'파형 CSV 저장',defaultPath:'stm-simulator-waveform.csv',filters:[{name:'CSV',extensions:['csv']}]});
  if(result.canceled)return null;await fs.writeFile(result.filePath,text,'utf8');return result.filePath;
});

ipcMain.handle('firmware:open-elf',async event=>{
  if(event.sender!==win?.webContents||event.senderFrame?.parent)throw new Error('허용하지 않는 요청입니다.');
  const result=await dialog.showOpenDialog(win,{title:'펌웨어 ELF 열기',properties:['openFile'],filters:[{name:'ARM ELF 펌웨어',extensions:['elf','axf','out']}]});
  if(result.canceled)return null;const file=result.filePaths[0],stat=await fs.stat(file);if(!stat.isFile()||stat.size>16_000_000)throw new Error('16 MB 이하의 ELF 파일을 선택하세요.');
  const data=await fs.readFile(file);if(data.length<52||data.readUInt32BE(0)!==0x7f454c46)throw new Error('ELF 형식의 펌웨어 파일이 아닙니다.');
  return {name:path.basename(file),bytes:new Uint8Array(data)};
});
// The Pinout settings as a CubeMX .ioc (src/ioc-export.js writes the text; it is checked to be an .ioc the app reads).
ipcMain.handle('firmware:export-ioc',async(_event,text,name)=>{
  if(typeof text!=='string'||text.length>500000||!text.startsWith('#MicroXplorer Configuration settings'))throw new Error('.ioc 내용을 확인하세요.');
  const {importIoc}=await import('../src/mcu-config.js');importIoc(text);
  const base=typeof name==='string'&&/^[\w가-힣][\w가-힣 .-]{0,60}$/.test(name)?name:'project';
  const result=await dialog.showSaveDialog(win,{title:'CubeMX .ioc로 내보내기',defaultPath:base+'.ioc',filters:[{name:'STM32CubeMX 설정',extensions:['ioc']}]});
  if(result.canceled)return null;await fs.writeFile(result.filePath,text,'utf8');return result.filePath;
});
ipcMain.handle('firmware:export-main',async(_event,text)=>{
  if(typeof text!=='string'||text.length>300000)throw new Error('main.c는 300,000자 이하로 저장하세요.');
  const result=await dialog.showSaveDialog(win,{title:'HAL main.c 저장',defaultPath:'main.c',filters:[{name:'C 소스',extensions:['c']}]});
  if(result.canceled)return null;await fs.writeFile(result.filePath,text,'utf8');return result.filePath;
});
