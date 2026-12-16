// The SD card of sdcard.js moved to Rust (rust/stm-core/src/sdcard.rs; feature 62): the same files put on a card, read
// and removed leave the same image text, the same lists and the same refusals as with the JavaScript code.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as before from './helpers/sdcard-before-move.js';
import * as now from '../../src/sdcard.js';

const rng=seed=>()=>{seed=seed+0x6D2B79F5|0;let t=Math.imul(seed^seed>>>15,1|seed);t=t+Math.imul(t^t>>>7,61|t)^t;return ((t^t>>>14)>>>0)/4294967296;};
const tried=run=>{try{const v=run();return {value:v instanceof Uint8Array?[...v]:v};}catch(e){return {error:e.message,code:e.code,fat:e.constructor.name};}};

test('the tables and the sizes are the same; cards of every size start alike',()=>{
 assert.deepEqual(now.FR,before.FR);assert.deepEqual([now.SD_SIZES,now.SD_DEFAULT_MB,now.SD_IMAGE_LIMIT],[before.SD_SIZES,before.SD_DEFAULT_MB,before.SD_IMAGE_LIMIT]);
 for(const mb of [64,128,256])for(const label of ['STMSIM','a','LONGER THAN ELEVEN'])assert.equal(now.formatImage(mb,label),before.formatImage(mb,label));
 for(const [image,mb]of [['',64],['',100],['',undefined],['',256]])assert.equal(now.openImage(image,mb).encode(),before.openImage(image,mb).encode());
 for(const mb of [0,10,64.5,NaN])assert.deepEqual(tried(()=>new now.SparseDisk(mb).sectors),tried(()=>new before.SparseDisk(mb).sectors));
});
test('random work on the files of a card leaves the same image',()=>{
 const random=rng(62071),int=n=>Math.floor(random()*n),pick=list=>list[int(list.length)];
 const names=['A.TXT','b.txt','LOG1.CSV','DATA','DATA/X.BIN','DATA/SUB/Y.BIN','NOEXT','too-long-name.txt','bad name','A.TEXT','한글.TXT','','0:/Z.TXT','DATA/../A.TXT','./B.TXT','A.TXT/B','..','.HID'];
 for(let round=0;round<6;round++){
  let a=before.formatImage(pick([64,128])),b=a,refused=0;
  for(let i=0;i<70;i++){
   const path=pick(names),what=int(10);
   if(what<6){const bytes=Uint8Array.from({length:pick([0,1,511,512,513,3000,9000])},()=>int(3)?int(256):0),x=tried(()=>before.writeFile(a,path,bytes)),y=tried(()=>now.writeFile(b,path,bytes));assert.deepEqual(y,x,`write ${path}`);if('value'in x)a=b=x.value;else refused++;}
   else if(what<8){const x=tried(()=>before.deleteFile(a,path)),y=tried(()=>now.deleteFile(b,path));assert.deepEqual(y,x,`delete ${path}`);if('value'in x)a=b=x.value;else refused++;}
   else assert.deepEqual(tried(()=>now.readFile(b,path)),tried(()=>before.readFile(a,path)),`read ${path}`);
  }
  assert.ok(refused>5);assert.deepEqual(now.listFiles(b),before.listFiles(a));
  const x=new before.Fat32(before.openImage(a)),y=new now.Fat32(now.openImage(b));assert.deepEqual([y.clusters,y.freeCount()],[x.clusters,x.freeCount()]);
 }
});
test('blocks, broken images and images that are none',()=>{
 const x=before.openImage(''),y=now.openImage('');
 for(const n of [0,1,32,70000,131071,131072,-1,1.5,NaN,undefined]){const data=Uint8Array.from({length:300},(_,i)=>i+Number(n||0));assert.deepEqual(tried(()=>y.write(n,data)),tried(()=>x.write(n,data)));assert.deepEqual(tried(()=>y.read(n)),tried(()=>x.read(n)));}
 y.write(5,new Uint8Array(512));x.write(5,new Uint8Array(512));assert.equal(y.encode(),x.encode());
 const good=before.writeFile('', '/A.TXT','abc');
 for(const image of ['x','SD1:64','SD1:99:AAAA','SD1:64:AAA',good.slice(0,-8),good.slice(0,40),'SD1:64:'])assert.deepEqual('error'in tried(()=>now.SparseDisk.decode(image).encode()),'error'in tried(()=>before.SparseDisk.decode(image).encode()),image);
 assert.deepEqual(tried(()=>now.listFiles('SD1:64:')),tried(()=>before.listFiles('SD1:64:')));
});
