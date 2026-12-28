// Methods of RaPinoutPanel: the stacks that belong to pins (SCI UART / SPI, RSPI, IIC, GPT, ADC) and follow them.
import {$,esc} from '../common.js';
import {RA_RESERVED,RA_ADC_CHANNELS,RA_IIC_SLAVE_ADDRESS,raClockHz,raSpiBitrate,raSciSpiBitrate} from '../ra-config.js';
import {PRIORITIES,SPI_DEFAULTS,DEFAULTS,SPI_PIN_GROUPS,IIC_PIN_GROUPS,PINLESS,isTransfer} from './names.js';

export const channelStacks={
 // An IIC channel as a master (r_iic_master) or a slave (r_iic_slave): the default callback name and address follow the
 // mode unless they were changed.
 iicMode(id,mode){
  const ch=id.slice(3),per=this.draft.peripherals||={},u=per[id]={...DEFAULTS.IIC(ch),...per[id]},was=u.mode==='SLAVE'?'slave':'master',now=mode==='SLAVE'?'slave':'master';
  if(was===now)return;
  if(u.callback===`i2c_${was}${ch}_callback`)u.callback=`i2c_${now}${ch}_callback`;
  if(now==='slave'){u.mode='SLAVE';if(u.slave===0x50||u.slave<0x08||u.slave>0x77)u.slave=RA_IIC_SLAVE_ADDRESS;}else{delete u.mode;if(u.slave===RA_IIC_SLAVE_ADDRESS)u.slave=0x50;}
 },
 // New Stack → Connectivity → I2C Slave: the channel's SCL/SDA pins (IIC0: Arduino SCL/SDA) get the signals.
 addIicSlaveStack(id){
  const pins=this.draft.pins,free=q=>!pins[q]&&!RA_RESERVED[q],group=IIC_PIN_GROUPS[id]?.find(g=>Object.keys(g).every(free));
  if(!group){$('ra-pinout-error').textContent=`${id}: 핀(${IIC_PIN_GROUPS[id].map(g=>Object.keys(g).join('·')).join(' 또는 ')})이 다른 기능에 쓰이고 있습니다${id==='IIC1'?' (P205는 보드의 S1 스위치 · IRQ1 핀입니다)':''}. Pins 탭에서 비우세요.`;return;}
  for(const [pin,signal]of Object.entries(group))pins[pin]={function:'Peripheral',signal};
  this.syncChannels();this.iicMode(id,'SLAVE');this.validate();this.renderStacks();
 },
 // A channel is on while one of its pins is set (its settings stay when it goes off); a periodic GPT timer needs no pin and
 // stays as it is.
 syncChannels(){
  const used=new Set(Object.values(this.draft.pins).filter(p=>p.function==='Peripheral').map(p=>p.signal.split('_')[0])),per=this.draft.peripherals||={};
  for(const id of used)per[id]={...DEFAULTS[id.slice(0,3)](id.slice(3)),...per[id],enabled:true};
  // SPI: the SSL0 pin decides hardware slave select (4-wire) or none (3-wire, CS from a GPIO); an SCK pin makes the SCI
  // channel a simple SPI master.
  const signals=new Set(Object.values(this.draft.pins).filter(p=>p.function==='Peripheral').map(p=>p.signal));
  for(const id of used)if(id.startsWith('SPI'))per[id].ssl=signals.has(id+'_SSL0')?'SSL0':'NONE';
  for(const id of used)if(signals.has(id+'_SCK')&&per[id].mode!=='SPI')this.sciMode(id,'SPI');
  // ADC0 is on while a pin with an AN channel is set to Analog.
  if(Object.entries(this.draft.pins).some(([q,x])=>x.function==='Analog'&&RA_ADC_CHANNELS[q]!=null))used.add('ADC0');
  if(used.has('ADC0'))per.ADC0={mode:'SINGLE',resolution:12,callback:'',priority:12,...per.ADC0,enabled:true};
  // A UART's transfers go on and off with the UART (they are its sub-stacks).
  for(const [id,u]of Object.entries(per))if(/^SCI\d$/.test(id))for(const k of ['transferTx','transferRx'])if(u?.[k]&&per[u[k]])per[u[k]].enabled=used.has(id)&&u.mode!=='SPI';
  for(const id of Object.keys(per))if(!used.has(id)&&!id.startsWith('AGT')&&!PINLESS.includes(id)&&!isTransfer(id)&&!(id.startsWith('GPT')&&per[id].mode==='PERIODIC'))per[id].enabled=false;
 },
 // The Properties of an SPI master stack (r_spi or r_sci_spi), shown on its pins and in the Stacks tab.
 spiFields(id,u){
  const sci=id.startsWith('SCI'),ch=id.replace(/\D/g,''),g=sci?`g_sci_spi${ch}`:`g_spi${ch}`,pclka=raClockHz(this.draft,'pclka'),attr=k=>`data-ra-spi="${k}" data-ra-spi-id="${id}"`;
  let info='';
  try{if(sci){const c=raSciSpiBitrate(pclka,u.bitrate);info=`PCLKA ${pclka/1e6} MHz / (4 × ${4**c.cks} × ${c.brr+1}) · CKS ${c.cks} · BRR ${c.brr} → ${Math.round(c.actual)} bps`;}else{const c=raSpiBitrate(pclka,u.bitrate);info=`PCLKA ${pclka/1e6} MHz / (2 × ${c.spbr+1} × ${2**c.brdv}) · SPBR ${c.spbr} · BRDV ${c.brdv} → ${Math.round(c.actual)} bps`;}}catch(error){info=error.message;}
  const sel=(k,opts)=>`<select ${attr(k)}>${opts.map(([v,l])=>`<option value="${v}" ${String(v)===String(u[k])?'selected':''}>${l}</option>`).join('')}</select>`;
  const ssl=sci?'Slave Select: 없음 — r_sci_spi는 CS를 내지 않으니 GPIO 출력 핀으로 CS를 직접 내리고 올립니다.'
   :u.ssl==='SSL0'?`Slave Select: SSL0 (${Object.entries(this.draft.pins).find(([,p])=>p.signal===id+'_SSL0')?.[0]}) — SPI Operation(4-wire). RSPI가 전송마다 SSL0을 LOW로 내리고 끝나면 올립니다.`
   :'Slave Select: 사용 안 함 — Clock Synchronous Operation(3-wire). SSL0 핀(P103 · D10 또는 P413)을 정하면 SSL0을 쓰고, 아니면 GPIO 출력 핀으로 CS를 내립니다.';
  return `<label>Operating Mode<select disabled><option>Master</option></select></label><label>Bitrate<input type="number" ${attr('bitrate')} min="1000" step="1" value="${u.bitrate}"></label><p class="form-hint">${esc(info)}</p><label>Clock Phase${sel('cpha',[[0,'Data sampling on odd edge, data variation on even edge'],[1,'Data sampling on even edge, data variation on odd edge']])}</label><label>Clock Polarity${sel('cpol',[[0,'Low when idle'],[1,'High when idle']])}</label><label>Bit Order${sel('bitOrder',[['MSB','MSB First'],['LSB','LSB First']])}</label><label>Callback<input ${attr('callback')} value="${esc(u.callback)}" spellcheck="false"></label><label>Interrupt Priority<select ${attr('priority')}>${PRIORITIES(u.priority)}</select></label><p class="form-hint">${esc(ssl)}</p><p class="form-hint">hal_entry()에서 R_${sci?'SCI_SPI':'SPI'}_Open(&amp;${g}_ctrl, &amp;${g}_cfg) 후 R_${sci?'SCI_SPI':'SPI'}_Write · Read · WriteRead(…, SPI_BIT_WIDTH_8_BITS)를 부르고, 콜백에서 SPI_EVENT_TRANSFER_COMPLETE를 받습니다.${sci?' 8비트 프레임만 됩니다.':' 비트 폭(8 · 16 · 32비트)은 호출마다 정합니다.'}</p>`;
 },
 spiValue(el){const id=el.dataset.raSpiId,k=el.dataset.raSpi,u=this.draft.peripherals?.[id];if(!u)return;const v=el.value.trim();u[k]=['bitOrder','callback'].includes(k)?v:Number(v);},
 // SCI channel as UART or simple SPI: the callback follows the mode while it still has the other mode's default name.
 sciMode(id,mode){
  const per=this.draft.peripherals||={},ch=id.slice(3),u=per[id]||={enabled:true},uart=`user_uart${ch}_callback`,spi=`sci_spi${ch}_callback`;
  if(mode==='SPI'){Object.assign(u,{...SPI_DEFAULTS,...u,mode:'SPI'});if(!u.callback||u.callback===uart)u.callback=spi;}
  else{delete u.mode;if(!u.callback||u.callback===spi)u.callback=uart;u.baud??=115200;for(const pin of Object.keys(this.draft.pins))if(this.draft.pins[pin].signal===id+'_SCK')delete this.draft.pins[pin];}
 },
 // New Stack → Connectivity → SPI: the first free pin group gets the stack's signals (RSPI group A is Arduino D10-D13).
 addSpiStack(id){
  const pins=this.draft.pins,free=q=>!pins[q]&&!RA_RESERVED[q],group=SPI_PIN_GROUPS[id]?.find(g=>Object.keys(g).every(free));
  if(!group){$('ra-pinout-error').textContent=`${id}: 핀(${SPI_PIN_GROUPS[id].map(g=>Object.keys(g).join('·')).join(' 또는 ')})이 다른 기능에 쓰이고 있습니다. Pins 탭에서 비우세요.`;return;}
  for(const [pin,signal]of Object.entries(group))pins[pin]={function:'Peripheral',signal};
  this.syncChannels();this.validate();this.renderStacks();
 },
};
