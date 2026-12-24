// The I2C / SPI device models that moved to Rust (feature 62 stage 7: device-buses.js, catalog-buses.js, lcd.js,
// ds3231.js) answer and show what the JavaScript ones did: the traces were recorded with the modules of the version in
// the fixture's name. The clock starts at the PC's local time, so the time zone is the one of the recording.
process.env.TZ='Asia/Seoul';
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import {replayDevices} from './devices-trace.mjs';
import {DeviceBuses} from '../../src/device-buses.js';
import {LCDController} from '../../src/lcd.js';
import * as ds3231 from '../../src/ds3231.js';

const dir=new URL('../fixtures/moved-interp/',import.meta.url);
for(const file of readdirSync(dir).filter(f=>/^devices-.*\.json$/.test(f))){
 const {traces}=JSON.parse(readFileSync(new URL(file,dir),'utf8'));
 test(`${file}: ${traces.length} traces give what the JavaScript devices gave`,()=>{
  assert.ok(traces.length>0);
  for(const [n,{ops,expected}]of traces.entries())for(const [i,got]of replayDevices({DeviceBuses,LCDController,ds3231},ops).entries())assert.equal(JSON.stringify(got)??null,JSON.stringify(expected[i])??null,`trace ${n} step ${i}: ${JSON.stringify(ops[i]).slice(0,200)}`);
 });
}
