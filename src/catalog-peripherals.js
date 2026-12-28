// Transaction models for the board's CAN and I2S routes used by catalog examples.
// CAN normal mode reports missing ACK; only explicit loopback returns a sent frame.
export const CATALOG_HAL_CONSTANTS={CAN1:'CAN1',SPI2:'SPI2',GPIO_AF9_CAN1:9,GPIO_AF5_SPI2:5,
 CAN_MODE_NORMAL:0,CAN_MODE_LOOPBACK:0x40000000,CAN_SJW_1TQ:0,CAN_BS1_13TQ:0xc0000,CAN_BS2_2TQ:0x100000,
 CAN_FILTERMODE_IDMASK:0,CAN_FILTERSCALE_32BIT:1,CAN_RX_FIFO0:0,CAN_ID_STD:0,CAN_RTR_DATA:0,HAL_CAN_ERROR_ACK:32,
 I2S_MODE_MASTER_TX:512,I2S_STANDARD_PHILIPS:0,I2S_DATAFORMAT_16B:0,I2S_MCLKOUTPUT_DISABLE:0,I2S_CPOL_LOW:0,I2S_CLOCK_PLL:0,I2S_FULLDUPLEXMODE_DISABLE:0,I2S_AUDIOFREQ_16K:16000,
 RCC_PERIPHCLK_I2S_APB1:1,RCC_I2SAPB1CLKSOURCE_PLLI2S:0,RCC_MCO1:0,RCC_MCO1SOURCE_HSI:0,RCC_MCODIV_1:0};
const PARTS={catalog_can:[[3,'PB9'],[4,'PB8']],catalog_i2s:[[3,'PB15'],[4,'PB13'],[5,'PB12']]},SD=p=>`part:${p.id}:p7`;
/** The HAL calls and the checks are in Rust (rust/stm-core/src/interp/halroutes.rs, feature 62 stage 7) and run beside the
 *  program there; here is the part on the pins and what it shows. */
export class CatalogPeripherals {
 constructor(hal){this.hal=hal;}
 /** The powered part of a kind whose terminals are on the route's pins. */
 part(type){const b=this.hal.buses;return b.project.components.find(p=>p.type===type&&b.powered(p)&&PARTS[type].every(([n,signal])=>b.same(b.terminal(p,n),b.pin(signal))));}
 bind(r){
  const {buses}=this.hal;
  Object.assign(r._hostFns,{'routes.clock':(pin,hz)=>{(buses.clocks??=new Map()).set(pin,hz);},
   'routes.part':type=>{const p=this.part(type);return p?buses.result()?.voltage(SD(p))??0:undefined;},
   'routes.audio':({values:samples},{values:[rate,frequency,rms,duration]})=>{const s=this.part('catalog_i2s').catalogState;Object.assign(s,{samples,rate,frames:(s.frames||0)+samples.length,at:r.microTime,until:r.microTime+duration*1000,frequency,rms});},
   'routes.can':(transmitted,errors,lastId,{values:lastData},loopback)=>{const p=this.part('catalog_can');if(p)Object.assign(p.catalogState,{transmitted,errors,lastId,lastData,loopback});}});
 }
 transmit(args,r){return r._drive(()=>r._spawn(157,'HAL_I2S_Transmit',...args));}
 call(name,args,r){return r._list(156,0,0,name,...args)[0];}
 update(project,result,us){
  if(!result||result.fault)return;const bus=this.hal.buses;
  for(const p of project.components.filter(p=>['catalog_can','catalog_i2s'].includes(p.type))){const powered=bus.powered(p),s=p.catalogState;Object.assign(result.parts[p.id]??={},s,{powered,on:powered&&p.type==='catalog_i2s'&&(result.voltage(SD(p))??0)>.16&&us<=(s.until??-1)+3000&&s.rms>0});}
 }
}
