// Feature 62 stage 6 (1.63.65): the C library of a running program — printf formatting, <string.h>, the text-to-number
// functions, <ctype.h>, memory as bytes — is on the Rust side (rust/stm-core/src/interp/stdio.rs; src/hal-stdio.js calls
// it). Compared here with the JavaScript it replaces (tests/unit/helpers/hal-stdio-before-move.js), each on a program of
// its own: what a call returns, what it leaves in the program's variables, and the message when it refuses.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as now from '../../src/hal-stdio.js';
import * as before from '../unit/helpers/hal-stdio-before-move.js';
import {compileHal} from '../../src/hal-source.js';
import {Runtime} from '../../src/runtime.js';

const SOURCE=`
struct P { uint8_t a; uint16_t b; uint32_t c; float f; char name[6]; };
struct Q { int *p; int n; };
union U { uint32_t whole; uint8_t part[4]; };
char buf[40]; char small[4]; uint8_t bytes[16]; uint16_t words[8]; uint32_t longs[4]; float floats[4]; double doubles[2];
int grid[2][3] = {{1, 2, 3}, {4, 5, 6}}; int grid2[2][3];
struct P p1 = {7, 300, 70000, 1.5f, "abc"}; struct P p2; struct P many[2]; struct Q q1; union U u1;
char text[] = "Hello, World 123"; char num[] = "  -42abc"; char hex[] = "0x1F zz"; char oct[] = "0755"; char flt[] = " 3.25e2x"; char empty[] = "";
char line[] = "12 abc 0x1f 2.5 Z rest"; int ivals[4]; float fval; char word[16]; char one; char *end;
int main(void) { bytes[0] = 1; bytes[1] = 2; bytes[2] = 3; bytes[3] = 250; words[0] = 0x1234; words[1] = 0xABCD; longs[0] = 0xDEADBEEF; floats[0] = 1.25f; doubles[0] = -2.5; return 0; }
`;
const NAMES=['buf','small','bytes','words','longs','floats','doubles','grid','grid2','p1','p2','many','q1','u1','text','num','hex','ivals','fval','word','one','end'];
const program=compileHal(SOURCE);
function fresh(){const r=new Runtime(program,{constants:{}});r.tick(1);assert.equal(r.finished,true);return r;}
// A value as plain data: what a call returned or left in a variable.
function plain(value,depth=0){
 if(value===null||typeof value!=='object')return typeof value==='number'&&!Number.isFinite(value)?String(value):value;
 if(depth>6)return '…';
 if(value.kind==='array')return value.cells.map(c=>plain(c.value,depth+1));
 if(value.kind==='struct')return Object.fromEntries(Object.entries(value.fields).map(([k,c])=>[k,plain(c.value,depth+1)]));
 if(value.kind==='pointer')return value.array?['→',value.index,value.array.cells.length]:['→cell',plain(value.cell?.value,depth+1)];
 return String(value.kind);
}
const state=r=>Object.fromEntries(NAMES.map(name=>[name,plain(r.vars[name])]));
const at=(r,name,index=0)=>({kind:'pointer',array:r.vars[name],index});
const ref=(r,name)=>({kind:'pointer',cell:r.cell(name)});
function outcome(run){const r=fresh();try{const value=run(r);return {value:plain(value),state:state(r)};}catch(error){return {error:error.message,state:state(r)};}}
function same(label,run){const was=outcome(r=>run(before,r)),is=outcome(r=>run(now,r));assert.deepEqual(is,was,label);return !('error' in was);}

