// The device Docs moved to Rust in 1.63.82 (feature 62 stage 8): what the panel shows of a device, the project its example
// is applied to and what is left when it is taken out are what 1.63.78 made, by hash (tests/fixtures/docs-moved.json).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {applyDeviceExample,removeDeviceExample} from '../../src/device-assistance.js';
import {DEVICE_RECIPES,deviceDocs,deviceExamplePreview,registerCards,registerText} from '../../src/device-docs-data.js';
import {PART_DEFS} from '../../src/components.js';
import {blankProject} from '../../src/project.js';
import {activeBoard,setActiveBoard} from '../../src/pins.js';
import {docsMoved} from './helpers/docs-moved.js';

const saved=JSON.parse(readFileSync(new URL('../fixtures/docs-moved.json',import.meta.url),'utf8'));
const hash=v=>createHash('sha256').update(v).digest('hex').slice(0,16);
const now=docsMoved({applyDeviceExample,removeDeviceExample,DEVICE_RECIPES,deviceDocs,deviceExamplePreview,cards:registerCards,cardText:registerText,PART_DEFS,blankProject,hash});
for(const board of ['nucleo-f446re','nucleo-f103rb'])test('the Docs of every device as before on '+board,()=>{
 const was=activeBoard();
 try{setActiveBoard(board);for(const type of Object.keys(DEVICE_RECIPES))assert.deepEqual(now(type,board),saved[board][type],type);assert.equal(Object.keys(saved[board]).length,Object.keys(DEVICE_RECIPES).length);}
 finally{setActiveBoard(was);}
});
test('a preview of an example applied on the NUCLEO-F103RB opens (it failed before 1.63.82)',()=>{
 const was=activeBoard();
 try{
  setActiveBoard('nucleo-f103rb');const project={...blankProject('STM32F103RB'),boardId:'nucleo-f103rb'};
  project.components.push({id:'sel',type:'capacitor',name:'C1',x:800,y:350,rotation:0,span:70,...PART_DEFS.capacitor.defaults});
  const done=applyDeviceExample(project,{type:'part',id:'sel'});
  assert.match(deviceExamplePreview(done.project,'capacitor',{binding:done.binding}),/HAL_TIM_PWM_Start\(\(&htim2\), TIM_CHANNEL_1\);/);
 }finally{setActiveBoard(was);}
});
