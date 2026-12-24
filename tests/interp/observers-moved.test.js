// The parts that watch the circuit and moved to Rust (feature 62 stage 7: sensors.js, passive-buzzer.js,
// device-motion.js, catalog-motion.js, catalog-singlewire.js, button-bounce.js) read what the JavaScript ones did: the
// traces were recorded with the modules of the version in the fixture's name.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import {replayObservers} from './observers-trace.mjs';
import {UltrasonicSignals} from '../../src/sensors.js';
import {PassiveBuzzers} from '../../src/passive-buzzer.js';
import {MotionDevices,modulePowered} from '../../src/device-motion.js';
import {CatalogMotion} from '../../src/catalog-motion.js';
import {CatalogSingleWire} from '../../src/catalog-singlewire.js';
import {ButtonBounce} from '../../src/button-bounce.js';

const dir=new URL('../fixtures/moved-interp/',import.meta.url),M={UltrasonicSignals,PassiveBuzzers,MotionDevices,modulePowered,CatalogMotion,CatalogSingleWire,ButtonBounce};
for(const file of readdirSync(dir).filter(f=>/^observers-.*\.json$/.test(f))){
 const {traces}=JSON.parse(readFileSync(new URL(file,dir),'utf8'));
 test(`${file}: ${traces.length} traces give what the JavaScript modules gave`,()=>{
  assert.ok(traces.length>0);
  for(const [n,{ops,expected}]of traces.entries())for(const [i,got]of replayObservers(M,ops).entries())assert.equal(JSON.stringify(got)??null,JSON.stringify(expected[i])??null,`trace ${n} step ${i}: ${JSON.stringify(ops[i]).slice(0,200)}`);
 });
}
