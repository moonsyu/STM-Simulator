// The FSP stand-in header and compileFsp as src/fsp-*.js had them before they moved to Rust (feature 62 stage 6):
// tests/unit/fsp-prelude-moved.test.js compares the two. The type texts are the data files the Rust side reads.
import fs from 'node:fs';
import {compile} from '../../../src/parser.js';
import {prepareHalSource} from '../../../src/hal-source.js';
import {baseName} from '../../../src/source-files.js';
import {validateRaMcu,raPinName,raLpmMask,RA_LPM_WAKE_BITS,RA_LPM_CANCEL_BITS,RA_ELC_PERIPHERALS} from '../../../src/ra-config.js';
import {raInstances,raIoName,raVectors,pinCfgWord} from '../../../src/ra-generator.js';

const types=name=>fs.readFileSync(new URL(`../../../rust/stm-core/src/data/fsp/${name}.h`,import.meta.url),'utf8').replace(/\r\n/g,'\n');
const TYPES=types('types'),TRANSFER_TYPES=types('transfer'),RSPI_TYPES=types('rspi'),SCI_SPI_TYPES=types('sci_spi'),LPM_TYPES=types('lpm'),FLASH_TYPES=types('flash'),USB_TYPES=types('usb'),CAN_TYPES=types('can');
const hex=(n,w=4)=>'0x'+(n>>>0).toString(16).toUpperCase().padStart(w,'0');

// Object-like macros of the FSP headers that stand for a name or for nothing; the interpreter's preprocessor keeps
// object-like macros as constants, so these are replaced in the project's text before it (lines stay where they are).
export const FSP_ALIASES=Object.freeze({FSP_CPP_HEADER:'',FSP_CPP_FOOTER:'',FSP_HEADER:'',FSP_FOOTER:'',BSP_CMSE_NONSECURE_ENTRY:'',BSP_DONT_REMOVE:'',DTC_TRANSFER_INFO_ALIGNMENT:'',
 IOPORT_CFG_CTRL:'g_ioport_ctrl',IOPORT_CFG_NAME:'g_bsp_pin_cfg',IOPORT_CFG_OPEN:'R_IOPORT_Open'});
// FSP and generated headers that resolve to the prelude (it has a guard, so including several is fine); the C
// library headers read as empty.
const FSP_HEADERS=['hal_data.h','common_data.h','bsp_pin_cfg.h','vector_data.h','bsp_api.h','bsp_cfg.h','bsp_clock_cfg.h','board.h','board_cfg.h','fsp_common_api.h','r_ioport.h','r_ioport_api.h','r_icu.h','r_external_irq_api.h','r_sci_uart.h','r_uart_api.h','r_gpt.h','r_timer_api.h','r_agt.h','r_adc.h','r_adc_api.h','r_iic_master.h','r_i2c_master_api.h','r_spi.h','r_sci_spi.h','r_spi_api.h','r_wdt.h','r_iwdt.h','r_wdt_api.h','r_rtc.h','r_rtc_api.h','r_iic_slave.h','r_i2c_slave_api.h','r_lpm.h','r_lpm_api.h','r_flash_hp.h','r_flash_api.h','r_elc.h','r_elc_api.h','r_dtc.h','r_dmac.h','r_transfer_api.h','bsp_io.h','bsp_delay.h','bsp_common.h','r_usb_basic.h','r_usb_basic_api.h','r_usb_pcdc_api.h','r_can.h','r_can_api.h'];
const C_HEADERS=new Set(['stdint.h','stddef.h','stdbool.h','string.h','stdlib.h','stdio.h','ctype.h','math.h','limits.h','time.h']);
// Generated and FSP source folders of the project tree: built by ARM GCC only (the prelude stands in for them here).
const FSP_FILE=/^(ra|ra_gen|ra_cfg|script)\//;


