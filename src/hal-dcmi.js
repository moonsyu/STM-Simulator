import {cameraConfig,renderFrame,sensorBytes,decodeImageSync,decodeImageAsync,CAMERA_FPS} from './camera.js';
import {writeBytes} from './hal-memory.js';
// DCMI + DMA capture from the OV2640 camera model into the user's frame buffer, line by line.
// Pixel data pins are not routed on the LQFP64 board model (they collide with I2C1); the camera must
// be powered, clocked from MCO (PA8) and out of reset/power-down, and SCCB configures size/format.
// The handle, the capture and its timing are in Rust (rust/stm-core/src/interp/haldcmi.rs; feature 62). This side is the
// camera: the part on the circuit, its settings and image, and the bytes of the frame the sensor sees at a moment.
export const DCMI_CONSTANTS={DCMI:'DCMI',DCMI_MODE_CONTINUOUS:0,DCMI_MODE_SNAPSHOT:2,DCMI_SYNCHRO_HARDWARE:0,DCMI_SYNCHRO_EMBEDDED:0x10,DCMI_PCKPOLARITY_FALLING:0,DCMI_PCKPOLARITY_RISING:0x20,
 DCMI_VSPOLARITY_LOW:0,DCMI_VSPOLARITY_HIGH:0x80,DCMI_HSPOLARITY_LOW:0,DCMI_HSPOLARITY_HIGH:0x40,DCMI_CR_ALL_FRAME:0,DCMI_CR_ALTERNATE_2_FRAME:0x100,DCMI_CR_ALTERNATE_4_FRAME:0x200,
 DCMI_EXTEND_DATA_8B:0,DCMI_JPEG_DISABLE:0,DCMI_JPEG_ENABLE:8,DCMI_BSM_ALL:0,DCMI_OEBS_ODD:0,DCMI_LSM_ALL:0,DCMI_OELS_ODD:0,
 DCMI_IT_FRAME:1,DCMI_IT_OVR:2,DCMI_IT_ERR:4,DCMI_IT_VSYNC:8,DCMI_IT_LINE:16,HAL_DCMI_STATE_RESET:0,HAL_DCMI_STATE_READY:1,HAL_DCMI_STATE_BUSY:2,HAL_DCMI_STATE_SUSPENDED:4,HAL_DCMI_ERROR_NONE:0,HAL_DCMI_ERROR_OVR:1,HAL_DCMI_ERROR_SYNC:2,HAL_DCMI_ERROR_TIMEOUT:0x20};
export class HalDcmi{
 constructor(hal){this.hal=hal;this.images=new Map();this.frames=new Map();this.bound=null;this.shot=null;this.api=this.publicApi();}
 publicApi(){return {setImage:(partId,image)=>{if(!image||!Number.isInteger(image.width)||!Number.isInteger(image.height)||!(image.rgba?.length>=image.width*image.height*4))throw new Error('카메라 이미지 형식을 확인하세요.');this.images.set(partId,image);},frame:partId=>this.frames.get(partId)??null,cameras:()=>this.cameras().map(p=>p.id)};}
 cameras(){return this.hal.buses.project.components.filter(p=>p.catalogVariant==='ov2640-camera');}
 camera(){const bus=this.hal.buses;return this.cameras().find(p=>bus.powered(p));}
 image(p){
  if(this.images.has(p.id))return this.images.get(p.id);if(!p.image)return null;
  const sync=decodeImageSync(p.image);if(sync){this.images.set(p.id,sync);return sync;}
  if(!this.decoding?.has(p.id)){(this.decoding??=new Set()).add(p.id);decodeImageAsync(p.image).then(img=>{if(img)this.images.set(p.id,img);}).catch(()=>{});}
  return null;
 }
 framePeriod(){return 1e6/CAMERA_FPS;}
 // The sensor view at time `us` (also used for the live preview while no capture runs).
 sensorFrame(p,us){
  const n=Math.floor(us/this.framePeriod()),cached=this.frames.get(p.id),cfg=cameraConfig(this.hal.buses.devices.state(p)),pattern=p.pattern||'colorbars';
  if(cached&&cached.index===n&&cached.width===cfg.width&&cached.height===cfg.height&&cached.format===cfg.format&&cached.pattern===pattern&&cached.hasImage===!!this.images.get(p.id))return cached;
  const frame={width:cfg.width,height:cfg.height,format:cfg.format,swap:cfg.swap,pattern,index:n,at:n*this.framePeriod(),hasImage:false,rgba:null};
  const img=pattern==='image'?this.image(p):null;frame.hasImage=!!img;frame.rgba=renderFrame(cfg.width,cfg.height,img||pattern!=='image'?pattern:'colorbars',n,img);
  this.frames.set(p.id,frame);return frame;
 }
 update(result,micros){
  if(!result)return;for(const p of this.cameras()){const powered=this.hal.buses.powered(p);if(!powered)continue;const f=this.sensorFrame(p,micros);
   (result.parts[p.id]??={}).frame={width:f.width,height:f.height,format:f.format,rgba:f.rgba,index:f.index,captured:this.lastCaptured?.part===p.id?this.lastCaptured.index:null,pattern:f.pattern};}
 }
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal;
  Object.assign(r._hostFns,{'dcmi.callback':(name,ptr)=>{hal.callback(r,name,[ptr]);},'dcmi.notice':irq=>{hal.noticeIrq.add(irq);},'dcmi.dma':()=>{hal.dma.bind(r);},
   'dcmi.queue':(irq,key,token)=>{hal.queue(irq,()=>r._job(token),key);},'dcmi.frame':at=>this.take(at),
   'dcmi.copy':(buffer,at,count)=>{writeBytes(r,buffer,at,[...this.shot.bytes.subarray(at,at+count)]);},
   'dcmi.captured':(label,bytes,overrun)=>{const {p,f}=this.shot;this.lastCaptured={part:p.id,index:f.index,bytes,width:f.width,height:f.height,format:f.format};
    hal.buses.report(r,'DCMI',`frame ${f.index} · ${f.width}×${f.height} ${f.format} · ${label} B${overrun?' · buffer overrun':''}`);}});
  r._list(150,0,0,!!hal.config.peripherals.DCMI?.enabled,this.framePeriod());
 }
 /** Whether a capture runs (the tests ask). */
 get capture(){return !!this.bound?._one(153,0,0);}
 // The frame the sensor gives at `us`, kept while its lines are taken; nothing without a camera that works.
 take(us){
  const p=this.camera();if(!p)return undefined;
  const f=this.sensorFrame(p,us),bytes=sensorBytes({width:f.width,height:f.height,format:f.format,swap:f.swap},f.rgba,f.index);this.shot={p,f,bytes};
  return {kind:'initializer',values:[f.height,bytes.length,Number(f.format==='JPEG'),f.format]};
 }
 invoke(name,args,r){if(name!=='HAL_DCMI_IRQHandler')return null;this.bind(r);r._list(152,0,0,args[0]);return this.hal.drain(r,'DCMI_IRQn');}
 call(name,args,r){if(!name.startsWith('HAL_DCMI_')&&!name.startsWith('__HAL_DCMI_')&&name!=='__HAL_RCC_DCMI_CLK_ENABLE')return undefined;this.bind(r);return r._one(151,0,0,name,...args);}
}
