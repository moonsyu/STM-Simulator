// The project explorer: the project files with the generated and SDK files around them. Puts on ide: generatedFiles,
// projectRows, buildFilesView.
import {rustCall} from '../rust-core.js';
import {sourceFiles} from '../source-files.js';
import {esc} from '../render.js';
import {$} from '../common.js';
import {buildEnvironment,prefixOf,startupOf,HAL_MODULES} from '../build-environment.js';
import {generatedSources} from '../peripheral-files.js';
import {editedLabel} from '../project-overrides.js';
import {exportProjectIoc,iocName} from '../ioc-export.js';
import {generateRaFiles} from '../ra-generator.js';

export function setupProjectTree(ide){
  const {o,editor}=ide;
  // CubeIDE's Core/Src and Startup files the ARM build uses besides the project's own sources (read only): the added
  // handlers / system calls / heap, and the SDK's system and startup files (unless the project has its own).
  // What the build adds: the STM32 environment (it.c, syscalls.c, sysmem.c) or, for an FSP project, the RASC-style files.
  function generatedFiles(){const p=o.getProject();if(p.firmware?.mode==='fsp'&&p.mcu){try{return Object.entries(generateRaFiles(p.mcu,{board:{fspBoard:true}})).map(([file,text])=>({file,text}));}catch{return [];}}if(!(p.firmware?.mode==='hal'&&p.mcu))return [];
    // The .ioc of the Pinout as it is now (what ".ioc로 내보내기" saves): shown, and changed through the Pinout.
    let ioc=[];try{ioc=[{file:iocName(p.name)+'.ioc',text:exportProjectIoc(p.mcu,p.name)}];}catch{/* a Pinout with open problems has no .ioc yet */}
    // The peripheral .c/.h pairs the project includes (peripheral-files.js), where CubeIDE keeps them.
    const pairs=generatedSources(p).map(f=>({file:`Core/${f.name.endsWith('.h')?'Inc':'Src'}/${f.name}`,text:f.text}));
    return [...buildEnvironment(p).files,...pairs,...ioc];}
  // The rows of the CubeIDE tree: {kind: 'own' | 'gen' | 'sdk', file, label}. `file` is what opens (a project source
  // name, a generated view, a path under the SDK); `label` is the path CubeIDE shows it at.
  const treeOpen=new Set(['Core','Core/Inc','Core/Src','Core/Startup','src','ra_gen']);
  function includePaths(p){const prefix=prefixOf(p.mcu.family),series=prefix.toUpperCase().replace('XX','xx');return ['Core/Inc',`Drivers/${series}_HAL_Driver/Inc`,`Drivers/${series}_HAL_Driver/Inc/Legacy`,`Drivers/CMSIS/Device/ST/${series}/Include`,'Drivers/CMSIS/Include'];}
  function projectRows(p){
    const family=p.mcu.family,prefix=prefixOf(family),series=prefix.toUpperCase().replace('XX','xx'),hal=`Drivers/${series}_HAL_Driver`,device='Drivers/CMSIS/Device/ST/'+series,base=n=>n.split('/').at(-1);
    const files=sourceFiles(p),ownBase=new Set(files.map(f=>base(f.name))),folder=p.firmware?.mainFolder;
    // A project file without a folder sits where CubeIDE would keep it.
    const place=name=>name.includes('/')||folder?name:/\.(h|hpp)$/.test(name)?'Core/Inc/'+name:/\.s$/.test(name)?'Core/Startup/'+name:/\.ld$/.test(name)?name:'Core/Src/'+name;
    const generatedAll=generatedFiles(),provided=new Set([...generatedAll.map(g=>g.file),`Core/Inc/${prefix}_hal_conf.h`,`Core/Src/system_${prefix}.c`,`Core/Startup/${startupOf(family)}`,...(HAL_MODULES[family]||[]).flatMap(m=>[`${hal}/Src/${prefix}_${m}.c`,`${hal}/Inc/${prefix}_${m}.h`]),`${device}/Include/${prefix}.h`,`${device}/Include/system_${prefix}.h`]);
    const own=files.map(f=>({kind:'own',file:f.name,label:f.name==='main.c'?(folder||'Core/Src')+'/main.c':place(f.name),edited:f.name!=='main.c'&&editedLabel(f,provided)}));
    const gen=generatedAll.filter(g=>!ownBase.has(base(g.file))).map(g=>({kind:'gen',file:g.file,label:g.file}));
    const sdk=[];const add=(file,label=file)=>sdk.push({kind:'sdk',file,label});
    if(!ownBase.has(`${prefix}_hal_conf.h`))add(`${hal}/Inc/${prefix}_hal_conf_template.h`,`Core/Inc/${prefix}_hal_conf.h`);
    if(!ownBase.has(`system_${prefix}.c`))add(`${device}/Source/Templates/system_${prefix}.c`,`Core/Src/system_${prefix}.c`);
    if(![...ownBase].some(n=>/^startup_.*\.s$/i.test(n)))add(`${device}/Source/Templates/gcc/${startupOf(family)}`,`Core/Startup/${startupOf(family)}`);
    for(const m of HAL_MODULES[family]||[]){if(!ownBase.has(`${prefix}_${m}.c`))add(`${hal}/Src/${prefix}_${m}.c`);if(!ownBase.has(`${prefix}_${m}.h`))add(`${hal}/Inc/${prefix}_${m}.h`);}
    if(!ownBase.has(`${prefix}.h`))add(`${device}/Include/${prefix}.h`);if(!ownBase.has(`system_${prefix}.h`))add(`${device}/Include/system_${prefix}.h`);
    return [...own,...gen,...sdk];
  }
  // The rows of an FSP project's tree, as the e² studio project explorer shows it: src (hal_entry.c and the user's
  // sources), ra_gen and ra_cfg (what the configurator generates — "do not edit"), script (linker scripts) and ra (the
  // FSP sources the stacks of this project use: BSP, the r_… modules, their API and instance headers, the board).
  function raRows(p){
    const own=sourceFiles(p).map(f=>({kind:'own',file:f.name,label:f.name==='main.c'?'src/hal_entry.c':f.name.includes('/')?f.name:'src/'+f.name}));
    const gen=generatedFiles().map(g=>({kind:'gen',file:g.file,label:g.file}));
    const sdk=[],add=file=>sdk.push({kind:'sdk',file,label:file}),per=p.mcu.peripherals||{},has=re=>Object.entries(per).some(([id,q])=>re.test(id)&&q?.enabled);
    for(const n of ['bsp_delay.c','bsp_delay.h','bsp_io.c','bsp_io.h','bsp_irq.c','bsp_irq.h','bsp_clocks.c','bsp_common.c','bsp_common.h','bsp_sbrk.c'])add('ra/fsp/src/bsp/mcu/all/'+n);
    for(const n of ['startup.c','system.c'])add('ra/fsp/src/bsp/cmsis/Device/RENESAS/Source/'+n);
    for(const n of ['board.h','board_init.c','board_leds.c','board_leds.h'])add('ra/board/ra6e1_fpb/'+n);
    const modules=[['r_ioport','r_ioport_api.h',true],['r_icu','r_external_irq_api.h',Object.values(p.mcu.pins||{}).some(q=>q.function==='IRQ')],['r_sci_uart','r_uart_api.h',Object.entries(per).some(([id,q])=>/^SCI\d/.test(id)&&q?.enabled&&q.mode!=='SPI')],['r_gpt','r_timer_api.h',has(/^GPT\d/)],['r_agt','r_timer_api.h',has(/^AGT\d/)],['r_adc','r_adc_api.h',has(/^ADC\d/)],['r_iic_master','r_i2c_master_api.h',Object.entries(per).some(([id,q])=>/^IIC\d/.test(id)&&q?.enabled&&q.mode!=='SLAVE')],['r_iic_slave','r_i2c_slave_api.h',Object.entries(per).some(([id,q])=>/^IIC\d/.test(id)&&q?.enabled&&q.mode==='SLAVE')],['r_spi','r_spi_api.h',has(/^SPI\d/)],['r_sci_spi','r_spi_api.h',Object.entries(per).some(([id,q])=>/^SCI\d/.test(id)&&q?.enabled&&q.mode==='SPI')],['r_wdt','r_wdt_api.h',has(/^WDT$/)],['r_iwdt','r_wdt_api.h',has(/^IWDT$/)],['r_rtc','r_rtc_api.h',has(/^RTC$/)],['r_flash_hp','r_flash_api.h',has(/^FLASH$/)],
      ['r_elc','r_elc_api.h',has(/^ELC$/)],['r_dtc','r_transfer_api.h',Object.entries(per).some(([id,q])=>/^TRANSFER\d+$/.test(id)&&q?.enabled&&q.driver!=='DMAC')],['r_dmac','r_transfer_api.h',Object.entries(per).some(([id,q])=>/^TRANSFER\d+$/.test(id)&&q?.enabled&&q.driver==='DMAC')],['r_can','r_can_api.h',has(/^CAN0$/)]];
    const apis=new Set();
    for(const [m,api,used]of modules)if(used){add(`ra/fsp/src/${m}/${m}.c`);add(`ra/fsp/inc/instances/${m}.h`);if(!apis.has(api)){apis.add(api);add('ra/fsp/inc/api/'+api);}}
    // USB PCDC (feature 41): r_usb_basic and r_usb_pcdc as FSP lays them out (r_usb_pcdc has its driver under src/ and no
    // instance header).
    if(has(/^USB$/))for(const f of ['ra/fsp/src/r_usb_basic/r_usb_basic.c','ra/fsp/inc/instances/r_usb_basic.h','ra/fsp/inc/api/r_usb_basic_api.h','ra/fsp/src/r_usb_pcdc/src/r_usb_pcdc_driver.c','ra/fsp/inc/api/r_usb_pcdc_api.h'])add(f);
    return [...own,...gen,...sdk];
  }
  function buildFilesView(){
    const p=o.getProject(),fsp=p.firmware?.mode==='fsp'&&!!p.mcu;if(!ide.wholeTree()){$('build-file-list')?.remove();return;}
    // Feature 56: the tree is the list under "소스 파일" itself. The rows of project files answer to both names the
    // explorer has used for them (data-source, data-tree-source).
    if(!$('build-file-list'))$('file-tree').innerHTML='<div id="build-file-list"></div>';
    // Feature 14: the project as CubeIDE lays it out — the .ioc, Core/Inc, Core/Src, Core/Startup, Drivers and the
    // linker script — with the project's own files (plain) next to what the build provides (italic). Feature 45: those
    // are edited in place; an edited one is a project file (marked "수정됨"), which the build uses in its place.
    // Feature 20: an FSP project as e² studio lays it out — src, ra_gen, ra_cfg, script and ra (FSP itself).
    const rows=fsp?raRows(p):projectRows(p),ext=editor.externalFile()?.file,active=o.getSource();ide.treeLabels=new Map(rows.map(r=>[r.file,r.label]));
    // Folders and order as CubeIDE's Project Explorer shows them, the Includes node first (Rust explorer.rs).
    const root=rustCall('explorer_tree',{paths:rows.map(r=>r.label),includes:fsp?[]:includePaths(p)});
    const kindOf=n=>/\.ioc$/.test(n)?'M':/\.ld$/.test(n)?'L':/\.s$/i.test(n)?'S':/\.(h|hpp)$/.test(n)?'H':'C';
    // No notes or marks (feature 56): a file is a file, whoever wrote it. A stored copy of a generated or SDK file keeps
    // its context menu (원본으로 되돌리기).
    const fileRow=r=>{const leaf=r.label.split('/').at(-1);return r.kind==='own'
      ?`<button data-tree-source="${esc(r.file)}" data-source="${esc(r.file)}" class="tree-own${!ext&&r.file===active?' active':''}"${r.edited?' data-tree-edited':''}><span class="file-kind">${kindOf(leaf)}</span><span class="file-label">${esc(leaf)}</span></button>`
      :`<button data-build-file="${esc(r.file)}" data-build-kind="${r.kind}" class="${ext===r.file?'active':''}"><span class="file-kind">${kindOf(leaf)}</span><span class="file-label">${esc(leaf)}</span></button>`;};
    const render=node=>[...node.folders.map(child=>`<details class="tree-folder" data-tree-folder="${esc(child.path)}"${treeOpen.has(child.path)?' open':''}><summary>${esc(child.name)}</summary><div class="tree-children">${child.includes.map(dir=>`<span class="tree-include" data-tree-include="${esc(dir)}">${esc(dir)}</span>`).join('')}${render(child)}</div></details>`),...node.rows.map(i=>fileRow(rows[i]))].join('');
    $('build-file-list').innerHTML=render(root);
    for(const el of $('build-file-list').querySelectorAll('[data-tree-folder]'))el.addEventListener('toggle',()=>{if(el.open)treeOpen.add(el.dataset.treeFolder);else treeOpen.delete(el.dataset.treeFolder);});
    for(const el of $('build-file-list').querySelectorAll('[data-tree-source]'))el.onclick=()=>{o.layout.reveal('code');ide.select(el.dataset.treeSource);};
    for(const el of $('build-file-list').querySelectorAll('[data-tree-edited]'))el.oncontextmenu=e=>{e.preventDefault();ide.treeMenu(e.clientX,e.clientY,el.dataset.treeSource);};
    for(const el of $('build-file-list').querySelectorAll('[data-build-file]'))el.onclick=async()=>{
      // The .ioc opens the Pinout window, as CubeIDE opens it in the Device Configuration Tool: the settings are changed there.
      if(/\.ioc$/.test(el.dataset.buildFile)){$('pinout-open')?.click();return;}
      o.layout.reveal('code');document.querySelector('[data-tab="code"]')?.click();try{if(el.dataset.buildKind==='gen')editor.openGenerated(el.dataset.buildFile);else await editor.openSdk(el.dataset.buildFile);}catch(e){o.log(e.message,'error');}};
  }
  Object.assign(ide,{generatedFiles,projectRows,buildFilesView});
}