const transferPrelude=(()=>{
const SIZE_ENUM={1:'TRANSFER_SIZE_1_BYTE',2:'TRANSFER_SIZE_2_BYTE',4:'TRANSFER_SIZE_4_BYTE'};
/** g_elc and g_transferN of hal_data.c for the stand-in header (`inst` from raInstances, `vec(k)` the vector macro). */
function transferPrelude(inst,vec){
 const out=[];
 for(const t of inst.transfers){
  const m=t.own?{mode:'NORMAL',size:1,srcMode:t.own.tx?'INCREMENTED':'FIXED',destMode:t.own.tx?'FIXED':'INCREMENTED',repeatArea:'SOURCE',irq:'END'}:t,dtc=t.driver==='DTC';
  out.push(`${dtc?'dtc':'dmac'}_instance_ctrl_t ${t.name}_ctrl;`,
   `transfer_info_t ${t.name}_info = { .transfer_settings_word_b = { .dest_addr_mode = TRANSFER_ADDR_MODE_${m.destMode}, .repeat_area = TRANSFER_REPEAT_AREA_${m.repeatArea}, .irq = TRANSFER_IRQ_${m.irq}, .chain_mode = TRANSFER_CHAIN_MODE_DISABLED, .src_addr_mode = TRANSFER_ADDR_MODE_${m.srcMode}, .size = ${SIZE_ENUM[m.size]}, .mode = TRANSFER_MODE_${m.mode} }, .p_dest = NULL, .p_src = NULL, .num_blocks = ${t.own?0:t.blocks}, .length = ${t.own?0:t.length} };`,
   dtc?`const dtc_extended_cfg_t ${t.name}_cfg_extend = { .activation_source = ${vec(t.activation)} };`
    :`const dmac_extended_cfg_t ${t.name}_extend = { .offset = 1, .src_buffer_size = 1, .irq = ${t.callback?vec(`DMAC${t.channel}_INT`):'FSP_INVALID_VECTOR'}, .ipl = ${t.callback?`(${t.priority})`:'(BSP_IRQ_DISABLED)'}, .channel = ${t.channel}, .p_context = NULL, .activation_source = ${t.activation==='SOFTWARE'?'ELC_EVENT_NONE':'ELC_EVENT_'+t.activation} };`,
   `const transfer_cfg_t ${t.name}_cfg = { .p_info = &${t.name}_info, .p_extend = &${t.name}_${dtc?'cfg_extend':'extend'} };`,
   `const transfer_instance_t ${t.name} = { .p_ctrl = &${t.name}_ctrl, .p_cfg = &${t.name}_cfg, .p_api = NULL };`,
   ...(t.callback?[`void ${t.callback}(dmac_callback_args_t * p_args);`]:[]));
 }
 if(inst.elc){
  const links=Object.entries(inst.elcLinks||{}).map(([k,ev])=>`[${RA_ELC_PERIPHERALS[k]}] = ELC_EVENT_${ev}`);
  out.push('elc_instance_ctrl_t g_elc_ctrl;',`const elc_cfg_t g_elc_cfg = { .link = { ${links.length?links.join(', '):'[0] = ELC_EVENT_NONE'} }, .p_extend = NULL };`,'const elc_instance_t g_elc = { .p_ctrl = &g_elc_ctrl, .p_cfg = &g_elc_cfg, .p_api = NULL };');
 }
 return out;
}

return transferPrelude;
})();
const flashPrelude=(()=>{
function flashPrelude(t,vec){
 return ['flash_hp_instance_ctrl_t g_flash0_ctrl;',`const flash_cfg_t g_flash0_cfg = { .data_flash_bgo = ${t.bgo?'true':'false'}, .p_context = NULL, .p_extend = NULL, .irq = ${t.bgo?vec('FCU_FRDYI'):'FSP_INVALID_VECTOR'}, .err_irq = ${t.bgo?vec('FCU_FIFERR'):'FSP_INVALID_VECTOR'}, .err_ipl = ${t.bgo?`(${t.errorPriority})`:'(BSP_IRQ_DISABLED)'}, .ipl = ${t.bgo?`(${t.readyPriority})`:'(BSP_IRQ_DISABLED)'} };`,
  'const flash_instance_t g_flash0 = { .p_ctrl = &g_flash0_ctrl, .p_cfg = &g_flash0_cfg, .p_api = NULL };',...(t.callback?[`void ${t.callback}(flash_callback_args_t * p_args);`]:[])];
}
return flashPrelude;
})();
const usbPrelude=(()=>{
function usbPrelude(t,vec){
 return [...(t.callback?[`void ${t.callback}(usb_callback_args_t * p_args);`]:[]),'const usb_descriptor_t g_usb_descriptor = { NULL, NULL, NULL, NULL, NULL, 7 };','usb_instance_ctrl_t g_basic0_ctrl;',
  `const usb_cfg_t g_basic0_cfg = { .usb_mode = USB_MODE_PERI, .usb_speed = USB_SPEED_FS, .module_number = 0, .type = USB_CLASS_PCDC, .p_usb_reg = (usb_descriptor_t *) &g_usb_descriptor, .usb_complience_cb = NULL, .irq = ${vec('USBFS_INT')}, .irq_r = ${vec('USBFS_RESUME')}, .irq_d0 = FSP_INVALID_VECTOR, .irq_d1 = FSP_INVALID_VECTOR, .hsirq = FSP_INVALID_VECTOR, .hsirq_d0 = FSP_INVALID_VECTOR, .hsirq_d1 = FSP_INVALID_VECTOR, .ipl = (${t.priority}), .ipl_r = (${t.resumePriority}), .ipl_d0 = (BSP_IRQ_DISABLED), .ipl_d1 = (BSP_IRQ_DISABLED), .hsipl = (BSP_IRQ_DISABLED), .hsipl_d0 = (BSP_IRQ_DISABLED), .hsipl_d1 = (BSP_IRQ_DISABLED), .p_usb_apl_callback = ${t.callback||'NULL'}, .p_context = NULL, .p_transfer_tx = NULL, .p_transfer_rx = NULL, .p_extend = NULL };`,
  'const usb_instance_t g_basic0 = { .p_ctrl = &g_basic0_ctrl, .p_cfg = &g_basic0_cfg, .p_api = NULL };'];
}

return usbPrelude;
})();
const canPrelude=(()=>{
function canPrelude(t,vec){
 const hex=(n,w)=>'0x'+(n>>>0).toString(16).toUpperCase().padStart(w,'0'),idMode=t.idMode==='EXTENDED'?'CAN_ID_MODE_EXTENDED':'CAN_ID_MODE_STANDARD';
 const mb=m=>`{ .mailbox_id = ${hex(m.id,3)}, .id_mode = ${idMode}, .frame_type = CAN_FRAME_TYPE_DATA, .mailbox_type = ${m.type==='RECEIVE'?'CAN_MAILBOX_RECEIVE':'CAN_MAILBOX_TRANSMIT'} }`;
 return [`void ${t.callback}(can_callback_args_t * p_args);`,'can_instance_ctrl_t g_can0_ctrl;',
  `can_bit_timing_cfg_t g_can0_bit_timing_cfg = { .baud_rate_prescaler = ${t.timing.brp}, .time_segment_1 = ${t.timing.tseg1}, .time_segment_2 = ${t.timing.tseg2}, .synchronization_jump_width = ${t.timing.sjw} };`,
  `uint32_t g_can0_mailbox_mask[8] = { ${hex(t.mask,8)}, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF, 0x1FFFFFFF };`,
  `can_mailbox_t g_can0_mailbox[32] = { ${[...t.mailboxes,...Array.from({length:28},()=>({id:0,type:'TRANSMIT'}))].map(mb).join(', ')} };`,
  `const can_extended_cfg_t g_can0_extended_cfg = { .clock_source = CAN_CLOCK_SOURCE_PCLKB, .p_mailbox_mask = &g_can0_mailbox_mask[0], .p_mailbox = &g_can0_mailbox[0], .global_id_mode = ${t.idMode==='EXTENDED'?'CAN_GLOBAL_ID_MODE_EXTENDED':'CAN_GLOBAL_ID_MODE_STANDARD'}, .mailbox_count = 4, .message_mode = CAN_MESSAGE_MODE_OVERWRITE, .p_fifo_int_cfg = NULL, .p_rx_fifo_cfg = NULL };`,
  `const can_cfg_t g_can0_cfg = { .channel = 0, .p_bit_timing = &g_can0_bit_timing_cfg, .p_callback = ${t.callback}, .p_context = NULL, .p_extend = &g_can0_extended_cfg, .ipl = (${t.priority}), .error_irq = ${vec('CAN0_ERROR')}, .rx_irq = ${vec('CAN0_MAILBOX_RX')}, .tx_irq = ${vec('CAN0_MAILBOX_TX')} };`,
  'const can_instance_t g_can0 = { .p_ctrl = &g_can0_ctrl, .p_cfg = &g_can0_cfg, .p_api = NULL };'];
}

return canPrelude;
})();

