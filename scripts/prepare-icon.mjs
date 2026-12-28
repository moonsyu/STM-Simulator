// Package the original PNG as a Windows ICO with native sizes and preserved alpha (desktop/icons). The PNG is scaled in
// a page of the PC's Edge.
import {chromium} from 'playwright';
import {readFile,writeFile} from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

const directory=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'../desktop/icons'),sizes=[16,20,24,32,40,48,64,128,256];
const browser=await chromium.launch({channel:'msedge'});
try{
 const page=await browser.newPage(),png=(await readFile(path.join(directory,'stm-simulator.png'))).toString('base64');
 const frames=(await page.evaluate(async([png,sizes])=>{
  const image=await createImageBitmap(await (await fetch('data:image/png;base64,'+png)).blob());
  if(image.width!==image.height)throw new Error('Expected a square app icon PNG');
  return sizes.map(size=>{const canvas=Object.assign(document.createElement('canvas'),{width:size,height:size}),to=canvas.getContext('2d');to.imageSmoothingQuality='high';to.drawImage(image,0,0,size,size);return canvas.toDataURL('image/png').split(',')[1];});
 },[png,sizes])).map(frame=>Buffer.from(frame,'base64'));
 const header=Buffer.alloc(6+16*sizes.length);header.writeUInt16LE(1,2);header.writeUInt16LE(sizes.length,4);
 let offset=header.length;
 frames.forEach((frame,i)=>{
  const entry=6+i*16;header[entry]=header[entry+1]=sizes[i]===256?0:sizes[i];
  header.writeUInt16LE(1,entry+4);header.writeUInt16LE(32,entry+6);
  header.writeUInt32LE(frame.length,entry+8);header.writeUInt32LE(offset,entry+12);offset+=frame.length;
 });
 await writeFile(process.argv[2]||path.join(directory,'stm-simulator.ico'),Buffer.concat([header,...frames]));
 console.log(`Windows icon packaged: ${sizes.join(', ')} px`);
}finally{await browser.close();}
