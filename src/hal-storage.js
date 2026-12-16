import {FR,sdCardFor,listFiles,readFile,writeFile,deleteFile} from './sdcard.js';
// SDIO HAL (HAL_SD_*) and FatFs (f_*) emulation on the SD card part's FAT32 image. The functions are in Rust
// (rust/stm-core/src/interp/halsd.rs; feature 62) and run beside the program there. This side keeps the parts: which
// card is wired to what, the project a card is saved in, and the files the user puts on it.
export const STORAGE_CONSTANTS={SDIO:'SDIO',SDIO_CLOCK_EDGE_RISING:0,SDIO_CLOCK_EDGE_FALLING:0x2000,SDIO_CLOCK_BYPASS_DISABLE:0,SDIO_CLOCK_BYPASS_ENABLE:0x400,SDIO_CLOCK_POWER_SAVE_DISABLE:0,SDIO_CLOCK_POWER_SAVE_ENABLE:0x200,
 SDIO_BUS_WIDE_1B:0,SDIO_BUS_WIDE_4B:0x800,SDIO_BUS_WIDE_8B:0x1000,SDIO_HARDWARE_FLOW_CONTROL_DISABLE:0,SDIO_HARDWARE_FLOW_CONTROL_ENABLE:0x4000,SDIO_TRANSFER_CLK_DIV:0,SDIO_INIT_CLK_DIV:0x76,
 HAL_SD_CARD_READY:1,HAL_SD_CARD_IDENTIFICATION:2,HAL_SD_CARD_STANDBY:3,HAL_SD_CARD_TRANSFER:4,HAL_SD_CARD_SENDING:5,HAL_SD_CARD_RECEIVING:6,HAL_SD_CARD_PROGRAMMING:7,HAL_SD_CARD_DISCONNECTED:8,HAL_SD_CARD_ERROR:0xff,
 HAL_SD_STATE_RESET:0,HAL_SD_STATE_READY:1,HAL_SD_STATE_BUSY:3,HAL_SD_STATE_PROGRAMMING:4,HAL_SD_STATE_RECEIVING:5,HAL_SD_STATE_TRANSFER:6,HAL_SD_STATE_ERROR:0xf,HAL_SD_ERROR_NONE:0,HAL_SD_ERROR_TIMEOUT:0x80000000,HAL_SD_ERROR_ADDR_OUT_OF_RANGE:0x200,
 CARD_SDSC:0,CARD_SDHC_SDXC:1,CARD_V2_X:1,BLOCKSIZE:512,MSD_OK:0,MSD_ERROR:1,SD_PRESENT:1,SD_NOT_PRESENT:0,SD_Driver:0,USER_Driver:0,
 ...Object.fromEntries(Object.entries(FR).map(([k,v])=>['FR_'+k,v])),FA_READ:1,FA_WRITE:2,FA_OPEN_EXISTING:0,FA_CREATE_NEW:4,FA_CREATE_ALWAYS:8,FA_OPEN_ALWAYS:0x10,FA_OPEN_APPEND:0x30,
 AM_RDO:1,AM_HID:2,AM_SYS:4,AM_DIR:0x10,AM_ARC:0x20,FM_FAT:1,FM_FAT32:2,FM_EXFAT:4,FM_ANY:7,FM_SFD:8,FS_FAT12:1,FS_FAT16:2,FS_FAT32:3,EOF:-1,_MAX_SS:512,FF_MAX_SS:512,_MIN_SS:512};