/** The prelude's text for a checked RA configuration: types, the pin symbols and the Stacks instances of hal_data.c. */
export function fspPrelude(mcu){
 const inst=raInstances(mcu),{irqs,uarts,gpts,adc,agts,iics,spis,sciSpis,wdts,rtc,iicSlaves,lpm,flash}=inst,vectors=raVectors(mcu),vec=k=>vectors.some(v=>v.vector===k)?`VECTOR_NUMBER_${k}`:'FSP_INVALID_VECTOR';
 const pins=Object.entries(mcu.pins||{}).sort(([a],[b])=>raPinName(a).localeCompare(raPinName(b)));
 const ipl=(name,p)=>name?`(${p})`:'(BSP_IRQ_DISABLED)';
 const out=['#ifndef FSP_INTERP_PRELUDE_H','#define FSP_INTERP_PRELUDE_H',TYPES,TRANSFER_TYPES,
  `#define VECTOR_DATA_IRQ_COUNT (${vectors.length})`,`#define BSP_ICU_VECTOR_NUM_ENTRIES (${Math.max(1,vectors.length)})`,...vectors.flatMap(v=>[`#define VECTOR_NUMBER_${v.vector} ((IRQn_Type) ${v.index})`,`#define ${v.vector}_IRQn ((IRQn_Type) ${v.index})`]),
  ...pins.filter(([,p])=>p.label).map(([pin,p])=>`#define ${p.label} (${raIoName(pin)})`),
  'ioport_instance_ctrl_t g_ioport_ctrl;',
  ...(pins.length?[`const ioport_pin_cfg_t g_bsp_pin_cfg_data[${pins.length}] = {\n${pins.map(([pin,p])=>`    { .pin = ${raIoName(pin)}, .pin_cfg = ${pinCfgWord({...p,name:pin})} },`).join('\n')}\n};`,`const ioport_cfg_t g_bsp_pin_cfg = { .number_of_pins = ${pins.length}, .p_pin_cfg_data = &g_bsp_pin_cfg_data[0], .p_extend = NULL };`]:['const ioport_cfg_t g_bsp_pin_cfg = { .number_of_pins = 0, .p_pin_cfg_data = NULL, .p_extend = NULL };']),
  'const ioport_instance_t g_ioport = { .p_ctrl = &g_ioport_ctrl, .p_cfg = &g_bsp_pin_cfg, .p_api = NULL };'];
 // Transfers (r_dtc / r_dmac) and the ELC (feature 36): before the UARTs that point at their transfers.
 out.push(...transferPrelude(inst,vec));
 for(const i of irqs)out.push(`icu_instance_ctrl_t ${i.name}_ctrl;`,`const external_irq_cfg_t ${i.name}_cfg = { .channel = ${i.channel}, .trigger = EXTERNAL_IRQ_TRIGGER_${{FALLING:'FALLING',RISING:'RISING',BOTH:'BOTH_EDGE',LOW:'LEVEL_LOW'}[i.trigger]||'FALLING'}, .filter_enable = ${i.filter?'true':'false'}, .clock_source_div = EXTERNAL_IRQ_CLOCK_SOURCE_DIV_64, .p_context = NULL, .p_extend = NULL, .ipl = (${i.priority}), .irq = ${vec('ICU_IRQ'+i.channel)} };`,
  `const external_irq_instance_t ${i.name} = { .p_ctrl = &${i.name}_ctrl, .p_cfg = &${i.name}_cfg, .p_api = NULL };`,`void ${i.callback}(external_irq_callback_args_t * p_args);`);
 for(const u of uarts){const v=k=>vec(`SCI${u.channel}_${k}`);out.push(`sci_uart_instance_ctrl_t ${u.name}_ctrl;`,`const sci_uart_extended_cfg_t ${u.name}_cfg_extend = { .clock = 0, .rx_edge_start = 1, .noise_cancel = 0, .rx_fifo_trigger = 0xF, .flow_control = 0 };`,
  `const uart_cfg_t ${u.name}_cfg = { .channel = ${u.channel}, .data_bits = UART_DATA_BITS_8, .parity = UART_PARITY_OFF, .stop_bits = UART_STOP_BITS_1, .p_context = NULL, .p_extend = &${u.name}_cfg_extend, .rxi_ipl = (${u.priority}), .txi_ipl = (${u.priority}), .tei_ipl = (${u.priority}), .eri_ipl = (${u.priority}), .rxi_irq = ${v('RXI')}, .txi_irq = ${v('TXI')}, .tei_irq = ${v('TEI')}, .eri_irq = ${v('ERI')} };`,
  `const uart_instance_t ${u.name} = { .p_ctrl = &${u.name}_ctrl, .p_cfg = &${u.name}_cfg, .p_api = NULL };`,`void ${u.callback}(uart_callback_args_t * p_args);`);}
 const timer=(t,kind,ctrl,mode,duty,irq)=>out.push(`${ctrl} ${t.name}_ctrl;`,`const timer_cfg_t ${t.name}_cfg = { .mode = ${mode}, .period_counts = (uint32_t) ${hex(t.counts.counts,1)}, .duty_cycle_counts = ${hex(duty,1)}, .source_div = (timer_source_div_t) ${t.counts.div}, .channel = ${t.channel}, .p_context = NULL, .p_extend = NULL, .cycle_end_ipl = ${ipl(t.callback,t.priority)}, .cycle_end_irq = ${t.callback?vec(irq):'FSP_INVALID_VECTOR'} };`,
  `const timer_instance_t ${t.name} = { .p_ctrl = &${t.name}_ctrl, .p_cfg = &${t.name}_cfg, .p_api = NULL };`,...(t.callback?[`void ${t.callback}(timer_callback_args_t * p_args);`]:[]));
 for(const t of gpts)timer(t,'gpt','gpt_instance_ctrl_t',t.mode==='PWM'?'TIMER_MODE_PWM':'TIMER_MODE_PERIODIC',t.counts.duty,`GPT${t.channel}_COUNTER_OVERFLOW`);
 for(const t of agts)timer(t,'agt','agt_instance_ctrl_t','TIMER_MODE_PERIODIC',Math.floor(t.counts.counts/2),`AGT${t.channel}_INT`);
 if(adc)out.push('adc_instance_ctrl_t g_adc0_ctrl;',`const adc_cfg_t g_adc0_cfg = { .unit = 0, .mode = ${adc.mode==='CONTINUOUS'?'ADC_MODE_CONTINUOUS_SCAN':'ADC_MODE_SINGLE_SCAN'}, .resolution = ADC_RESOLUTION_${adc.resolution}_BIT, .alignment = ADC_ALIGNMENT_RIGHT, .trigger = 0xF, .p_context = NULL, .p_extend = NULL, .scan_end_irq = ${adc.callback?vec('ADC0_SCAN_END'):'FSP_INVALID_VECTOR'}, .scan_end_ipl = ${ipl(adc.callback,adc.priority)} };`,
  `const adc_channel_cfg_t g_adc0_channel_cfg = { .scan_mask = ${adc.channels.map(c=>'ADC_MASK_CHANNEL_'+c).join(' | ')} | 0, .scan_mask_group_b = 0, .add_mask = 0, .sample_hold_mask = 0, .sample_hold_states = 24 };`,
  'const adc_instance_t g_adc0 = { .p_ctrl = &g_adc0_ctrl, .p_cfg = &g_adc0_cfg, .p_channel_cfg = &g_adc0_channel_cfg, .p_api = NULL };',...(adc.callback?[`void ${adc.callback}(adc_callback_args_t * p_args);`]:[]));
 for(const t of iics){const v=k=>vec(`IIC${t.channel}_${k}`);out.push(`iic_master_instance_ctrl_t ${t.name}_ctrl;`,`const i2c_master_cfg_t ${t.name}_cfg = { .channel = ${t.channel}, .rate = I2C_MASTER_RATE_${t.rate}, .slave = ${hex(t.slave,2)}, .addr_mode = I2C_MASTER_ADDR_MODE_7BIT, .p_context = NULL, .p_extend = NULL, .ipl = (${t.priority}), .rxi_irq = ${v('RXI')}, .txi_irq = ${v('TXI')}, .tei_irq = ${v('TEI')}, .eri_irq = ${v('ERI')} };`,
  `const i2c_master_instance_t ${t.name} = { .p_ctrl = &${t.name}_ctrl, .p_cfg = &${t.name}_cfg, .p_api = NULL };`,`void ${t.callback}(i2c_master_callback_args_t * p_args);`);}
 // SPI masters (r_spi on RSPI, r_sci_spi on an SCI channel): the driver's own types only when its header is in hal_data.h.
 const spiCfg=(t,event,ext)=>{const v=k=>vec(`${event}${t.channel}_${k}`);return [`const spi_cfg_t ${t.name}_cfg = { .channel = ${t.channel}, .rxi_irq = ${v('RXI')}, .txi_irq = ${v('TXI')}, .tei_irq = ${v('TEI')}, .eri_irq = ${v('ERI')}, .rxi_ipl = (${t.priority}), .txi_ipl = (${t.priority}), .tei_ipl = (${t.priority}), .eri_ipl = (${t.priority}), .operating_mode = SPI_MODE_MASTER, .clk_phase = ${t.cpha?'SPI_CLK_PHASE_EDGE_EVEN':'SPI_CLK_PHASE_EDGE_ODD'}, .clk_polarity = ${t.cpol?'SPI_CLK_POLARITY_HIGH':'SPI_CLK_POLARITY_LOW'}, .mode_fault = SPI_MODE_FAULT_ERROR_DISABLE, .bit_order = ${t.bitOrder==='LSB'?'SPI_BIT_ORDER_LSB_FIRST':'SPI_BIT_ORDER_MSB_FIRST'}, .p_transfer_tx = NULL, .p_transfer_rx = NULL, .p_context = NULL, .p_extend = &${ext} };`,
  `const spi_instance_t ${t.name} = { .p_ctrl = &${t.name}_ctrl, .p_cfg = &${t.name}_cfg, .p_api = NULL };`,`void ${t.callback}(spi_callback_args_t * p_args);`];};
 if(spis.length)out.push(RSPI_TYPES);
 for(const t of spis)out.push(`spi_instance_ctrl_t ${t.name}_ctrl;`,`const spi_extended_cfg_t ${t.name}_ext_cfg = { .spi_clksyn = ${t.ssl==='SSL0'?'SPI_SSL_MODE_SPI':'SPI_SSL_MODE_CLK_SYN'}, .spi_comm = SPI_COMMUNICATION_FULL_DUPLEX, .ssl_polarity = SPI_SSLP_LOW, .ssl_select = SPI_SSL_SELECT_SSL0, .mosi_idle = SPI_MOSI_IDLE_VALUE_FIXING_DISABLE, .parity = SPI_PARITY_MODE_DISABLE, .byte_swap = SPI_BYTE_SWAP_DISABLE, .spck_div = { .spbr = ${t.div.spbr}, .brdv = ${t.div.brdv} }, .spck_delay = SPI_DELAY_COUNT_1, .ssl_negation_delay = SPI_DELAY_COUNT_1, .next_access_delay = SPI_DELAY_COUNT_1, .burst_interframe_delay = SPI_BURST_TRANSFER_WITH_DELAY };`,...spiCfg(t,'SPI',`${t.name}_ext_cfg`));
 if(sciSpis.length)out.push(SCI_SPI_TYPES);
 for(const t of sciSpis)out.push(`sci_spi_instance_ctrl_t ${t.name}_ctrl;`,`const sci_spi_extended_cfg_t ${t.name}_cfg_extend = { .clk_div = { .cks = ${t.div.cks}, .brr = ${t.div.brr}, .mddr = 0 } };`,...spiCfg(t,'SCI',`${t.name}_cfg_extend`));
 for(const w of wdts)out.push(`${w.ctrl} ${w.name}_ctrl;`,`const wdt_cfg_t ${w.name}_cfg = { .timeout = WDT_TIMEOUT_${w.timeout}, .clock_division = WDT_CLOCK_DIVISION_${w.clockDiv}, .window_start = WDT_WINDOW_START_${w.windowStart}, .window_end = WDT_WINDOW_END_${w.windowEnd}, .reset_control = WDT_RESET_CONTROL_${w.reset}, .stop_control = WDT_STOP_CONTROL_${w.stopInSleep?'ENABLE':'DISABLE'}, .p_context = NULL, .p_extend = NULL };`,
  `const wdt_instance_t ${w.name} = { .p_ctrl = &${w.name}_ctrl, .p_cfg = &${w.name}_cfg, .p_api = NULL };`,...(w.callback?[`void ${w.callback}(wdt_callback_args_t * p_args);`]:[]));
 if(rtc){const ipl=p=>p==null?'(BSP_IRQ_DISABLED)':`(${p})`,irq=(k,p)=>p==null?'FSP_INVALID_VECTOR':vec('RTC_'+k);
  out.push('rtc_instance_ctrl_t g_rtc0_ctrl;',`const rtc_cfg_t g_rtc0_cfg = { .clock_source = ${rtc.clockSource==='SUBCLOCK'?'RTC_CLOCK_SOURCE_SUBCLK':'RTC_CLOCK_SOURCE_LOCO'}, .freq_compare_value = ${rtc.freqCompare}, .alarm_ipl = ${ipl(rtc.alarmPriority)}, .alarm_irq = ${irq('ALARM',rtc.alarmPriority)}, .periodic_ipl = ${ipl(rtc.periodicPriority)}, .periodic_irq = ${irq('PERIOD',rtc.periodicPriority)}, .carry_ipl = ${ipl(rtc.carryPriority)}, .carry_irq = ${irq('CARRY',rtc.carryPriority)}, .p_context = NULL, .p_extend = NULL };`,
   'const rtc_instance_t g_rtc0 = { .p_ctrl = &g_rtc0_ctrl, .p_cfg = &g_rtc0_cfg, .p_api = NULL };',...(rtc.callback?[`void ${rtc.callback}(rtc_callback_args_t * p_args);`]:[]));}
 if(lpm){const [wakeLo,wakeHi]=raLpmMask(lpm.wake,RA_LPM_WAKE_BITS),[cancel]=raLpmMask(lpm.cancel,RA_LPM_CANCEL_BITS),[edge]=raLpmMask(lpm.cancelRising,RA_LPM_CANCEL_BITS);
  out.push(LPM_TYPES,'lpm_instance_ctrl_t g_lpm0_ctrl;',`const lpm_cfg_t g_lpm0_cfg = { .low_power_mode = LPM_MODE_${lpm.mode}, .standby_wake_sources = ${hex(wakeLo,8)}, .fsp_interp_wake_sources_high = ${wakeHi}, .snooze_request_source = LPM_SNOOZE_REQUEST_RXD0_FALLING, .snooze_end_sources = 0, .snooze_cancel_sources = LPM_SNOOZE_CANCEL_SOURCE_NONE, .dtc_state_in_snooze = LPM_SNOOZE_DTC_DISABLE, .io_port_state = ${lpm.ioKeep?'LPM_IO_PORT_NO_CHANGE':'LPM_IO_PORT_RESET'}, .power_supply_state = LPM_POWER_SUPPLY_${lpm.power}, .deep_standby_cancel_source = ${hex(cancel,8)}, .deep_standby_cancel_edge = ${hex(edge,8)}, .p_extend = NULL };`,
   'const lpm_instance_t g_lpm0 = { .p_ctrl = &g_lpm0_ctrl, .p_cfg = &g_lpm0_cfg, .p_api = NULL };');}
 for(const t of iicSlaves){const v=k=>vec(`IIC${t.channel}_${k}`);out.push(`iic_slave_instance_ctrl_t ${t.name}_ctrl;`,`const i2c_slave_cfg_t ${t.name}_cfg = { .channel = ${t.channel}, .rate = I2C_SLAVE_RATE_${t.rate}, .slave = ${hex(t.slave,2)}, .general_call_enable = false, .addr_mode = I2C_SLAVE_ADDR_MODE_7BIT, .p_context = NULL, .rxi_irq = ${v('RXI')}, .txi_irq = ${v('TXI')}, .tei_irq = ${v('TEI')}, .eri_irq = ${v('ERI')}, .ipl = (${t.priority}), .eri_ipl = (${t.priority}), .clock_stretching_enable = true, .p_extend = NULL };`,
  `const i2c_slave_instance_t ${t.name} = { .p_ctrl = &${t.name}_ctrl, .p_cfg = &${t.name}_cfg, .p_api = NULL };`,`void ${t.callback}(i2c_slave_callback_args_t * p_args);`);}
 // Data flash (r_flash_hp): its types only when the stack is there, as hal_data.h includes r_flash_hp.h then.
 if(flash)out.push(FLASH_TYPES,...flashPrelude(flash,vec));
 // USB PCDC (r_usb_basic / r_usb_pcdc): their types only with the stack (hal_data.h includes them then).
 if(inst.usb)out.push(USB_TYPES,...usbPrelude(inst.usb,vec));
 // CAN (r_can, feature 40): its types only with the stack.
 if(inst.can)out.push(CAN_TYPES,...canPrelude(inst.can,vec));
 out.push('void hal_entry(void);','void g_hal_init(void);','void g_common_init(void);','void BSP_PinConfigSecurityInit(void);','#endif');
 return out.join('\n')+'\n';
}

