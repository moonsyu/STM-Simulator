import {rustFn,rustTable,rustExports as wasm} from './rust-core.js';
// In-memory SD card: sparse 512-byte sectors, a FAT32 volume (8.3 names, FatFs FF_USE_LFN=0 style) and a compact project
// encoding: 'SD1:<sizeMB>:<base64 of [u32 sector][zero-RLE 512 B]...>'. The card and its volume are in Rust
// (rust/stm-core/src/sdcard.rs; feature 62): this file has the face of a card that is open (its number there) and the
// helpers that work on the encoded text.
const TABLES=rustTable('sd_tables');
export const SD_SIZES=TABLES.sizes,SD_DEFAULT_MB=TABLES.size,SD_IMAGE_LIMIT=TABLES.limit,FR=TABLES.fr;
export class FatError extends Error{constructor(code,message){super(message||`FatFs 오류 ${code}`);this.code=code;}}
// A request whose error may be a FatFs result.
const asked=(name,...args)=>{try{return rustFn(name,...args);}catch(e){const m=/^\u0001FR(\d+)\u0001([\s\S]*)$/.exec(e.message);if(m)throw new FatError(Number(m[1]),m[2]);throw e;}};
const bytesOf=text=>Uint8Array.from(atob(text),c=>c.charCodeAt(0));
const textOf=bytes=>{let s='';for(let i=0;i<bytes.length;i+=8192)s+=String.fromCharCode(...bytes.subarray(i,i+8192));return btoa(s);};
const forget=typeof FinalizationRegistry==='function'?new FinalizationRegistry(id=>wasm.stm_sd_free(id)):null;
const block=()=>new Uint8Array(wasm.memory.buffer,wasm.stm_sd_buffer(),512);
/** A card that is open: `sectors` blocks of 512 bytes. */
export class SparseDisk{
 constructor(sizeMB=SD_DEFAULT_MB,made=asked('sd_blank',sizeMB)){[this.sizeMB,this.id]=made;this.sectors=this.sizeMB*2048;forget?.register(this,this.id);}
 check(n){if(!Number.isInteger(n)||n<0||n>=this.sectors)throw new Error(`SD 블록 주소 범위를 벗어났습니다: ${n}`);}
 read(n){this.check(n);wasm.stm_sd_read(this.id,n);return block().slice();}
 write(n,data){this.check(n);const to=block();to.fill(0);to.set(data.slice(0,512));wasm.stm_sd_write(this.id,n);}
 encode(){return asked('sd_encode',this.id);}
 static decode(text){return new SparseDisk(0,asked('sd_decode',String(text??'')));}
}
export const validCardImage=v=>v===''||typeof v==='string'&&v.length<=SD_IMAGE_LIMIT&&/^SD1:(64|128|256):[A-Za-z0-9+/=]*$/.test(v);
export function formatDisk(disk,label='STMSIM'){asked('sd_format',disk.id,label);return disk;}
/** What the FAT32 volume of a card is; an error when it has none. */
export class Fat32{
 constructor(disk){this.disk=disk;this.clusters=asked('sd_volume',disk.id).clusters;}
 freeCount(){return asked('sd_volume',this.disk.id).free;}
}
// Card from a project property ('' = freshly formatted 64 MB FAT32 card).
export function openImage(image,sizeMB=SD_DEFAULT_MB){return new SparseDisk(0,asked('sd_open',image||'',sizeMB));}
export function formatImage(sizeMB=SD_DEFAULT_MB,label='STMSIM'){return asked('sd_image',sizeMB,label);}
export function listFiles(image){return asked('sd_files',image||'');}
export function readFile(image,path){return bytesOf(asked('sd_read_file',image||'',String(path)));}
export function writeFile(image,path,bytes){
 const data=bytes instanceof Uint8Array?bytes:typeof bytes==='string'?new TextEncoder().encode(bytes):Uint8Array.from(bytes);
 return asked('sd_write_file',image||'',String(path),textOf(data));
}
export function deleteFile(image,path){return asked('sd_delete_file',image||'',String(path));}
// Shared card object of an SD part in one simulation session (SPI mode, SDIO and FatFs use it).
export function sdCardFor(part){const st=part.catalogState??={};if(!st.sd){st.sd={disk:openImage(part.cardImage||'',part.sizeMB),dirty:false,blocks:null};st.sd.blocks=st.sd.disk.sectors;}return st.sd;}
