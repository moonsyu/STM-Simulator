// The model of each catalog part, moved to Rust (feature 62 stage 7: catalog-model.js), is what the JavaScript made.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {modelsOf} from './catalog-model-trace.mjs';
import {physicalToModel} from '../../src/catalog-model.js';

const {models}=JSON.parse(readFileSync(new URL('../fixtures/moved-interp/catalog-model-1.63.79.json',import.meta.url),'utf8'));
test(`${Object.keys(models).length} catalog parts become the models they did`,async()=>{
 const got=await modelsOf(file=>import('../../src/'+file));assert.deepEqual(Object.keys(got),Object.keys(models));
 for(const [type,model]of Object.entries(models))assert.deepEqual(got[type],model,type);
});
test('a setting changed while the program runs is read from the part itself, and a circuit without catalog parts stays as it is',()=>{
 const part={id:'d',type:'ref_ldr_module_3',lux:100},project={components:[part],wires:[]},model=physicalToModel(project);
 part.lux=900;assert.equal(model.components[0].lux,900);project.wires.push({id:'w',from:'part:d:p1',to:'signal:PA0'});assert.equal(model.wires.length,1);
 assert.equal(physicalToModel(model),model);const basic={components:[{id:'r',type:'resistor'}],wires:[]};assert.equal(physicalToModel(basic),basic);
});
