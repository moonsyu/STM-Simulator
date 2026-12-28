// The names, choices and default settings the RA configuration window shows.
import {FPB_RA6E1,RA_PERIPHERAL_PINS,RA_WDT} from '../ra-config.js';

// Pin settings of a Renesas RA project (FPB-RA6E1), as the RA Smart Configurator's Pins tab sets them: per port pin the
// mode (output / input / IRQ / analog), the symbolic name RASC writes into bsp_pin_cfg.h, output level and drive, the
// pull-up, and for IRQ pins the trigger, priority and callback that the generated g_external_irqN instance uses.
// Peripheral pins carry an SCI UART signal (TXDn / RXDn); choosing one turns on that channel's g_uartN (r_sci_uart) stack with
// its baud rate, interrupt priority and callback, and a channel with no pin left is turned off again. A GPT GTIOCnA/B
// signal does the same for g_timerN (r_gpt): mode (PWM / periodic), period and unit, duty, cycle-end callback.
// SPI: an RSPCKn/MOSIn/MISOn/SSL0 signal turns on g_spiN (r_spi), and SCI9 can be a simple SPI master (g_sci_spi9, r_sci_spi)
// instead of a UART: its SCK9 pin or the Mode select switches it; both are also New Stack → Connectivity entries.
export const MODES=[['','Disabled'],['GPIO_Output','Output mode'],['GPIO_Input','Input mode'],['IRQ','IRQ'],['Analog','Analog mode'],['Peripheral','Peripheral mode (SCI · SPI · GPT · IIC)']];
export const signalsOf=pin=>Object.keys(RA_PERIPHERAL_PINS).filter(s=>RA_PERIPHERAL_PINS[s].includes(pin));
const SIGNAL_NOTE={TXD:'SCI 송신 · Simple SPI MOSI',RXD:'SCI 수신 · Simple SPI MISO',SCK:'Simple SPI 클록',GTIOCA:'GPT 출력 A',GTIOCB:'GPT 출력 B',SCL:'I²C 클록',SDA:'I²C 데이터',RSPCK:'SPI 클록',MOSI:'SPI 마스터 출력',MISO:'SPI 마스터 입력',SSL0:'SPI 슬레이브 선택'};
export const signalLabel=sg=>{const [id,role]=sg.split('_');return role.startsWith('GTIOC')?`${role.slice(0,5)}${id.slice(3)}${role.slice(5)} (${SIGNAL_NOTE[role]})`:`${sg} (${SIGNAL_NOTE[role]})`;};
export const PRIORITIES=(cur,none)=>(none?`<option value="" ${cur===''?'selected':''}>Disabled</option>`:'')+Array.from({length:16},(_,i)=>`<option value="${i}" ${String(i)===String(cur)?'selected':''}>Priority ${i}${i===0?' (highest)':i===15?' (lowest)':''}</option>`).join('');
export const SPI_DEFAULTS={bitrate:1000000,cpol:0,cpha:0,bitOrder:'MSB',priority:12};
export const DEFAULTS={IIC:ch=>({rate:'STANDARD',slave:0x50,callback:`i2c_master${ch}_callback`,priority:12}),SCI:ch=>({baud:115200,callback:`user_uart${ch}_callback`,priority:12}),GPT:()=>({mode:'PWM',period:1,unit:'kHz',duty:50,callback:'',priority:12}),SPI:ch=>({...SPI_DEFAULTS,ssl:'SSL0',callback:`spi${ch}_callback`})};
// The pins New Stack → Connectivity gives an SPI stack: RSPI pin group A (Arduino D10-D13) or B, SCI9 on D0/D1 and P111.
export const SPI_PIN_GROUPS={SPI1:[{P100:'SPI1_MISO',P101:'SPI1_MOSI',P102:'SPI1_RSPCK',P103:'SPI1_SSL0'},{P410:'SPI1_MISO',P411:'SPI1_MOSI',P412:'SPI1_RSPCK',P413:'SPI1_SSL0'}],SCI9:[{P109:'SCI9_TXD',P110:'SCI9_RXD',P111:'SCI9_SCK'}]};
// The pins New Stack → Connectivity gives an I2C slave stack (IIC0 on the Arduino SCL/SDA pins first).
export const IIC_PIN_GROUPS={IIC0:[{P400:'IIC0_SCL',P401:'IIC0_SDA'},{P408:'IIC0_SCL',P407:'IIC0_SDA'}],IIC1:[{P205:'IIC1_SCL',P206:'IIC1_SDA'}]};
// Stacks without pins (added from New Stack, kept until removed there).
export const PINLESS=['WDT','IWDT','RTC','LPM','FLASH','ELC','USB','CAN0'];
export const STACK_NAMES={WDT:['g_wdt0','Watchdog (r_wdt)'],IWDT:['g_iwdt0','Independent Watchdog (r_iwdt)'],RTC:['g_rtc0','Realtime Clock (r_rtc)'],LPM:['g_lpm0','Low Power Modes (r_lpm)'],FLASH:['g_flash0','Flash (r_flash_hp)'],ELC:['g_elc','Event Link Controller (r_elc)'],USB:['g_basic0','USB PCDC (r_usb_basic · r_usb_pcdc)'],CAN0:['g_can0','CAN (r_can)']};
// Transfer stacks (feature 36): g_transferN with r_dtc or r_dmac, any number of them (New Stack → Transfer).
export const isTransfer=id=>/^TRANSFER\d+$/.test(id);
export const EVENT_LABEL=ev=>ev==='SOFTWARE'?'Software start (R_DMAC_SoftwareStart)':ev.replace(/_/g,' ');
// New Stack groups of the pin-less stacks, as RASC files them (Power → Low Power Modes).
export const PINLESS_GROUPS=[['Monitoring · System',['WDT','IWDT','RTC','ELC']],['Power',['LPM']],['Storage',['FLASH']]];
export const SUBCLOCK_NOTE='FPB-RA6E1에는 32.768 kHz 크리스털 X2가 실장되어 있지만 E25/E26이 열려 있어 그대로는 서브 클록이 돌지 않습니다(XCIN/XCOUT은 J3로만 나옴). 실물 보드에서 Sub-Clock을 쓰려면 E25/E26을 닫으세요.';
export const WDT_DEFAULTS=id=>({enabled:true,...(id==='WDT'?{startMode:'REGISTER'}:{}),...RA_WDT[id].defaults,windowStart:100,windowEnd:0,reset:'RESET',stopInSleep:false,callback:''});
export const hexAddr=v=>'0x'+v.toString(16).toUpperCase().padStart(8,'0');
export const ARDUINO_OF=Object.fromEntries(Object.entries(FPB_RA6E1.arduino).map(([k,v])=>[v,k]));
export const NOTES={P408:'LED1 (녹색, 보드 내장 · 직렬 10 kΩ)',P407:'LED2 (녹색, 보드 내장 · 직렬 10 kΩ)',P205:'S1 사용자 스위치 (보드 내장, 누르면 LOW · 10 kΩ 풀업 R17)',P014:'Arduino 헤더의 RESET 핀(J2-3) · 10 kΩ 풀업 R4 — MCU의 RES#가 아니라 GPIO라서 LOW로 당겨도 리셋되지 않습니다',P400:'Arduino SCL · 2.2 kΩ 풀업 (보드)',P401:'Arduino SDA · 2.2 kΩ 풀업 (보드)'};
