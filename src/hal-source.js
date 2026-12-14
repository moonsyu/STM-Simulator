import {programOf} from './parser.js';
import {familyProfile} from './mcu-family.js';
import {MAX_SOURCE_FILES} from './source-files.js';
import {rustFn,rustTable} from './rust-core.js';

// The HAL structure layouts, the type names that are plain integers, and compiling a HAL project are in Rust
// (rust/stm-core/src/chal.rs; feature 62). The layouts are interpreter values, not STM32 register or ABI definitions:
// `field` is a uint32_t, `field:Type` another type, `field:type[n]` an array.
const TABLES=rustTable('hal_source_tables');
export const HAL_STRUCTS=TABLES.structs;
/** The layouts of a family: the F1's own (stm32f1xx_hal_*.h) where they differ, without the F4-only types. */
export function halStructs(family){return familyProfile(family).pinMux==='remap'?TABLES.f1Structs:HAL_STRUCTS;}
export const HAL_ALIASES=TABLES.aliases;
const systemHeaders=prefix=>new Set(['main.h',`${prefix}_hal.h`,`${prefix}.h`,'stdint.h','stddef.h','stdbool.h','string.h','stdlib.h','ctype.h','stdio.h','math.h',`${prefix}_it.h`,`${prefix}_hal_conf.h`,'fatfs.h','ff.h','ff_gen_drv.h','diskio.h','sd_diskio.h','user_diskio.h','bsp_driver_sd.h','fatfs_platform.h',...['gpio','gpio_ex','uart','usart','tim','tim_ex','adc','adc_ex','i2c','spi','rcc','rcc_ex','cortex','pwr','pwr_ex','dma','dma_ex','dcmi','sd','uart_ex'].map(n=>`${prefix}_hal_${n}.h`)]);
// The preprocessor is in Rust (rust/stm-core/src/cprep.rs; feature 62): comments go, #include of a project file is put
// in place, conditional blocks are kept or dropped, object-like macros stay as #define lines and function-like macros
// are expanded as text. These are what the JavaScript callers import.
const refused=failed=>{const error=new Error(failed.message);if(failed.location)error.location=failed.location;return error;};
/**
 * Whether an #if / #elif condition holds: defined(X) / defined X, macros (their value, an empty one counts as 1), integer
 * literals and the integer operators. A name that is not a macro is 0, as in C.
 */
export function evalCondition(text,definitions){
  const answer=rustFn('c_condition',text,[...definitions]);if(answer.failed)throw refused(answer.failed);return answer.value;
}
// Replaces NAME(args) of function-like macros in a code line (comments already removed; string and character literals
// are left alone). Arguments are split at top-level commas; nested and repeated use is expanded up to 20 rounds.
export function expandMacros(line,macros){
  if(!macros.size)return line;
  const answer=rustFn('c_expand',line,[...macros]);if(answer.failed)throw refused(answer.failed);return answer.text;
}
/** For tests: sees every project the preprocessor is given. */
export const prepProbe={seen:null};
// options.headers / options.defines / options.virtual: another SDK's headers (FSP, fsp-interp.js) — the names that
// read as empty, the macros defined from the start, and header texts the project does not hold itself.
export function prepareHalSource(source,files=[],options={}){
  prepProbe.seen?.(source,files,options);
  if(typeof source!=='string'||source.length>300000||!Array.isArray(files)||files.length>MAX_SOURCE_FILES)throw new Error('HAL 소스 크기 또는 파일 수 한도를 넘었습니다.');
  const hal=options.headers?null:familyProfile(options.family).hal;
  const answer=rustFn('c_prepare',source,files.map(file=>file&&typeof file==='object'?{name:file.name,text:file.text}:null),
    {headers:[...(options.headers??systemHeaders(hal.prefix))],defines:[...(options.defines??[[hal.define,'1'],['USE_HAL_DRIVER','1']])],virtual:options.virtual||{}});
  if(answer.failed)throw refused(answer.failed);
  return options.withMap?{text:answer.text,sourceMap:answer.sourceMap}:answer.text;
}
/** The program of a HAL project: main.c and its other sources preprocessed and parsed. */
export function compileHal(source,files=[],family){
  const id=familyProfile(family).id;
  if(typeof source!=='string'||!Array.isArray(files))throw new Error('HAL 소스 크기 또는 파일 수 한도를 넘었습니다.');
  const answer=rustFn('c_compile_hal',source,files.map(file=>file&&typeof file==='object'?{name:file.name,text:file.text}:null),id);
  if(answer.failed)throw refused(answer.failed);
  return programOf(answer.program);
}