const CALLS=[
 ['sprintf',r=>[r.vars.buf,'%d-%s-%5.2f|%x',42,'ab',3.14159,255]],['sprintf',r=>[r.vars.small,'%d',123456]],['sprintf',r=>[r.vars.buf,r.vars.text]],
 ['snprintf',r=>[r.vars.buf,8,'%s',r.vars.text]],['snprintf',r=>[r.vars.buf,0,'%d',5]],['snprintf',r=>[r.vars.buf,-1,'x']],['snprintf',r=>[r.vars.buf,1.5,'x']],
 ['strcpy',r=>[r.vars.buf,r.vars.text]],['strcpy',r=>[r.vars.small,'toolong']],['strcpy',r=>[at(r,'buf',5),'mid']],
 ['strncpy',r=>[r.vars.buf,r.vars.text,5]],['strncpy',r=>[r.vars.buf,'ab',6]],['strncpy',r=>[r.vars.small,'abcdefgh',4]],['strncpy',r=>[r.vars.buf,'x',70000]],
 ['strcat',r=>[r.vars.word,'ab']],['strcat',r=>[r.vars.text,'!']],
 ['memset',r=>[r.vars.bytes,0xAB,16]],['memset',r=>[r.vars.words,0x12,8]],['memset',r=>[r.vars.words,1,3]],['memset',r=>[r.vars.longs,0xFF,16]],['memset',r=>[r.vars.floats,0,16]],['memset',r=>[r.vars.floats,1,8]],
 ['memset',r=>[ref(r,'p1'),0,12+4+4]],['memset',r=>[ref(r,'p1'),1,20]],['memset',r=>[r.vars.many,0,40]],['memset',r=>[r.vars.many,0,7]],['memset',r=>[r.vars.grid,0,24]],['memset',r=>[r.vars.bytes,0,0]],['memset',r=>[r.vars.bytes,0,17]],
 ['memcpy',r=>[r.vars.buf,r.vars.text,10]],['memcpy',r=>[r.vars.bytes,r.vars.words,6]],['memcpy',r=>[r.vars.words,r.vars.bytes,5]],['memcpy',r=>[r.vars.longs,r.vars.bytes,4]],['memcpy',r=>[r.vars.bytes,r.vars.floats,4]],['memcpy',r=>[r.vars.bytes,r.vars.doubles,8]],
 ['memcpy',r=>[ref(r,'p2'),ref(r,'p1'),20]],['memcpy',r=>[ref(r,'p2'),ref(r,'p1'),10]],['memcpy',r=>[r.vars.many,r.vars.many,40]],['memcpy',r=>[ref(r,'p2'),ref(r,'q1'),20]],
 ['memcpy',r=>[r.vars.bytes,ref(r,'p1'),16]],['memcpy',r=>[ref(r,'p2'),r.vars.bytes,20]],['memcpy',r=>[ref(r,'p2'),r.vars.bytes,16]],['memcpy',r=>[r.vars.bytes,ref(r,'q1'),8]],['memcpy',r=>[r.vars.bytes,ref(r,'u1'),4]],
 ['memcpy',r=>[r.vars.grid2,r.vars.grid,24]],['memcpy',r=>[r.vars.bytes,r.vars.grid,12]],['memmove',r=>[at(r,'bytes',1),r.vars.bytes,4]],['memcpy',r=>[r.vars.bytes,'text',3]],['memcpy',r=>[r.vars.bytes,r.vars.bytes,70000]],
 ['memcmp',r=>[r.vars.bytes,r.vars.words,2]],['memcmp',r=>[r.vars.text,'Hello',5]],['memcmp',r=>[r.vars.text,'Help',4]],['memcmp',r=>[ref(r,'p1'),ref(r,'p2'),20]],['memcmp',r=>[r.vars.grid,r.vars.grid2,24]],
 ['sscanf',r=>[r.vars.line,'%d %s %x %f %c',at(r,'ivals'),r.vars.word,at(r,'ivals',1),ref(r,'fval'),ref(r,'one')]],['sscanf',r=>[r.vars.line,'%2d%*s %i',at(r,'ivals'),at(r,'ivals',1)]],
 ['sscanf',r=>['a=5,b=-7','a=%d,b=%d',at(r,'ivals'),at(r,'ivals',1)]],['sscanf',r=>['12%34','%d%%%d',at(r,'ivals'),at(r,'ivals',1)]],['sscanf',r=>['abc','%d',at(r,'ivals')]],['sscanf',r=>['5','%d %d',at(r,'ivals')]],
 ['sscanf',r=>['xyz','%3c',r.vars.word]],['sscanf',r=>['x','%3c',r.vars.word]],['sscanf',r=>['7','%q',at(r,'ivals')]],['sscanf',r=>['1 2','%d %d',at(r,'ivals')]],['sscanf',r=>['  .5e1 0X1f','%f %X',ref(r,'fval'),at(r,'ivals')]],
 ['strchr',r=>[r.vars.text,108]],['strchr',r=>[r.vars.text,0]],['strchr',r=>[r.vars.text,122]],['strrchr',r=>[r.vars.text,108]],['strchr',r=>['literal',116]],['strchr',r=>[at(r,'text',7),111]],
 ['strstr',r=>[r.vars.text,'World']],['strstr',r=>[r.vars.text,'none']],['strstr',r=>[r.vars.text,'']],['strstr',r=>['abcabc',at(r,'text',1)]],
 ['strtol',r=>[r.vars.num,ref(r,'end'),10]],['strtol',r=>[r.vars.hex,ref(r,'end'),16]],['strtol',r=>[r.vars.hex,0,0]],['strtol',r=>[r.vars.oct,0,0]],['strtol',r=>[r.vars.hex,ref(r,'end'),10]],['strtol',r=>['zz',0,36]],['strtol',r=>['99999999999',0,10]],
 ['strtol',r=>['-99999999999']],['strtol',r=>['12',0,1]],['strtol',r=>['12',0,2.5]],['strtoul',r=>['-5',0,10]],['strtoul',r=>['4294967296',0,10]],['strtoul',r=>['ff',ref(r,'end'),16]],['strtol',r=>[r.vars.empty,ref(r,'end'),10]],
 ['atof',r=>[r.vars.flt]],['atof',r=>['-.5']],['atof',r=>['abc']],['strtod',r=>['1e3x']],['strtof',r=>['+2.']],['atof',r=>['1.e2']],
 ...['isdigit','isalpha','isalnum','isspace','isupper','islower','isxdigit','ispunct','isprint','toupper','tolower'].flatMap(name=>[48,65,97,32,10,95,127,200,-1,300,122,71].map(c=>[name,()=>[c]])),
 ['isdigit',()=>['5']],['strlen',r=>[r.vars.text]],['nothing',()=>[]]
];
test('the functions of <string.h>, <stdlib.h> and <ctype.h> return and leave the same',()=>{
 let done=0,refused=0;
 for(const [i,[name,args]]of CALLS.entries())if(same(`${i}: ${name}`,(lib,r)=>lib.stringCall(name,args(r),r)))done++;else refused++;
 assert.ok(done>180&&refused>=12,`${done} done, ${refused} refused`);
});

