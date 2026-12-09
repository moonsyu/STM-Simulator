// Feature 72: a project folder the app writes configures and builds with CMake (as CLion does), with the app's own
// tools. Needs a CMake and a Ninja named by STM_CMAKE and STM_NINJA (CLion's own: plugins/cmake/bin/cmake/win/x64/bin/cmake.exe
// and bin/ninja/win/x64/ninja.exe), ARM GCC and the STM32Cube SDKs in %LOCALAPPDATA%/STM-Simulator-Tools; skipped otherwise.
import test from 'node:test';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import fs from 'node:fs/promises';
import path from 'node:path';
import os from 'node:os';
import {execFileSync} from 'node:child_process';
import {blankProject,validateProject} from '../../src/project.js';
import {applyHalExample} from '../../src/hal-examples.js';

const require=createRequire(import.meta.url),workspace=require('../../desktop/workspace.cjs');
const cmake=process.env.STM_CMAKE,ninja=process.env.STM_NINJA,tools=path.join(process.env.LOCALAPPDATA||'','STM-Simulator-Tools');
const ready=!!cmake&&!!ninja&&await fs.stat(path.join(tools,'STM32CubeF4')).then(()=>true,()=>false)&&await fs.stat(path.join(tools,'STM32CubeF1')).then(()=>true,()=>false);

test('project folders build with CMake: blank and example projects of both NUCLEO boards',{skip:ready?false:'STM_CMAKE, STM_NINJA or the tools of the app are not there',timeout:600000},async()=>{
 const base=await fs.mkdtemp(path.join(os.tmpdir(),'stm-cmake-'));
 try{
  for(const [name,family,boardId,example] of [['f103-blank','STM32F103RB','nucleo-f103rb',null],['f446-blank','STM32F446RE','nucleo-f446re',null],['f103-led','STM32F103RB','nucleo-f103rb','ref_led_tht_2'],['f446-uart','STM32F446RE','nucleo-f446re','uart'],['f446-can','STM32F446RE','nucleo-f446re','can_loopback']]){
   let p={...blankProject(family),boardId};if(example)p=applyHalExample(p,example);p.name=name;
   const state=await workspace.createWorkspace(base,name,JSON.stringify(validateProject(p))),build=path.join(state.directory,'cmake-build-debug');
   const run=args=>execFileSync(cmake,args,{stdio:'pipe',encoding:'utf8'});
   try{run(['-S',state.directory,'-B',build,'-G','Ninja','-DCMAKE_MAKE_PROGRAM='+ninja,'-DCMAKE_BUILD_TYPE=Debug']);const out=run(['--build',build]);assert.equal((out.match(/warning:/g)||[]).length,0,name+': no warnings');}
   catch(e){assert.fail(name+': '+String(e.stdout||'')+String(e.stderr||e.message));}
   assert.ok((await fs.stat(path.join(build,name+'.elf'))).size>100000,name+'.elf');
  }
 }finally{await fs.rm(base,{recursive:true,force:true});}
});
