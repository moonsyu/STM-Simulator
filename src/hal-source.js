import {compile} from './parser.js';
import {familyProfile} from './mcu-family.js';
import {MAX_SOURCE_FILES} from './source-files.js';
import {rustFn} from './rust-core.js';

// These are interpreter value layouts, not STM32 register or ABI definitions.
export const HAL_STRUCTS={
  CAN_InitTypeDef:'Prescaler Mode SyncJumpWidth TimeSeg1 TimeSeg2 TimeTriggeredMode AutoBusOff AutoWakeUp AutoRetransmission ReceiveFifoLocked TransmitFifoPriority',
  CAN_HandleTypeDef:'Instance Init:CAN_InitTypeDef State ErrorCode',
  CAN_FilterTypeDef:'FilterIdHigh FilterIdLow FilterMaskIdHigh FilterMaskIdLow FilterFIFOAssignment FilterBank FilterMode FilterScale FilterActivation SlaveStartFilterBank',
  CAN_TxHeaderTypeDef:'StdId ExtId IDE RTR DLC TransmitGlobalTime',
  CAN_RxHeaderTypeDef:'StdId ExtId IDE RTR DLC Timestamp FilterMatchIndex',
  I2S_InitTypeDef:'Mode Standard DataFormat MCLKOutput AudioFreq CPOL ClockSource FullDuplexMode',
  I2S_HandleTypeDef:'Instance Init:I2S_InitTypeDef',
  RCC_PLLI2SInitTypeDef:'PLLI2SM PLLI2SN PLLI2SP PLLI2SR PLLI2SQ',
  RCC_PeriphCLKInitTypeDef:'PeriphClockSelection PLLI2S:RCC_PLLI2SInitTypeDef PLLI2SDivQ I2sApb1ClockSelection RTCClockSelection',
  RTC_InitTypeDef:'HourFormat AsynchPrediv SynchPrediv OutPut OutPutRemap OutPutPolarity OutPutType',
  RTC_TimeTypeDef:'Hours Minutes Seconds TimeFormat SubSeconds SecondFraction DayLightSaving StoreOperation',
  RTC_DateTypeDef:'WeekDay Month Date Year',
  RTC_AlarmTypeDef:'AlarmTime:RTC_TimeTypeDef AlarmMask AlarmSubSecondMask AlarmDateWeekDaySel AlarmDateWeekDay Alarm',
  RTC_HandleTypeDef:'Instance Init:RTC_InitTypeDef Lock State',
  DAC_HandleTypeDef:'Instance State Lock DMA_Handle1 DMA_Handle2 ErrorCode',
  DAC_ChannelConfTypeDef:'DAC_Trigger DAC_OutputBuffer',
  IWDG_InitTypeDef:'Prescaler Reload',IWDG_HandleTypeDef:'Instance Init:IWDG_InitTypeDef',
  WWDG_InitTypeDef:'Prescaler Window Counter EWIMode',WWDG_HandleTypeDef:'Instance Init:WWDG_InitTypeDef',

  GPIO_InitTypeDef:'Pin Mode Pull Speed Alternate',
  UART_InitTypeDef:'BaudRate WordLength StopBits Parity Mode HwFlowCtl OverSampling',
  UART_HandleTypeDef:'Instance Init:UART_InitTypeDef ErrorCode gState RxState hdmatx hdmarx RxEventType ReceptionType',
  I2C_InitTypeDef:'ClockSpeed DutyCycle OwnAddress1 AddressingMode DualAddressMode OwnAddress2 GeneralCallMode NoStretchMode',
  I2C_HandleTypeDef:'Instance Init:I2C_InitTypeDef ErrorCode hdmatx hdmarx State',
  SPI_InitTypeDef:'Mode Direction DataSize CLKPolarity CLKPhase NSS BaudRatePrescaler FirstBit TIMode CRCCalculation CRCPolynomial',
  SPI_HandleTypeDef:'Instance Init:SPI_InitTypeDef ErrorCode hdmatx hdmarx State',
  ADC_InitTypeDef:'ClockPrescaler Resolution ScanConvMode ContinuousConvMode DiscontinuousConvMode NbrOfDiscConversion ExternalTrigConvEdge ExternalTrigConv DataAlign NbrOfConversion DMAContinuousRequests EOCSelection',
  ADC_HandleTypeDef:'Instance Init:ADC_InitTypeDef ErrorCode DMA_Handle State',
  ADC_ChannelConfTypeDef:'Channel Rank SamplingTime Offset',
  TIM_Base_InitTypeDef:'Prescaler CounterMode Period ClockDivision RepetitionCounter AutoReloadPreload',
  TIM_HandleTypeDef:'Instance Init:TIM_Base_InitTypeDef Channel hdma:uint32_t[7] State',
  TIM_ClockConfigTypeDef:'ClockSource ClockPolarity ClockPrescaler ClockFilter',
  TIM_MasterConfigTypeDef:'MasterOutputTrigger MasterSlaveMode',
  TIM_BreakDeadTimeConfigTypeDef:'OffStateRunMode OffStateIDLEMode LockLevel DeadTime BreakState BreakPolarity BreakFilter AutomaticOutput',
  TIM_IC_InitTypeDef:'ICPolarity ICSelection ICPrescaler ICFilter',
  TIM_Encoder_InitTypeDef:'EncoderMode IC1Polarity IC1Selection IC1Prescaler IC1Filter IC2Polarity IC2Selection IC2Prescaler IC2Filter',
  TIM_OC_InitTypeDef:'OCMode Pulse OCPolarity OCNPolarity OCFastMode OCIdleState OCNIdleState',
  RCC_PLLInitTypeDef:'PLLState PLLSource PLLM PLLN PLLP PLLQ PLLR',
  RCC_OscInitTypeDef:'OscillatorType HSEState LSEState HSIState HSICalibrationValue LSIState PLL:RCC_PLLInitTypeDef',
  RCC_ClkInitTypeDef:'ClockType SYSCLKSource AHBCLKDivider APB1CLKDivider APB2CLKDivider',
  DMA_InitTypeDef:'Channel Direction PeriphInc MemInc PeriphDataAlignment MemDataAlignment Mode Priority FIFOMode FIFOThreshold MemBurst PeriphBurst',
  DMA_HandleTypeDef:'Instance Init:DMA_InitTypeDef Parent State ErrorCode XferCpltCallback XferHalfCpltCallback XferM1CpltCallback XferM1HalfCpltCallback XferErrorCallback XferAbortCallback',
  USART_InitTypeDef:'BaudRate WordLength StopBits Parity Mode CLKPolarity CLKPhase CLKLastBit',
  USART_HandleTypeDef:'Instance Init:USART_InitTypeDef hdmatx hdmarx State ErrorCode',
  DCMI_InitTypeDef:'SynchroMode PCKPolarity VSPolarity HSPolarity CaptureRate ExtendedDataMode SyncroCode JPEGMode ByteSelectMode ByteSelectStart LineSelectMode LineSelectStart',
  DCMI_HandleTypeDef:'Instance Init:DCMI_InitTypeDef DMA_Handle State ErrorCode XferCount XferSize XferTransferNumber pBuffPtr',
  SD_InitTypeDef:'ClockEdge ClockBypass ClockPowerSave BusWide HardwareFlowControl ClockDiv',
  HAL_SD_CardInfoTypeDef:'CardType CardVersion Class RelCardAdd BlockNbr BlockSize LogBlockNbr LogBlockSize',
  SD_HandleTypeDef:'Instance Init:SD_InitTypeDef hdmatx hdmarx State ErrorCode SdCard:HAL_SD_CardInfoTypeDef Context',
  // FatFs R0.12 object layouts as interpreter values; file state lives in the SD card model.
  FATFS:'fs_type pdrv n_fats wflag fsi_flag id n_rootdir csize n_fatent fsize volbase fatbase dirbase database winsect free_clst last_clst',
  FIL:'obj_id flag err fptr clust sect fsize sclust',
  DIR:'obj_id dptr clust sect blk_ofs',
  FILINFO:'fsize fdate ftime fattrib fname:char[13]'
};
// STM32F1 HAL layouts that differ from the F4 (stm32f1xx_hal_*.h); F4-only types are not declared for F1 sources.
const F1_STRUCTS={GPIO_InitTypeDef:'Pin Mode Pull Speed',RCC_PLLInitTypeDef:'PLLState PLLSource PLLMUL',
  RCC_OscInitTypeDef:'OscillatorType HSEState HSEPredivValue LSEState HSIState HSICalibrationValue LSIState PLL:RCC_PLLInitTypeDef',
  RCC_PeriphCLKInitTypeDef:'PeriphClockSelection RTCClockSelection AdcClockSelection UsbClockSelection',
  ADC_InitTypeDef:'DataAlign ScanConvMode ContinuousConvMode NbrOfConversion DiscontinuousConvMode NbrOfDiscConversion ExternalTrigConv',
  ADC_ChannelConfTypeDef:'Channel Rank SamplingTime',DMA_InitTypeDef:'Direction PeriphInc MemInc PeriphDataAlignment MemDataAlignment Mode Priority',
  RTC_InitTypeDef:'AsynchPrediv OutPut',RTC_TimeTypeDef:'Hours Minutes Seconds',RTC_AlarmTypeDef:'AlarmTime:RTC_TimeTypeDef Alarm',RTC_HandleTypeDef:'Instance Init:RTC_InitTypeDef DateToUpdate:RTC_DateTypeDef Lock State'};