function rng(seed){let s=seed>>>0;return ()=>{s^=s<<13;s>>>=0;s^=s>>>17;s^=s<<5;s>>>=0;return s/4294967296;};}
test('printf formats print the same text for the same values',()=>{
 const random=rng(1964),pick=list=>list[Math.floor(random()*list.length)];
 const FLAGS=['','-','+',' ','0','-+','0+','- ','+0'],WIDTHS=['','1','5','12','20','81'],PRECISIONS=['','.0','.1','.2','.6','.10','.17','.18'],LENGTHS=['','','','h','hh','l','ll','z'],KINDS=[...'diuxXofFeEgGcs','q'];
 const NUMBERS=[0,1,-1,2.5,3.5,0.25,0.125,-0.5,1e-7,123456789,0xFFFFFFFF,-2147483648,65,255,256,1e21,1e300,5e-324,0.1,0.3,99.95,1.005,9.99,999999.5,1234.5678,-0.001,NaN,Infinity,-Infinity,1/3,2/3,1e6,1e5,123456.7,0.0001234,1e-5];
 const r=fresh();let printed=0,refused=0;
 for(let i=0;i<5000;i++){
  const parts=1+Math.floor(random()*3);let format='';const values=[];
  for(let k=0;k<parts;k++){
   const kind=pick(KINDS);format+=pick(['','x=',' ','%%','é'])+'%'+pick(FLAGS)+pick(WIDTHS)+pick(PRECISIONS)+pick(LENGTHS)+kind;
   values.push(kind==='s'?pick(['abc','',r.vars.text,at(r,'text',7),'한글',5]):random()<0.03?pick(['text',undefined,r.vars.text]):pick(NUMBERS));
  }
  if(random()<0.05)values.pop();
  const run=lib=>{try{return {text:lib.formatPrintf([format,...values],r)};}catch(error){return {error:error.message};}};
  const was=run(before),is=run(now);assert.deepEqual(is,was,`${JSON.stringify(format)} ${values.map(v=>typeof v==='object'?'<ptr>':String(v)).join(', ')}`);
  if('text' in was)printed++;else refused++;
 }
 assert.ok(printed>1200&&refused>500,`${printed} printed, ${refused} refused`);
 // Without a running program (the format and plain values).
 const bare={format:([v])=>v};
 for(const args of [['%5.2f|%-6d|%s',3.14159,42,'ok'],['%g %g %g',0.0001,123456789,2.5],[],['%d'],['%f',NaN],['%e',-Infinity]]){
  const run=lib=>{try{return lib.formatPrintf(args,bare);}catch(error){return 'error: '+error.message;}};
  assert.equal(run(now),run(before),JSON.stringify(args));
 }
});