export class HalStorage{
 constructor(hal){this.hal=hal;this.bound=null;this.api=this.publicApi();}
 parts(){return this.hal.buses.project.components.filter(p=>p.catalogVariant==='sd-storage-board');}
 // Card reachable over SDIO (CLK PC12, CMD PD2, D0 PC8) or over the SPI1 pins.
 wiring(p){
  const b=this.hal.buses,pins=this.hal.config.pins,fn=f=>Object.keys(pins).find(k=>pins[k].function===f),same=(n,pin)=>pin&&b.same(b.terminal(p,n),b.pin(pin));
  if(!b.powered(p))return null;if(same(4,fn('SDIO_CK'))&&same(5,fn('SDIO_CMD'))&&same(6,fn('SDIO_D0')))return 'sdio';if(same(4,fn('SPI1_SCK'))&&same(5,fn('SPI1_MOSI'))&&same(6,fn('SPI1_MISO')))return 'spi';return null;
 }
 card(mode){return this.parts().find(p=>{const w=this.wiring(p);return w&&(!mode||w===mode);});}
 publicApi(){
  const self=this;return {
   cards:()=>self.parts().map(p=>({partId:p.id,name:p.name,sizeMB:sdCardFor(p).disk.sizeMB,dirty:sdCardFor(p).dirty,wiring:self.wiring(p)})),
   image:partId=>{const p=self.part(partId),c=sdCardFor(p);const text=c.disk.encode();c.dirty=false;return text;},
   files:partId=>listFiles(self.api.image(partId)),readFile:(partId,path)=>readFile(self.api.image(partId),path),
   writeFile:(partId,path,bytes)=>{const p=self.part(partId),next=writeFile(self.api.image(partId),path,bytes);self.replace(p,next);return next;},
   deleteFile:(partId,path)=>{const p=self.part(partId),next=deleteFile(self.api.image(partId),path);self.replace(p,next);return next;},
   flush:()=>self.flush(true),
   // Copy every card image into a project's matching SD parts (cardImage property).
   applyTo:project=>{for(const p of self.parts()){const target=project.components.find(q=>q.id===p.id);if(target)target.cardImage=self.api.image(p.id);}return project;}
  };
 }
 part(id){const p=this.parts().find(q=>q.id===id);if(!p)throw new Error(`SD 카드 부품이 없습니다: ${id}`);return p;}
 replace(p,text){const st=p.catalogState??={};delete st.sd;p.cardImage=text;sdCardFor(p);this.bound?._list(165,0,0,p.id);}
 flush(force=false){for(const p of this.parts()){const c=p.catalogState?.sd;if(!c?.dirty)continue;if(!force&&this.hal.runtime&&this.hal.runtime.microTime-(c.flushedAt??-1e9)<200000)continue;c.flushedAt=this.hal.runtime?.microTime??0;let text;try{text=c.disk.encode();}catch(e){this.hal.runtime?.warn('[SD] '+e.message);continue;}c.dirty=false;p.cardImage=text;this.hal.session?.onStorage?.(p.id,text);}}
 update(){this.flush();}
 bind(r){
  if(this.bound===r)return;this.bound=r;const hal=this.hal,pins=hal.config.pins;
  Object.assign(r._hostFns,{
   'sd.card':mode=>{const p=this.card(mode||undefined);return p?{kind:'initializer',values:[sdCardFor(p).disk.id,p.id,Number(this.wiring(p)==='spi')]}:undefined;},
   'sd.wired':id=>{const p=this.parts().find(q=>q.id===id);return Number(!!this.card()&&!!p&&!!this.wiring(p));},
   'sd.dirty':id=>{const p=this.parts().find(q=>q.id===id);if(p)sdCardFor(p).dirty=true;},'sd.flush':()=>{this.flush(true);},'sd.spiClock':()=>hal.buses.spi.clock,
   'sd.wide':()=>Number(['SDIO_D1','SDIO_D2','SDIO_D3'].every(f=>Object.values(pins).some(p=>p.function===f))),'sd.print':text=>{r.api.print?.(text);},'sd.report':text=>{hal.buses.report(r,'SDIO',text);},
   'sd.callback':(name,ptr)=>{hal.callback(r,name,[ptr]);},'sd.notice':irq=>{hal.noticeIrq.add(irq);},'sd.dma':()=>{hal.dma.bind(r);},'sd.queue':(irq,key,token)=>{hal.queue(irq,()=>r._job(token),key);}});
  r._list(160,0,0,!!hal.config.peripherals.SDIO?.enabled);
 }
 invoke(name,args,r){
  if(/^HAL_SD_(Read|Write)Blocks$/.test(name)){this.bind(r);return r._drive(()=>r._spawn(163,name,...args));}
  if(name==='HAL_SD_IRQHandler'){this.bind(r);r._list(164,0,0,args[0]);return this.hal.drain(r,'SDIO_IRQn');}
  if(/^f_(mount|open|close|read|write|lseek|sync|truncate|unlink|rename|mkdir|opendir|readdir|closedir|stat|getfree|mkfs|puts|printf|putc|gets)$/.test(name)){this.bind(r);return r._drive(()=>r._spawn(162,name,...args));}
  return null;
 }
 declareGlobals(r){
  const declared=new Set(r.program.globals.flatMap(s=>(s.declarations||[]).map(d=>d.name))),add=(name,make,type)=>{if(declared.has(name)||r.program.functions[name])return;const cell=r.declareCell(name,make());cell.dataType=type;};
  add('SDPath',()=>{const a=r.array([48,58,47,0]);a.cells.forEach(c=>c.dataType='char');return a;},'char');add('USERPath',()=>{const a=r.array([48,58,47,0]);a.cells.forEach(c=>c.dataType='char');return a;},'char');
  for(const [n,t]of [['SDFatFS','FATFS'],['SDFile','FIL'],['USERFatFS','FATFS'],['USERFile','FIL']])add(n,()=>r.defaultValue(t,r.globals),t);
  for(const n of ['retSD','retUSER'])add(n,()=>0,'uint8_t');
 }
 call(name,args,r){
  if(!/^(f_(size|tell|eof|error)|MX_FATFS_Init|FATFS_(Un)?LinkDriver|BSP_SD_IsDetected|get_fattime|__HAL_RCC_SDIO_CLK_ENABLE|HAL_SD_.*)$/.test(name))return undefined;
  this.bind(r);const answer=r._list(161,0,0,name,...args);return answer.length?answer[0]:undefined;
 }
}
