// The recorder, encoders, decoders and noise of src/signals.js that moved to Rust (feature 62 stage 7) give what the
// JavaScript ones gave: the traces were recorded with the module of the version in the fixture's name.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import {replaySignals} from './signals-trace.mjs';
import * as signals from '../../src/signals.js';

const dir=new URL('../fixtures/moved-interp/',import.meta.url);
for(const file of readdirSync(dir).filter(f=>/^signals-.*\.json$/.test(f))){
 const {traces}=JSON.parse(readFileSync(new URL(file,dir),'utf8'));
 test(`${file}: ${traces.length} traces give what the JavaScript signals gave`,()=>{
  assert.ok(traces.length>0);
  for(const [n,{ops,expected}]of traces.entries())for(const [i,got]of replaySignals(signals,ops).entries())assert.equal(JSON.stringify(got),JSON.stringify(expected[i]),`trace ${n} step ${i}: ${JSON.stringify(ops[i]).slice(0,200)}`);
 });
}
test('an I2C device that fails while it answers leaves no transaction behind',()=>{
 assert.throws(()=>signals.encodeI2c(0,{bytes:[1,2],drivers:['master','master'],ackFn:()=>{throw new Error('device');}}),/device/);
 const inner=[];
 const outer=signals.encodeI2c(0,{bytes:[0xa0,0x12],drivers:['master','master'],ackFn:i=>{if(!i)inner.push(signals.encodeI2c(500,{bytes:[0x42],drivers:['master']}));return true;}});
 assert.deepEqual([outer.seen,outer.acks,inner[0].seen],[[0xa0,0x12],[true,true],[0x42]]);
 assert.deepEqual(outer,signals.encodeI2c(0,{bytes:[0xa0,0x12],drivers:['master','master']}));
});
