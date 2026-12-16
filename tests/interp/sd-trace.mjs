// SD card programs (FatFs and HAL_SD) on the built-in interpreter and what a run of each looks like: what is printed and
// warned, the step count and the time of every 10 ms, the card's files and the text of its image, and how often it was
// saved. Recorded with the JavaScript adapter and card before they moved to Rust
// (tests/fixtures/moved-interp/sd-traces-*.json), compared by sd-moved.test.js.
//
// To record again (only with the code the fixture is to describe):
//   node tests/interp/sd-trace.mjs tests/fixtures/moved-interp/sd-traces-<version>.json
import fs from 'node:fs';
import {run,advance,pin} from './helpers.js';
import {halExample} from '../../src/hal-examples.js';
import {boardPin} from '../../src/pins.js';
import {validateMcu,generateHal} from '../../src/mcu-config.js';
import {formatImage,writeFile} from '../../src/sdcard.js';

const LINES=n=>Array.from({length:n},(_,i)=>`line ${i}: ${'abcdefghij'.repeat(i%7)}\n`).join('');
const GLOBALS='FIL f, g;\nDIR d;\nFILINFO info;\nUINT n;\nchar buf[64];\nuint8_t big[3000];\nDWORD freeClusters;\nFATFS *fsp;\nFATFS vol;\n';
/** The card over SPI1 (the logger example's wiring) with the program's own main loop. */
const spi=(body,{card=true,image,mount=true,globals='',size}={})=>()=>{
 const p=halExample('sd_logger'),start=p.code.indexOf('/* USER CODE BEGIN 2 */'),end=p.code.indexOf('/* USER CODE BEGIN 3 */');if(start<0||end<0)throw new Error('the example is laid out another way');
 const loop=p.code.slice(end).replace(/\/\* USER CODE BEGIN 3 \*\/[\s\S]*?\/\* USER CODE END 3 \*\//,()=>'/* USER CODE BEGIN 3 */\n    HAL_Delay(10);\n    /* USER CODE END 3 */');
 p.code=p.code.slice(0,start).replace('int main(void) {',()=>GLOBALS+globals+'int main(void) {')+`/* USER CODE BEGIN 2 */\n${mount?'  printf("mount %d\\n", (int)f_mount(&vol, "", 1));\n':''}${body}\n  while (1) {\n    `+loop;
 if(!card){p.components=[];p.wires=[];}else{if(image!==undefined)p.components[0].cardImage=image;if(size)p.components[0].sizeMB=size;}
 return p;
};
const sdio=(body,{wide=true,wired=true}={})=>()=>{
 const p=halExample('sd_logger'),w=to=>p.wires.find(x=>x.to===to);w('part:demo:p6').from=boardPin('PD2');w('part:demo:p7').from=boardPin('PC12');w('part:demo:p5').from=boardPin('PC11');w('part:demo:p2').from=boardPin('PC8');
 p.wires=p.wires.filter(x=>x.to!=='part:demo:p9');p.wires.push({id:'d1',from:boardPin('PC9'),to:'part:demo:p3',color:'#23a68a'},{id:'d2',from:boardPin('PC10'),to:'part:demo:p4',color:'#23a68a'});if(!wired)p.wires=[];
 p.mcu.pins={PC8:pin('SDIO_D0'),...(wide?{PC9:pin('SDIO_D1'),PC10:pin('SDIO_D2'),PC11:pin('SDIO_D3')}:{}),PC12:pin('SDIO_CK'),PD2:pin('SDIO_CMD')};p.mcu.peripherals={SDIO:{enabled:true}};
 p.mcu.dma={SDIO_RX:{stream:'DMA2_Stream3',channel:4},SDIO_TX:{stream:'DMA2_Stream6',channel:4}};p.mcu.nvic={SDIO_IRQn:{enabled:true,priority:1},DMA2_Stream3_IRQn:{enabled:true,priority:1},DMA2_Stream6_IRQn:{enabled:true,priority:1}};p.mcu=validateMcu(p.mcu);
 p.code=generateHal(p.mcu,{minimal:true}).replace('int main(void) {',()=>`uint8_t block[1024], back[1024];\nHAL_SD_CardInfoTypeDef ci;\n${GLOBALS}int main(void) {`).replace('  /* USER CODE BEGIN 2 */',()=>`  /* USER CODE BEGIN 2 */\n  for (int i = 0; i < 1024; i++) block[i] = i * 7;\n  printf("init %d\\n", (int)HAL_SD_Init(&hsd));\n${body}`)
  .replace('/* USER CODE BEGIN 3 */',()=>'/* USER CODE BEGIN 3 */\n    HAL_Delay(5);')+'\nvoid HAL_SD_RxCpltCallback(SD_HandleTypeDef *h) { (void)h; printf("rx %02x%02x %u\\n", back[510], back[511], back[1]); }\nvoid HAL_SD_TxCpltCallback(SD_HandleTypeDef *h) { (void)h; printf("tx\\n"); }\n';
 return p;
};
const P=(text,call)=>`  printf("${text} %d\\n", (int)${call});\n`,OPEN=(name,mode)=>P('open',`f_open(&f, "${name}", ${mode})`),CLOSE=P('close','f_close(&f)');
const SHOWF='  printf("size %lu tell %lu eof %d\\n", (unsigned long)f_size(&f), (unsigned long)f_tell(&f), (int)f_eof(&f));\n';
const LIST='  f_opendir(&d, "/");\n  for (;;) {\n    if (f_readdir(&d, &info) || !info.fname[0]) break;\n    printf("%s %lu a=%02x d=%04x\\n", info.fname, (unsigned long)info.fsize, info.fattrib, info.fdate);\n  }\n  f_closedir(&d);\n';
const CHECK='  HAL_SD_GetCardInfo(&hsd, &ci);\n  printf("card %lu %lu type %lu state %lu hal %d err %lx\\n", ci.BlockNbr, ci.BlockSize, ci.CardType, HAL_SD_GetCardState(&hsd), (int)HAL_SD_GetState(&hsd), (unsigned long)HAL_SD_GetError(&hsd));\n';
/** [[id, () => project, ms]] */
export function sdPrograms(){
 const list=[];const add=(id,make,ms=400)=>list.push([id,make,/^(bad )?(sdio|sd |block)/.test(id)?ms+120:ms]);let filled=writeFile(formatImage(64),'/DATA/LOG.TXT',LINES(40));filled=writeFile(filled,'/B.BIN',Uint8Array.from({length:2600},(_,i)=>i*3));
 add('the logger example',()=>halExample('sd_logger'),2600);
 add('write, read back',spi(OPEN('A.TXT','FA_CREATE_ALWAYS | FA_WRITE | FA_READ')+P('write','f_write(&f, "hello card", 10, &n)')+SHOWF+P('seek','f_lseek(&f, 2)')+P('read','f_read(&f, buf, 5, &n)')+'  printf("%s %u\\n", buf, n);\n'+CLOSE));
 add('large file over clusters',spi('  for (int i = 0; i < 3000; i++) big[i] = i;\n'+OPEN('BIG.BIN','FA_CREATE_ALWAYS | FA_WRITE | FA_READ')+P('write','f_write(&f, big, 3000, &n)')+P('write','f_write(&f, big, 3000, &n)')+SHOWF+'  f_lseek(&f, 2990);\n'+P('read','f_read(&f, buf, 20, &n)')+'  printf("%u %u %u\\n", (uint8_t)buf[0], (uint8_t)buf[9], (uint8_t)buf[10]);\n'+P('truncate','f_truncate(&f)')+SHOWF+CLOSE));
 add('open modes',spi(OPEN('M.TXT','FA_READ')+OPEN('M.TXT','FA_CREATE_NEW | FA_WRITE')+P('puts','f_puts("one\\n", &f)')+CLOSE+OPEN('M.TXT','FA_CREATE_NEW | FA_WRITE')+OPEN('M.TXT','FA_OPEN_APPEND | FA_WRITE')+P('printf','f_printf(&f, "n=%d %s\\n", 42, "two")')+P('putc',"f_putc('Z', &f)")+SHOWF+CLOSE+OPEN('M.TXT','FA_OPEN_ALWAYS | FA_READ')+SHOWF+CLOSE));
 add('lines',spi(OPEN('DATA/LOG.TXT','FA_READ')+'  for (int i = 0; i < 6 && f_gets(buf, 20, &f); i++) printf("[%s]\\n", buf);\n'+SHOWF+CLOSE,{image:filled}));
 add('folders',spi(P('mkdir','f_mkdir("LOGS")')+P('mkdir','f_mkdir("LOGS")')+P('mkdir','f_mkdir("LOGS/JAN")')+P('mkdir','f_mkdir("NONE/JAN")')+OPEN('LOGS/JAN/A.TXT','FA_CREATE_ALWAYS | FA_WRITE')+'  f_puts("x", &f);\n'+CLOSE+P('unlink','f_unlink("LOGS")')+P('rename','f_rename("LOGS/JAN/A.TXT", "B.TXT")')+P('stat','f_stat("B.TXT", &info)')+'  printf("%s %lu\\n", info.fname, (unsigned long)info.fsize);\n'+P('unlink','f_unlink("LOGS/JAN")')+P('unlink','f_unlink("LOGS")')+P('unlink','f_unlink("LOGS")')+LIST));
 add('listing',spi(LIST+'  f_opendir(&d, "DATA");\n  f_readdir(&d, &info);\n  printf("%s\\n", info.fname);\n  f_readdir(&d, 0);\n  f_readdir(&d, &info);\n  printf("%s\\n", info.fname);\n  f_readdir(&d, &info);\n  printf("end %d\\n", info.fname[0]);\n'+P('closedir','f_closedir(&d)')+P('readdir','f_readdir(&d, &info)')+P('opendir','f_opendir(&d, "NOPE")'),{image:filled}));
 add('free space',spi(P('free','f_getfree("", &freeClusters, &fsp)')+'  printf("%lu %u %lu\\n", (unsigned long)freeClusters, fsp->csize, (unsigned long)fsp->n_fatent);\n'+OPEN('F.BIN','FA_CREATE_ALWAYS | FA_WRITE')+'  f_write(&f, big, 3000, &n);\n'+CLOSE+P('free','f_getfree("", &freeClusters, &fsp)')+'  printf("%lu\\n", (unsigned long)freeClusters);\n'));
 add('names refused',spi(OPEN('too-long-name.txt','FA_CREATE_ALWAYS | FA_WRITE')+OPEN('a b.txt','FA_CREATE_ALWAYS | FA_WRITE')+OPEN('A.TEXT','FA_CREATE_ALWAYS | FA_WRITE')+OPEN('','FA_CREATE_ALWAYS | FA_WRITE')+OPEN('DATA','FA_READ')+OPEN('B.BIN/X','FA_READ')+P('rename','f_rename("NO.TXT", "X.TXT")')+P('rename','f_rename("B.BIN", "DATA")')+P('stat','f_stat("NO.TXT", &info)'),{image:filled}));
 add('wrong mode, closed file',spi(OPEN('B.BIN','FA_READ')+P('write','f_write(&f, "x", 1, &n)')+P('puts','f_puts("x", &f)')+P('truncate','f_truncate(&f)')+CLOSE+P('read','f_read(&f, buf, 1, &n)')+P('close','f_close(&f)')+'  printf("%lu %d\\n", (unsigned long)f_size(&f), f_gets(buf, 5, &f) == 0);\n'+OPEN('W.TXT','FA_CREATE_ALWAYS | FA_WRITE')+P('read','f_read(&f, buf, 1, &n)')+P('sync','f_sync(&f)')+CLOSE,{image:filled}));
 add('seek past the end',spi(OPEN('S.BIN','FA_CREATE_ALWAYS | FA_WRITE | FA_READ')+P('seek','f_lseek(&f, 1500)')+SHOWF+'  f_write(&f, "end", 3, &n);\n'+SHOWF+CLOSE+OPEN('S.BIN','FA_READ')+P('seek','f_lseek(&f, 5000)')+SHOWF+CLOSE));
 add('two files',spi(OPEN('ONE.TXT','FA_CREATE_ALWAYS | FA_WRITE')+P('open','f_open(&g, "TWO.TXT", FA_CREATE_ALWAYS | FA_WRITE)')+'  for (int i = 0; i < 30; i++) { f_printf(&f, "one %d %d\\n", i, i * i); f_printf(&g, "two %d\\n", -i); }\n'+CLOSE+P('close','f_close(&g)')+LIST));
 add('not mounted',spi(OPEN('A.TXT','FA_READ')+P('mount','f_mount(0, "", 1)')+OPEN('A.TXT','FA_READ'),{mount:false}));add('late mount',spi(P('mount','f_mount(&vol, "", 0)')+OPEN('A.TXT','FA_CREATE_ALWAYS | FA_WRITE')+CLOSE,{mount:false}));
 add('no card',spi(OPEN('A.TXT','FA_READ')+P('mkfs','f_mkfs("", FM_ANY, 0, big, 512)'),{card:false}));add('format',spi(P('mkfs','f_mkfs("", FM_ANY, 0, big, 512)')+P('stat','f_stat("B.BIN", &info)')+LIST,{image:filled}));
 add('larger card',spi(P('free','f_getfree("", &freeClusters, &fsp)')+'  printf("%lu\\n", (unsigned long)freeClusters);\n',{image:'',size:256}));add('link driver',spi('  char path[4];\n'+P('link','FATFS_LinkDriver(&SD_Driver, path)')+'  printf("%s %d %d\\n", path, (int)BSP_SD_IsDetected(), (int)retSD);\n  printf("%lx\\n", (unsigned long)get_fattime());\n'));
 const ready=P('wide','HAL_SD_ConfigWideBusOperation(&hsd, SDIO_BUS_WIDE_4B)');
 add('sdio card',sdio(ready+CHECK),30);add('sdio one bit',sdio(CHECK+P('read','HAL_SD_ReadBlocks(&hsd, back, 0, 1, 100)')+'  printf("%02x%02x %lu\\n", back[510], back[511], HAL_GetTick());\n',{wide:false}),30);
 add('sdio wide without pins',sdio(ready+CHECK,{wide:false}),30);add('sdio no card',sdio(ready+CHECK+P('read','HAL_SD_ReadBlocks(&hsd, back, 0, 1, 100)')+P('it','HAL_SD_ReadBlocks_IT(&hsd, back, 0, 1)'),{wired:false}),30);
 add('sdio blocks',sdio(ready+P('write','HAL_SD_WriteBlocks(&hsd, block, 5000, 2, 100)')+P('read','HAL_SD_ReadBlocks(&hsd, back, 5000, 2, 100)')+'  printf("%u %u\\n", back[1], back[1023]);\n'+P('erase','HAL_SD_Erase(&hsd, 5000, 5000)')+P('read','HAL_SD_ReadBlocks(&hsd, back, 5000, 2, 100)')+'  printf("%u %u\\n", back[1], back[1023]);\n'+P('over','HAL_SD_ReadBlocks(&hsd, back, 131071, 2, 100)')+CHECK),40);
 for(const how of ['IT','DMA'])add('sdio '+how,sdio(ready+P('write',`HAL_SD_WriteBlocks_${how}(&hsd, block, 6000, 2)`)+P('again',`HAL_SD_WriteBlocks_${how}(&hsd, block, 6000, 2)`)+CHECK+'  HAL_Delay(5);\n'+CHECK+P('read',`HAL_SD_ReadBlocks_${how}(&hsd, back, 6000, 2)`)+'  HAL_Delay(5);\n'),40);
 add('sdio abort',sdio(ready+P('read','HAL_SD_ReadBlocks_IT(&hsd, back, 0, 1)')+P('abort','HAL_SD_Abort(&hsd)')+CHECK+'  HAL_Delay(5);\n'+P('timeout','HAL_SD_ReadBlocks(&hsd, back, 0, 2, 0)')+CHECK),40);add('sdio and fatfs',sdio(ready+P('mount','f_mount(&vol, "", 1)')+OPEN('A.TXT','FA_CREATE_ALWAYS | FA_WRITE')+P('puts','f_puts("over sdio\\n", &f)')+CLOSE),60);
 const bad=(id,make)=>add('bad '+id,make,60);
 bad('file pointer',spi('  f_open((FIL *)&vol, "A", FA_READ);\n'));bad('mount pointer',spi('  f_mount((FATFS *)&f, "", 1);\n',{mount:false}));bad('read length',spi(OPEN('B.BIN','FA_READ')+'  f_read(&f, buf, 65, &n);\n',{image:filled}));bad('folder pointer',spi('  f_opendir((DIR *)&f, "/");\n'));bad('info pointer',spi('  f_stat("B.BIN", (FILINFO *)&f);\n',{image:filled}));
 bad('gets length',spi(OPEN('B.BIN','FA_READ')+'  f_gets(buf, 0, &f);\n',{image:filled}));bad('sd handle',sdio('  HAL_SD_ReadBlocks((SD_HandleTypeDef *)block, back, 0, 1, 1);\n'));bad('sd not initialized',sdio('  HAL_SD_DeInit(&hsd);\n  HAL_SD_ReadBlocks(&hsd, back, 0, 1, 1);\n'));bad('block count',sdio('  HAL_SD_ReadBlocks(&hsd, back, 0, 0, 1);\n'));bad('block buffer',sdio('  HAL_SD_ReadBlocks_IT(&hsd, back, 0, 3);\n'));bad('sd call',sdio('  HAL_SD_Nothing(&hsd);\n'));
 return list;
}
const mix=(hash,text)=>{for(let i=0;i<text.length;i++){hash^=text.charCodeAt(i);hash=Math.imul(hash,16777619)>>>0;}return hash;};
export function sdTrace(make,ms){
 let r,error=null,saved=0,last='';const marks=[];
 try{r=run(make(),{storage:(id,image)=>{saved++;last=image;}});for(let t=5;t<=ms;t+=5){advance(r.s,t,5);if(t%10===0)marks.push([r.output.length,r.s.runtime.steps]);}}
 catch(e){error=String(e?.message??e);}
 let files=null;try{files=r?.s.storage.files('demo').map(f=>[f.path,f.size,f.attr,f.date,f.time]);}catch(e){files=String(e.message);}
 return {error,output:r?.output??null,warnings:r?.warnings??null,marks,files,saved,image:last?[last.length,mix(2166136261,last)]:null};
}
if(process.argv[2]&&/sd-trace\.mjs$/.test(process.argv[1]??'')){
 const traces={};for(const [id,make,ms]of sdPrograms())traces[id]=sdTrace(make,ms);
 fs.writeFileSync(process.argv[2],JSON.stringify({note:'Recorded with the JavaScript SD adapter and card (src/hal-storage.js, src/sdcard.js of 1.63.71).',traces},null,1));
 const all=Object.values(traces);console.log(all.length,'programs,',all.filter(t=>t.error).length,'stop with an error,',all.reduce((n,t)=>n+(t.output?.length??0),0),'lines,',all.reduce((n,t)=>n+(t.warnings?.length??0),0),'warnings');
}
