// Feature 62 stage 6 (1.63.64): the interpreter runs on the Rust side (rust/stm-core/src/interp; src/runtime.js is its
// JavaScript side). A run of every example looks the same from outside as it did with the JavaScript interpreter:
// tests/fixtures/moved-interp holds what was recorded with that one (tests/interp/session-trace.mjs) — the steps
// counted, the time, the pins and what was printed, tick by tick.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import {exampleProjects,traceOf} from './session-trace.mjs';
import {compile} from '../../src/parser.js';
import {Runtime} from '../../src/runtime.js';
import {Runtime as Before} from '../unit/helpers/runtime-before-move.js';

const recorded=JSON.parse(fs.readFileSync(new URL('../fixtures/moved-interp/session-traces-1.63.63.json',import.meta.url),'utf8')).traces;

// An example that prints the time of day (a DS3231 set from the PC's clock) prints another one each run.
const timeless=text=>text.replace(/\d{1,2}:\d{2}:\d{2}|\d{4}-\d{2}-\d{2}/g,'#');
const clockless=t=>({...t,firstPrints:t.firstPrints.map(timeless),lastPrint:timeless(t.lastPrint)});
test('every example runs as it was recorded with the JavaScript interpreter',{timeout:900000},()=>{
 let compared=0;
 for(const [id,make]of exampleProjects()){
  let made;try{made=make();}catch{continue;}
  assert.ok(recorded[id],`${id} is not in the recording`);const was=clockless(recorded[id]);
  const now=clockless(traceOf(()=>made));
  // The first mark that differs says where a run left the recorded one.
  const at=now.marks.findIndex((mark,i)=>mark!==was.marks[i]);
  assert.deepEqual(now,was,`${id}${at>=0?` (differs by tick ${(at+1)*20})`:''}`);compared++;
 }
 assert.equal(compared,Object.keys(recorded).length);assert.ok(compared>250,`only ${compared} examples`);
});

// Sketches on the bare runtime, beside the JavaScript one: what they print, their globals, the steps and the time after
// every tick, where the debugger stops, and the errors.
const SKETCHES=[
 'int n=0;void setup(){Serial.println("start");}void loop(){n++;if(n%3==0)Serial.println(n);delay(7);}',
 'int total=0;int data[8];int mix(int a,int b){return (a*31+b)%1000;}void setup(){}void loop(){for(int i=0;i<200;i++){data[i%8]=mix(i,total);total+=data[(i+3)%8];}delay(1);}',
 'struct P{int x;int y;};struct P p={1,2};int a[3]={4,5,6};int *q;void setup(){q=&a[1];*q+=p.y;p.x=a[1]*2;Serial.println(p.x);Serial.println(String("v=")+a[1]);}void loop(){delay(50);}',
 'int n=0;void tick(){n++;}void setup(){Timer.every(5,tick);}void loop(){if(n>3){Serial.println(n);n=0;}delay(2);}',
 'float f=1.5;double d=2;void setup(){f=f*d+sqrt(16);Serial.println(f,2);Serial.println(constrain(map(5,0,10,0,100),0,40));}void loop(){delay(100);}',
 'char *names[]={"a","bc","def"};void setup(){for(int i=0;i<3;i++){Serial.println(names[i]);}int k=3;switch(k){case 1:Serial.println("one");break;case 3:Serial.println("three");default:Serial.println("after");}do{k--;}while(k>0);Serial.println(k?1:2);}void loop(){delay(10);}',
 'void setup(){pinMode(PA5,OUTPUT);}void loop(){digitalWrite(PA5,HIGH);delay(3);digitalWrite(PA5,LOW);delay(4);}',
 'int a[2];void setup(){a[2]=1;}void loop(){}',
 'void setup(){while(1){}}void loop(){}',
 'int f(int n){return f(n+1);}void setup(){f(0);}void loop(){}',
 'void setup(){int x=5;int y=x/0;}void loop(){}',
 'void setup(){nothing(1);}void loop(){}',
 'int *p;void setup(){int local=3;p=&local;}void loop(){Serial.println(*p);delay(1);}',
 'void setup(){const int k=1;k=2;}void loop(){}',
 'int g(int a,int b){return a+b;}void setup(){Serial.println(g(1));}void loop(){}'
];
function story(R,source,api={}){
 const out=[],steps=[];let error=null,r;
 try{r=new R(compile(source),{print:v=>out.push(String(v)),...api});for(let ms=0;ms<=120;ms+=4){r.tick(ms);steps.push([r.steps,r.microTime,r.time,r.finished]);}}
 catch(e){error=e.message;}
 const vars=r?Object.fromEntries(Object.keys(r.vars).filter(k=>typeof r.vars[k]==='number'&&!/^(P[A-H]\d+|A\d|D\d+|HIGH|LOW|true|false|NULL|LSBFIRST|MSBFIRST|DEC|HEX|OCT|BIN|PI)$/.test(k)).map(k=>[k,r.vars[k]])):null;
 return {out,steps,error,vars,gpio:r?JSON.stringify(r.gpio):null,location:r?.location??null,warnings:r?.warnings??null};
}
test('sketches run beside the JavaScript interpreter: output, globals, steps, time and errors are the same',()=>{
 let failed=0;
 for(const [i,source]of SKETCHES.entries()){const was=story(Before,source),now=story(Runtime,source);assert.deepEqual(now,was,`sketch ${i}`);if(was.error)failed++;}
 assert.ok(failed>=6,`${failed} sketches stop with an error`);
});
test('the debugger stops at the same places with the same call stack and variables',()=>{
 const source='int n = 0;\nint twice(int v) {\n  int r = v * 2;\n  return r;\n}\nvoid setup() {\n  n = twice(3);\n  n++;\n}\nvoid loop() {\n  delay(10);\n}';
 const walk=R=>{
  const r=new R(compile(source),{debug:{entry:true}}),seen=[];r.tick(0);
  for(const mode of ['into','into','into','over','out','over','continue']){
   seen.push([r.debug.paused,r.location,r.callStack().map(f=>[f.name,f.loc?.line]),r.frames.length,r.vars.n]);
   r.resume(mode);r.tick(r.time+1);
  }
  return seen;
 };
 assert.deepEqual(walk(Runtime),walk(Before));
});
