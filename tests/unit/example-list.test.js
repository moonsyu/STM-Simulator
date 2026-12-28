// The example list is worked out in Rust in one call (feature 61): it must say of every example what the example says.
import test from 'node:test';
import assert from 'node:assert/strict';
import {allHalExamples,f1Unavailable,halExample,halExampleList} from '../../src/hal-examples.js';
import {searchHalExamples} from '../../src/hal-example-search.js';

test('the example list agrees with the examples',()=>{
 const own=Object.keys(allHalExamples()).map(id=>{const p=halExample(id);return {id,native:p.ide?.native?.target==='arm',f1:!f1Unavailable(p).length};});
 assert.deepEqual(halExampleList(),own);
 assert.deepEqual(searchHalExamples('','STM32F446RE').map(r=>r.id),own.map(r=>r.id));
 assert.deepEqual(searchHalExamples('','STM32F103RB').map(r=>r.id),own.filter(r=>r.f1).map(r=>r.id));
});
