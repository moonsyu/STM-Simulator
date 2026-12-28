// Feature 54: the optimisation level chosen in 편집 → 설정 → 빌드 수준 is the -O flag of the ARM GCC build, for each
// build configuration, on STM32 and FPB-RA6E1 projects. Both configurations build with -O0 unless the project says
// otherwise (Release was -Os before 1.62.1).
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs/promises';
import os from 'node:os';
import path from 'node:path';
import {createRequire} from 'node:module';
import {applyHalExample} from '../../src/hal-examples.js';
import {blankProject,projectForBoard,validateProject} from '../../src/project.js';
import {RA_EXAMPLES} from '../../src/ra-examples.js';
import {BUILD_LEVELS} from '../../src/build-level.js';
import {FirmwareSession} from '../../src/firmware-session.js';

const require=createRequire(import.meta.url),{prepareBuild,build,detectTools}=require('../../scripts/desktop.cjs');
const tools=await detectTools({armGcc:process.env.ARM_GCC||''});
const skip=!(tools.armGcc&&tools.cube&&tools.cubeF1)&&!process.env.CI_REQUIRE_TOOLCHAIN&&'ARM GCC / STM32CubeF4·F1 not installed';
const levels=(p,optimization)=>validateProject({...p,ide:{breakpoints:[],watches:[],native:{target:'arm',configuration:'Release',optimization}}});
const optimisation=plan=>plan.flags.filter(f=>/^-O/.test(f));

test('the -O flag of a build is the level of its configuration; -O0 without a choice',{skip,timeout:600000},async()=>{
 const root=await fs.mkdtemp(path.join(os.tmpdir(),'build-level-'));
 try{
  const ra=RA_EXAMPLES.find(e=>e.id==='ra_blink');
  const cases=[['F446RE',applyHalExample(blankProject(),'blink')],['F103RB',applyHalExample(projectForBoard('nucleo-f103rb'),'blink')]];
  if(tools.fsp)cases.push(['FPB-RA6E1',validateProject({...projectForBoard('fpb-ra6e1'),mcu:ra.mcu(),code:ra.code})]);
  for(const [board,p]of cases){
   for(const configuration of ['Debug','Release'])assert.deepEqual(optimisation(await prepareBuild({project:p,tools,root,target:'arm',configuration})),['-O0'],`${board} ${configuration}: -O0 by default`);
   const chosen=levels(p,{Debug:'-Og',Release:'-Os'});
   assert.deepEqual(optimisation(await prepareBuild({project:chosen,tools,root,target:'arm',configuration:'Debug'})),['-Og'],board);
   const release=await prepareBuild({project:chosen,tools,root,target:'arm',configuration:'Release'});
   assert.deepEqual(optimisation(release),['-Os'],board);
   // Every unit is compiled with it, and the firmware still runs on the emulator.
   for(const unit of release.units)assert.ok(unit.arguments.includes('-Os')&&!unit.arguments.includes('-O0'),`${board}: ${path.basename(unit.arguments.at(-1))}`);
   const small=await build(release),elf=new Uint8Array(await fs.readFile(small.elf));
   const s=new FirmwareSession(chosen,{elf});for(let t=20;t<=200;t+=20)s.tick(t);
   assert.ok(!s.result?.fault,`${board}: the -Os build runs`);
  }
  // Every level of the list builds (F446RE blink).
  const [,blink]=cases[0];
  for(const {flag}of BUILD_LEVELS){
   const plan=await prepareBuild({project:levels(blink,{Release:flag}),tools,root,target:'arm',configuration:'Release'});
   assert.deepEqual(optimisation(plan),[flag]);
   assert.ok((await fs.stat((await build(plan)).elf)).size>0,flag);
  }
 }finally{await fs.rm(root,{recursive:true,force:true});}
});

// Feature 61: the compiled SDK sources of earlier builds are taken again (rust/stm-desktop/src/objects.rs). What is
// flashed must be what a build from nothing gives, also after a header the SDK reads was changed and changed back.
test('a build that takes the compiled SDK of an earlier one gives the same firmware',{skip,timeout:600000},async()=>{
 const root=await fs.mkdtemp(path.join(os.tmpdir(),'build-again-'));
 const firmware=async p=>{let text='';const plan=await prepareBuild({project:p,tools,root,target:'arm',configuration:'Debug'}),r=await build(plan,{onOutput:t=>text+=t});return {bin:(await fs.readFile(path.join(r.directory,'firmware.bin'))).toString('hex'),text:text.replaceAll(r.directory,'@').replaceAll(JSON.stringify(r.directory).slice(1,-1),'@'),left:(await fs.readdir(r.directory)).filter(f=>/\.(d|tmp)$/.test(f))};};
 try{
  const ra=RA_EXAMPLES.find(e=>e.id==='ra_blink');
  for(const [board,p,sdk]of [['F446RE',applyHalExample(blankProject(),'blink'),[tools.cube,'STM32F4xx','stm32f4xx']],['F103RB',applyHalExample(projectForBoard('nucleo-f103rb'),'blink'),[tools.cubeF1,'STM32F1xx','stm32f1xx']],...(tools.fsp?[['FPB-RA6E1',validateProject({...projectForBoard('fpb-ra6e1'),mcu:ra.mcu(),code:ra.code})]]:[])]){
   const first=await firmware(p),again=await firmware(p);
   assert.equal(again.bin,first.bin,board);assert.equal(again.text,first.text,`${board}: the build output`);assert.deepEqual(again.left,[],board);
   if(!sdk)continue;
   // The project's own HAL configuration is read by every driver: HAL_Init takes the SysTick priority from it.
   const [cube,folder,prefix]=sdk,name=`${prefix}_hal_conf.h`,template=await fs.readFile(path.join(cube,`Drivers/${folder}_HAL_Driver/Inc/${prefix}_hal_conf_template.h`),'utf8');
   const own=priority=>({...p,firmware:{...p.firmware,files:[{name,text:template.replace(/(#define\s+TICK_INT_PRIORITY\s+).*/,`$1${priority}U`)}]}});
   const low=await firmware(own(14)),high=await firmware(own(3)),back=await firmware(own(14));
   assert.notEqual(low.bin,high.bin,`${board}: the drivers follow the changed header`);
   assert.equal(back.bin,low.bin,board);
  }
 }finally{await fs.rm(root,{recursive:true,force:true});}
});