test('digits of %f and %e, and memory as bytes, are the same',()=>{
 const random=rng(77);
 for(let i=0;i<4000;i++){
  const v=(random()<0.3?Math.round(random()*1000)/8:random()*10**(Math.floor(random()*40)-20))*(random()<0.3?-1:1),p=Math.floor(random()*18);
  assert.equal(now.cFixed(v,p),before.cFixed(v,p),`cFixed(${v}, ${p})`);assert.equal(now.cExponential(v,p),before.cExponential(v,p),`cExponential(${v}, ${p})`);
 }
 for(const v of [0,-0,NaN,Infinity,-Infinity,5e-324,1.7976931348623157e308,1e21,1e-7,0.5,1.5,2.5])for(const p of [0,1,6,17]){
  assert.equal(now.cFixed(v,p),before.cFixed(v,p),`cFixed(${v}, ${p})`);assert.equal(now.cExponential(v,p),before.cExponential(v,p),`cExponential(${v}, ${p})`);
 }
 const BYTES=[
  ['valueBytes',r=>[r,r.vars.p1,'P']],['valueBytes',r=>[r,r.vars.q1,'Q']],['valueBytes',r=>[r,r.vars.u1,'U']],['valueBytes',r=>[r,1.5,'float']],['valueBytes',r=>[r,-2,'uint16_t']],['valueBytes',r=>[r,'text','char','f_write']],
  ['bytesValue',r=>[r,[1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20],'P',r.globals]],['bytesValue',r=>[r,[200],'char',r.globals,'memcpy',true]],['bytesValue',r=>[r,[200],'char',r.globals]],['bytesValue',r=>[r,[0,0,128,63],'float']],
  ['bytesValue',r=>[r,[1,2],'uint32_t']],['bytesValue',r=>[r,[1,2,3,4],'U',r.globals]],['bytesValue',r=>[r,[1,0,0,0,5,0,0,0],'Q',r.globals]],
  ['memoryBytes',r=>[r,r.vars.words,5,'read']],['memoryBytes',r=>[r,ref(r,'p1'),20,'read']],['memoryBytes',r=>[r,r.vars.bytes,20,'read']],['memoryBytes',r=>[r,r.vars.floats,6,'read']],['memoryBytes',r=>[r,at(r,'text',3),4,'read']],
  ['writeCString',r=>[r,r.vars.buf,'abc']],['writeCString',r=>[r,r.vars.small,'abcd']],['writeCString',r=>[r,at(r,'buf',38),'é']]
 ];
 let done=0;
 for(const [i,[name,args]]of BYTES.entries())if(same(`${i}: ${name}`,(lib,r)=>lib[name](...args(r))))done++;
 assert.ok(done>=15,`${done} done`);
});
