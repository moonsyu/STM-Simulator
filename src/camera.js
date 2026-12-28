// Camera sensor model (OV2640 subset): output size/format from the SCCB registers the firmware wrote, test-pattern /
// user-image frames, and sensor byte streams for DCMI capture. The pictures and bytes are made in Rust
// (rust/stm-core/src/camera.rs, feature 62 stage 8); decoding other image files than BMP is the browser's.
import {rustExports as wasm} from './rust-core.js';
import {owns} from './emu/core.js';
import {output} from './rust-lists.js';

export const CAMERA_PATTERNS=['colorbars','gradient','ball','image'];
export const CAMERA_FPS=15;
const FORMATS=['YUV422','RGB565','RAW10','JPEG'];
const bytesAt=(address,length)=>new Uint8Array(wasm.memory.buffer,address,length);
const withBytes=(bytes,use)=>{const at=wasm.stm_alloc(bytes.length);bytesAt(at,bytes.length).set(bytes);try{return use(at,bytes.length);}finally{wasm.stm_free(at,bytes.length);}};
const answer=address=>bytesAt(address,wasm.stm_camera_length());
export function cameraConfig(state){
 const dsp=state?.cameraBanks?.[0];wasm.stm_camera_config(dsp?.[0xda]??0,dsp?.[0x5a]??0,dsp?.[0x5b]??0,dsp?.[0x5c]??0);
 const [width,height,format,swap]=output();return {width,height,format:FORMATS[format],swap:!!swap};
}
// A picture {width, height, rgba} is handed over once.
const PICTURES=new WeakMap();
const keep=(image,ptr)=>{PICTURES.set(image,owns(image,'stm_camera_image_free',ptr));return image;};
function pictureOf(image){
 if(!image?.rgba)return 0;
 if(!PICTURES.has(image)){const ptr=wasm.stm_camera_image_new(image.width,image.height),length=image.width*image.height*4;bytesAt(wasm.stm_camera_image_data(ptr),length).set(image.rgba.subarray?.(0,length)??image.rgba.slice(0,length));keep(image,ptr);}
 return PICTURES.get(image);
}
// RGBA frame for a pattern at frame index n.
export const renderFrame=(width,height,pattern='colorbars',n=0,image=null)=>
 new Uint8ClampedArray(answer(wasm.stm_camera_frame(pattern==='gradient'?1:pattern==='ball'?2:0,width,height,n,pattern==='image'?pictureOf(image):0)));
export const rgb565=(r,g,b)=>((r&0xf8)<<8)|((g&0xfc)<<3)|(b>>3);
// Bytes as they appear on the DVP bus (and therefore in memory after DCMI DMA).
export const sensorBytes=({width,height,format,swap},rgba,n=0)=>
 withBytes(rgba,(at,length)=>new Uint8Array(answer(wasm.stm_camera_bytes(Math.max(0,FORMATS.indexOf(format)),swap?1:0,width,height,n,at,length))));
/** A line of the plain RGB565 camera of an ELF without the camera part (src/emu/stm32f446/dcmi.js). */
export const cameraLine=(width,height,n,y,image)=>new Uint8Array(answer(wasm.stm_camera_line(width,height,n,y,pictureOf(image))));
// Synchronous decoder for uncompressed BMP data URLs (24/32-bit). Other formats are decoded by the UI
// (or decodeImageAsync in a browser) and supplied with session.camera.setImage(partId,imageData).
export function decodeImageSync(dataUrl){
 const m=/^data:image\/(?:bmp|x-ms-bmp);base64,([A-Za-z0-9+/=]+)$/.exec(dataUrl||'');if(!m)return null;
 const ptr=withBytes(Uint8Array.from(atob(m[1]),c=>c.charCodeAt(0)),(at,length)=>wasm.stm_camera_bmp(at,length));if(!ptr)return null;
 const width=wasm.stm_camera_image_size(ptr,0),height=wasm.stm_camera_image_size(ptr,1);
 return keep({width,height,rgba:new Uint8ClampedArray(bytesAt(wasm.stm_camera_image_data(ptr),width*height*4))},ptr);
}
export async function decodeImageAsync(dataUrl){
 const sync=decodeImageSync(dataUrl);if(sync)return sync;if(typeof createImageBitmap!=='function'||typeof fetch!=='function')return null;
 const bitmap=await createImageBitmap(await (await fetch(dataUrl)).blob()),w=Math.min(bitmap.width,640),h=Math.min(bitmap.height,480);
 const canvas=typeof OffscreenCanvas==='function'?new OffscreenCanvas(w,h):Object.assign(document.createElement('canvas'),{width:w,height:h}),ctx=canvas.getContext('2d');
 ctx.drawImage(bitmap,0,0,w,h);const data=ctx.getImageData(0,0,w,h);return {width:w,height:h,rgba:data.data};
}
export const validCameraImage=v=>v===''||typeof v==='string'&&v.length<=1500000&&/^data:image\/(png|jpeg|gif|webp|bmp|x-ms-bmp);base64,[A-Za-z0-9+/=]+$/.test(v);
