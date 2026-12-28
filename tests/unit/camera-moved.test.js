// The camera's pictures and bus bytes moved to Rust in 1.63.82 (feature 62 stage 8). Compared here with the JavaScript they
// replace (helpers/camera-before-move.js), byte by byte.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as now from '../../src/camera.js';
import * as before from './helpers/camera-before-move.js';
import {Camera} from '../../src/emu/stm32f446/dcmi.js';

let seed=11;const below=n=>{seed=(seed*1103515245+12345)&0x7fffffff;return (seed>>8)%n;};
const picture=(width,height)=>({width,height,rgba:Uint8ClampedArray.from({length:width*height*4},()=>below(256))});
const same=(a,b,label)=>{assert.equal(a.constructor,b.constructor,label);assert.equal(Buffer.compare(Buffer.from(a.buffer,a.byteOffset,a.length),Buffer.from(b.buffer,b.byteOffset,b.length)),0,label);};
test('size and format of the registers',()=>{
 assert.deepEqual(now.cameraConfig(undefined),before.cameraConfig(undefined));
 for(let i=0;i<500;i++){const bank=new Uint8Array(256).map(()=>below(256)),state={cameraBanks:[bank]};if(i%5===0)bank[0x5a]=bank[0x5c]=0;assert.deepEqual(now.cameraConfig(state),before.cameraConfig(state));}
});
test('pictures and what they are on the bus',()=>{
 const sizes=[[4,4],[8,4],[8,8],[12,8],[32,24],[52,40],[160,120],[172,144],[320,240]],pictures=[picture(3,2),picture(40,30),picture(200,150)];
 for(const [w,h]of sizes)for(const pattern of [...now.CAMERA_PATTERNS,undefined,'other'])for(const n of [0,1,7,33,1000,123456789]){
  const image=pattern==='image'&&n%2?pictures[below(3)]:null,label=`${w}x${h} ${pattern} ${n}`,a=now.renderFrame(w,h,pattern,n,image),b=before.renderFrame(w,h,pattern,n,image);
  same(a,b,label);
  for(const format of ['YUV422','RGB565','RAW10','JPEG'])for(const swap of [false,true])same(now.sensorBytes({width:w,height:h,format,swap},a,n),before.sensorBytes({width:w,height:h,format,swap},b,n),label+format+swap);
 }
 const noise=picture(64,48);same(now.sensorBytes({width:64,height:48,format:'YUV422'},noise.rgba,2),before.sensorBytes({width:64,height:48,format:'YUV422'},noise.rgba,2),'noise');
});
test('BMP files, the ones it does not read too',()=>{
 const url=bytes=>'data:image/bmp;base64,'+Buffer.from(bytes).toString('base64');
 for(let i=0;i<300;i++){
  const w=1+below(9),h=1+below(7),bpp=[24,32,24,8][below(4)],file=Buffer.alloc(54+Math.ceil(w*bpp/32)*4*h-(i%7===0?3:0)).map(()=>below(256));
  file.write('BM');file.writeUInt32LE(54,10);file.writeInt32LE(w,18);file.writeInt32LE(i%2?h:-h,22);file.writeUInt16LE(bpp,28);
  const a=now.decodeImageSync(url(file)),b=before.decodeImageSync(url(file));
  if(!b){assert.equal(a,null);continue;}
  assert.deepEqual([a.width,a.height],[b.width,b.height]);same(a.rgba,b.rgba,'bmp '+i);same(now.renderFrame(16,12,'image',0,a),before.renderFrame(16,12,'image',0,b),'its picture');
 }
 assert.equal(now.decodeImageSync('data:image/png;base64,AAAA'),null);assert.equal(now.decodeImageSync(''),null);
});
test('the plain camera of an ELF: a line of its frame',()=>{
 const line=(c,y)=>{ // 1.63.81 src/emu/stm32f446/dcmi.js Camera.line
  const bars=[[255,255,255],[255,255,0],[0,255,255],[0,255,0],[255,0,255],[255,0,0],[0,0,255],[0,0,0]],out=new Uint8Array(c.width*2);
  for(let x=0;x<c.width;x++){let p;
   if(c.image){const {rgba,width,height}=c.image,i=(Math.floor(y*height/c.height)*width+Math.floor(x*width/c.width))*4;p=before.rgb565(rgba[i],rgba[i+1],rgba[i+2]);}
   else{const shift=(c.frame*4)%c.width,[r,g,b]=bars[Math.floor(((x+shift)%c.width)*8/c.width)],shade=y*255/Math.max(1,c.height-1);p=before.rgb565(Math.min(255,r*.75+shade*.25),Math.min(255,g*.75+shade*.25),Math.min(255,b*.75+shade*.25));}
   out[x*2]=p>>8;out[x*2+1]=p&255;}
  return out;};
 for(const [width,height]of [[160,120],[8,6],[37,1],[320,240]])for(const frame of [0,1,50,99]){
  const c=new Camera({width,height});c.frame=frame;for(let y=0;y<height;y+=1+below(9))same(c.line(y),line(c,y),`${width}x${height} ${frame} ${y}`);
  const p=picture(20,15);c.setImage(p.rgba,20,15);for(let y=0;y<height;y+=7)same(c.line(y),line(c,y),'image');
 }
});
