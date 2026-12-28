import test from 'node:test';
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import path from 'node:path';

const require=createRequire(import.meta.url);
const {installPlan}=require('../../scripts/desktop.cjs');
const manifest=require('../../desktop/tool-manifest.json');
// Downloading, checking and unpacking them is tested in rust/stm-desktop/tests/install.rs.

test('the plan lists only missing tools, in install order, with sizes and hosts',()=>{
 const all={armGcc:'g',armGdb:'d',cube:'c',cubeF1:'f',fsp:'r',openocd:'o',clangd:'l'};
 assert.deepEqual(installPlan(all),[]);
 const plan=installPlan({...all,armGdb:'',cube:'',cubeF1:'',fsp:'',clangd:''});
 assert.deepEqual(plan.map(p=>p.id),['gcc','cube','cubeF1','fsp','clangd']);
 assert.equal(plan.find(p=>p.id==='fsp').source,'github.com/renesas');
 assert.ok(plan.every(p=>p.bytes>0&&p.label&&p.source));
 assert.equal(plan[0].source,'github.com');
});

test('the pinned manifest covers the HAL, CMSIS device and CMSIS core files the ARM build uses',()=>{
 const paths=manifest.sources.flatMap(s=>s.files.map(f=>path.posix.join(s.into,f.path)));
 for(const needed of ['Drivers/STM32F4xx_HAL_Driver/Inc/stm32f4xx_hal.h','Drivers/STM32F4xx_HAL_Driver/Inc/stm32f4xx_hal_conf_template.h','Drivers/STM32F4xx_HAL_Driver/Src/stm32f4xx_hal_gpio.c',
  'Drivers/CMSIS/Device/ST/STM32F4xx/Include/stm32f446xx.h','Drivers/CMSIS/Device/ST/STM32F4xx/Source/Templates/system_stm32f4xx.c','Drivers/CMSIS/Device/ST/STM32F4xx/Source/Templates/gcc/startup_stm32f446xx.s','Drivers/CMSIS/Include/core_cm4.h'])
  assert.ok(paths.includes(needed),needed);
 assert.ok(manifest.sources.every(s=>/^[0-9a-f]{40}$/.test(s.commit)&&s.files.every(f=>/^[0-9a-f]{64}$/.test(f.sha256))));
});

test('the STM32CubeF1 manifest covers the files the NUCLEO-F103RB ARM build uses',()=>{
 const f1=require('../../desktop/tool-manifest-f1.json'),paths=f1.sources.flatMap(s=>s.files.map(f=>path.posix.join(s.into,f.path)));
 for(const needed of ['Drivers/STM32F1xx_HAL_Driver/Inc/stm32f1xx_hal.h','Drivers/STM32F1xx_HAL_Driver/Inc/stm32f1xx_hal_conf_template.h','Drivers/STM32F1xx_HAL_Driver/Src/stm32f1xx_hal_gpio_ex.c',
  'Drivers/CMSIS/Device/ST/STM32F1xx/Include/stm32f103xb.h','Drivers/CMSIS/Device/ST/STM32F1xx/Source/Templates/system_stm32f1xx.c','Drivers/CMSIS/Device/ST/STM32F1xx/Source/Templates/gcc/startup_stm32f103xb.s','Drivers/CMSIS/Include/core_cm3.h'])
  assert.ok(paths.includes(needed),needed);
 assert.ok(f1.sources.every(s=>/^[0-9a-f]{40}$/.test(s.commit)&&s.files.every(f=>/^[0-9a-f]{64}$/.test(f.sha256))));
});