const F4_ONLY_STRUCTS=/^(I2S_|RCC_PLLI2S|DCMI_|SD_|HAL_SD_|DAC_)/;
export function halStructs(family){
  const f1=familyProfile(family).pinMux==='remap';
  return f1?{...Object.fromEntries(Object.entries(HAL_STRUCTS).filter(([name])=>!F4_ONLY_STRUCTS.test(name))),...F1_STRUCTS}:HAL_STRUCTS;
}
export const HAL_ALIASES={FRESULT:'int',UINT:'uint32_t',BYTE:'uint8_t',WORD:'uint16_t',DWORD:'uint32_t',QWORD:'uint32_t',FSIZE_t:'uint32_t',LBA_t:'uint32_t',TCHAR:'char',DSTATUS:'uint8_t',
  HAL_SD_CardStateTypeDef:'uint32_t',HAL_DMA_StateTypeDef:'int',HAL_UART_StateTypeDef:'int',HAL_USART_StateTypeDef:'int',HAL_DCMI_StateTypeDef:'int',HAL_SD_StateTypeDef:'int',HAL_SPI_StateTypeDef:'int',HAL_I2C_StateTypeDef:'int',
  HAL_LockTypeDef:'int',HAL_RTCStateTypeDef:'int',HAL_DAC_StateTypeDef:'int',FunctionalState:'int',FlagStatus:'int',ITStatus:'int',IRQn_Type:'int',HAL_DMA_LevelCompleteTypeDef:'int',HAL_DMA_CallbackIDTypeDef:'int',HAL_UART_RxEventTypeTypeDef:'uint32_t'};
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
export function compileHal(source,files=[],family){
  const structs=Object.fromEntries(Object.entries(halStructs(family)).map(([name,fields])=>[name,fields.split(' ').map(f=>{const [key,spec='uint32_t']=f.split(':'),m=/^(\w+)\[(\d+)\]$/.exec(spec);return m?{name:key,type:m[1],constant:false,array:true,size:Number(m[2])}:{name:key,type:spec,constant:false};})]));
  const prepared=prepareHalSource(source,files,{withMap:true,family});
  try{return compile(prepared.text,{hal:true,structs,aliases:HAL_ALIASES,sourceMap:prepared.sourceMap});}
  catch(error){if(!error.location){const m=/^(\d+)행:/.exec(error.message);if(m){error.location=prepared.sourceMap[Number(m[1])-1];if(error.location)error.message=error.message.replace(/^\d+행:/,`${error.location.file}:${error.location.line}:`);}}throw error;}
}