// Replaces FSP_ALIASES in C text, leaving string and character literals and comments as they are.
function substitute(text){
 if(typeof text!=='string')return text;let out='',i=0;
 while(i<text.length){
  const c=text[i];
  if(c==='"'||c==="'"){let j=i+1;while(j<text.length&&text[j]!==c&&text[j]!=='\n'){if(text[j]==='\\')j++;j++;}out+=text.slice(i,j+1);i=j+1;continue;}
  if(c==='/'&&text[i+1]==='/'){const j=text.indexOf('\n',i);const end=j<0?text.length:j;out+=text.slice(i,end);i=end;continue;}
  if(c==='/'&&text[i+1]==='*'){const j=text.indexOf('*/',i+2);const end=j<0?text.length:j+2;out+=text.slice(i,end);i=end;continue;}
  const id=/^[A-Za-z_]\w*/.exec(text.slice(i,i+80));
  if(id){out+=Object.hasOwn(FSP_ALIASES,id[0])?FSP_ALIASES[id[0]]:id[0];i+=id[0].length;continue;}
  out+=c;i++;
 }
 return out;
}

/** An FSP project (src/hal_entry.c as `source`, its other sources as `files`) as an interpreter program. */
export function compileFsp(source,files=[],mcu){
 const config=validateRaMcu(mcu),prelude=fspPrelude(config);
 // The USB descriptors (src/r_usb_pcdc_descriptor.c, feature 41) are not read: the interpreter's driver answers with FSP's
 // template (fsp-usb.js).
 const own=(files||[]).filter(f=>!FSP_FILE.test(f?.name||'')&&baseName(f?.name||'')!=='r_usb_pcdc_descriptor.c').map(f=>({...f,text:substitute(f.text)}));
 // A project header of the same name (src/board.h) is the one GCC finds next to hal_entry.c: no stand-in for it.
 const shadowed=new Set(own.map(f=>baseName(f.name))),virtualNames=FSP_HEADERS.filter(name=>!shadowed.has(name)),virtual=Object.fromEntries(virtualNames.map(name=>[name,prelude]));
 const prepared=prepareHalSource(substitute(source),own,{withMap:true,headers:C_HEADERS,defines:[],virtual});
 let program;
 try{program=compile(prepared.text,{hal:true,entry:'hal_entry',sourceMap:prepared.sourceMap});}
 catch(error){if(!error.location){const m=/^(\d+)행:/.exec(error.message);if(m){error.location=prepared.sourceMap[Number(m[1])-1];if(error.location)error.message=error.message.replace(/^\d+행:/,`${error.location.file}:${error.location.line}:`);}}throw error;}
 if(program.functions.main){const loc=program.functions.main.loc,error=new Error(`${loc?.file??'main.c'}:${loc?.line??1}: FSP 프로젝트의 main()은 ra_gen/main.c가 만듭니다. 프로그램은 hal_entry()에 쓰세요.`);error.location=loc;throw error;}
 // Only what the stand-in itself declares is hidden from the debugger's variables, not a project header's globals.
 const prelude_=new Set(virtualNames),declared=new Set();program.preludeNames=new Set();
 for(const s of program.globals)for(const d of s.declarations||[]){declared.add(d.name);if(prelude_.has(s.loc?.file))program.preludeNames.add(d.name);}
 // Peripheral register blocks the code reaches (R_PORT4->PODR): names here, so the access stops with the reason.
 program.registers=[...new Set([...prepared.text.matchAll(/\b(R_[A-Z][A-Z0-9_]*)\s*->/g)].map(m=>m[1]))].filter(n=>!declared.has(n)&&!program.functions[n]);
 program.fsp=true;
 // FSP start-up (bsp startup + ra_gen/main.c): R_BSP_WarmStart at reset, after the clocks and after the C runtime,
 // then hal_entry().
 program.entry=[0,1,2].map(event=>({name:'R_BSP_WarmStart',args:[event],optional:true})).concat({name:'hal_entry'});
 return program;
}
