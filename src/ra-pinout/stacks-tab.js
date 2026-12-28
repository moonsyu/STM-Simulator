// Methods of RaPinoutPanel: the Stacks tab, its New Stack menu and the External IRQ stacks.
import {$,esc} from '../common.js';
import {RA_IRQ_PINS,RA_RESERVED,RA_ADC_CHANNELS,RA_GPT_CHANNELS,RA_AGT_CHANNELS,RA_TIMER_UNITS,RA_IIC_CHANNELS,RA_IIC_SLAVE_ADDRESS,RA_SPI_CHANNELS,RA_SCI_SPI_CHANNELS,raGptCounts,raAgtCounts,raClockHz,raIrqName,RA_WDT,RA_RTC_DEFAULTS,RA_IRQ_DS,RA_LPM_DEFAULTS,RA_LPM_WAKE,RA_LPM_CANCEL,RA_FLASH_DEFAULTS,RA_USB_DEFAULTS,RA_CAN_DEFAULTS} from '../ra-config.js';
import {PRIORITIES,SPI_DEFAULTS,PINLESS,STACK_NAMES,isTransfer,PINLESS_GROUPS,WDT_DEFAULTS} from './names.js';

export const stacksTab={
 // Stacks tab: the FSP module instances the configuration generates; timers without pins (AGT, periodic GPT) are added
 // and set here, the others link to the pin that owns them.
 renderStacks(){
  const per=this.draft.peripherals||{},pins=this.draft.pins,list=[];
  const pinOf=prefix=>Object.entries(pins).find(([,p])=>p.function==='Peripheral'&&p.signal.startsWith(prefix+'_'))?.[0];
  for(const [pin,p]of Object.entries(pins))if(p.function==='IRQ')list.push({irq:pin});
  for(const [id,p]of Object.entries(per)){
   if(!p.enabled)continue;const ch=id.slice(3);
   if(PINLESS.includes(id))list.push({pinless:id});
   else if(isTransfer(id))list.push({transfer:id});
   else if(id.startsWith('IIC')&&p.mode==='SLAVE')list.push({name:`g_i2c_slave${ch}`,module:'I2C Slave (r_iic_slave)',pin:pinOf(id),info:`${p.rate} · 자기 주소 0x${Number(p.slave??RA_IIC_SLAVE_ADDRESS).toString(16)} · ${p.callback} · R_IIC_SLAVE_Open(&g_i2c_slave${ch}_ctrl, &g_i2c_slave${ch}_cfg)`,remove:id});
   else if(id.startsWith('IIC'))list.push({name:`g_i2c_master${ch}`,module:'I2C Master (r_iic_master)',pin:pinOf(id),info:`${p.rate} · 0x${(p.slave??0x50).toString(16)} · ${p.callback}`});
   else if(id.startsWith('SPI'))list.push({spi:id,name:`g_spi${ch}`,module:'SPI (r_spi)',pin:pinOf(id)});
   else if(id.startsWith('SCI')&&p.mode==='SPI')list.push({spi:id,name:`g_sci_spi${ch}`,module:'SPI (r_sci_spi)',pin:pinOf(id)});
   else if(id.startsWith('SCI'))list.push({name:`g_uart${ch}`,module:'UART (r_sci_uart)',pin:pinOf(id),info:`${p.baud} bps · ${p.callback}`});
   else if(id==='ADC0')list.push({name:'g_adc0',module:'ADC (r_adc)',pin:Object.entries(pins).find(([q,x])=>x.function==='Analog'&&RA_ADC_CHANNELS[q]!=null)?.[0],info:`${p.mode==='CONTINUOUS'?'Continuous':'Single'} Scan · ${p.resolution}-Bit`});
   else if(id.startsWith('GPT')&&p.mode==='PWM')list.push({name:`g_timer${ch}`,module:'Timer, General PWM (r_gpt)',pin:pinOf(id),info:`PWM ${p.period} ${p.unit} · ${p.duty} %`});
   else list.push({id,name:id.startsWith('AGT')?`g_agt${ch}`:`g_timer${ch}`,module:id.startsWith('AGT')?'Timer, Low-Power (r_agt)':'Timer, General PWM (r_gpt) · Periodic',p,edit:true});
  }
  const timerInfo=(id,p)=>{try{if(id.startsWith('AGT')){const c=raAgtCounts(raClockHz(this.draft,'pclkb'),Number(id.slice(3)),p.period,p.unit);return `${c.source}${c.source==='LOCO'?' 32.768 kHz':' '+raClockHz(this.draft,'pclkb')/1e6+' MHz'} / ${c.source==='LOCO'?2**c.div:[1,2,0,8][c.div]} → ${c.counts} counts (${Number(c.hz.toPrecision(6))} Hz)`;}const c=raGptCounts(raClockHz(this.draft),Number(id.slice(3)),p.period,p.unit);return `PCLKD / ${2**c.div} → ${c.counts} counts (${Number(c.hz.toPrecision(6))} Hz)`;}catch(error){return error.message;}};
  const card=s=>s.irq?this.irqCard(s.irq):s.pinless?this.pinlessCard(s.pinless):s.transfer?this.transferCard(s.transfer):s.spi?`<article class="ra-stack" data-ra-spi-stack="${s.spi}"><header><b>${s.name}</b><span>${s.module}</span>${s.pin?`<button type="button" data-ra-goto="${s.pin}">Pins: ${s.pin}</button>`:''}<button type="button" data-ra-spi-remove="${s.spi}">삭제</button></header><div class="ra-stack-fields">${this.spiFields(s.spi,{...SPI_DEFAULTS,...per[s.spi]})}</div></article>`:s.edit?`<article class="ra-stack" data-ra-stack="${s.id}"><header><b>${s.name}</b><span>${s.module}</span><button type="button" data-ra-remove="${s.id}">삭제</button></header><div class="ra-stack-fields"><label>Period<input type="number" data-ra-field="period" min="0" step="any" value="${s.p.period}"></label><label>Unit<select data-ra-field="unit">${RA_TIMER_UNITS.map(u=>`<option value="${u}" ${u===s.p.unit?'selected':''}>${u}</option>`).join('')}</select></label><label>Callback<input data-ra-field="callback" value="${esc(s.p.callback)}" placeholder="NULL" spellcheck="false"></label><label>Priority<select data-ra-field="priority">${PRIORITIES(s.p.priority)}</select></label></div><p class="form-hint">${esc(timerInfo(s.id,s.p))} · R_${s.id.startsWith('AGT')?'AGT':'GPT'}_Open(&amp;${s.name}_ctrl, &amp;${s.name}_cfg) · R_${s.id.startsWith('AGT')?'AGT':'GPT'}_Start(&amp;${s.name}_ctrl)</p></article>`
   :`<article class="ra-stack"${s.remove?` data-ra-iic-stack="${s.remove}"`:''}><header><b>${s.name}</b><span>${s.module}</span>${s.pin?`<button type="button" data-ra-goto="${s.pin}">Pins: ${s.pin}</button>`:''}${s.remove?`<button type="button" data-ra-spi-remove="${s.remove}">삭제</button>`:''}</header><p class="form-hint">${esc(s.info)}</p></article>`;
  const iicFree=RA_IIC_CHANNELS.map(ch=>'IIC'+ch).filter(id=>!per[id]?.enabled);
  const free=[...RA_AGT_CHANNELS.map(ch=>'AGT'+ch),...RA_GPT_CHANNELS.map(ch=>'GPT'+ch)].filter(id=>!per[id]?.enabled);
  const spiFree=[...RA_SPI_CHANNELS.map(ch=>['SPI'+ch,`SPI (r_spi) · SPI${ch}`]),...RA_SCI_SPI_CHANNELS.map(ch=>['SCI'+ch,`SPI (r_sci_spi) · SCI${ch} Simple SPI`])].filter(([id])=>!per[id]?.enabled);
  // USB PCDC (feature 41) and CAN (feature 40) are Connectivity stacks without pins.
  const usbFree=!per.USB?.enabled,canFree=!per.CAN0?.enabled;
  $('ra-stacks').innerHTML=`<div class="ra-stack-new"><label>New Stack<select id="ra-stack-add"><optgroup label="Input"><option value="IRQ">External IRQ (r_icu)</option></optgroup>${spiFree.length||iicFree.length||usbFree||canFree?`<optgroup label="Connectivity">${spiFree.map(([id,l])=>`<option value="${id}" data-ra-spi-add>${l}</option>`).join('')}${iicFree.map(id=>`<option value="${id}" data-ra-iic-slave-add>I2C Slave (r_iic_slave) · ${id}</option>`).join('')}${usbFree?`<option value="USB">${STACK_NAMES.USB[1]}</option>`:''}${canFree?`<option value="CAN0">${STACK_NAMES.CAN0[1]}</option>`:''}</optgroup>`:''}<optgroup label="Timers">${free.map(id=>`<option value="${id}">${id.startsWith('AGT')?`Timer, Low-Power (r_agt) · AGT${id.slice(3)}`:`Timer, General PWM (r_gpt) · GPT${id.slice(3)} Periodic`}</option>`).join('')}</optgroup>${PINLESS_GROUPS.map(([label,ids])=>ids.some(id=>!per[id]?.enabled)?`<optgroup label="${label}">${ids.filter(id=>!per[id]?.enabled).map(id=>`<option value="${id}">${STACK_NAMES[id][1]}</option>`).join('')}</optgroup>`:'').join('')}<optgroup label="Transfer"><option value="DTC" data-ra-transfer-add>Transfer (r_dtc)</option><option value="DMAC" data-ra-transfer-add>Transfer (r_dmac)</option></optgroup></select></label><button type="button" data-ra-add>추가</button></div>${list.length?list.map(card).join(''):'<p class="form-hint">스택이 없습니다. New Stack으로 External IRQ · SPI · 타이머를 넣거나, Pins 탭에서 핀 기능을 정하세요.</p>'}`;
 },
 // An External IRQ stack (New Stack → Input → External IRQ), with the Properties RASC shows: Name, Channel, Trigger,
 // Digital Filtering, Callback, Pin Interrupt Priority, and the pin of the channel with its pull-up. The data stays on the
 // pin (pins[pin].function 'IRQ'), so earlier project files open unchanged.
 irqFree(q,self){return q===self||(!this.draft.pins[q]&&!(RA_RESERVED[q]&&!['P212','P213'].includes(q)));},
 irqCard(pin){
  const pins=this.draft.pins,p=pins[pin],ch=RA_IRQ_PINS[pin],g=`g_external_irq${ch}`,used=new Set(Object.entries(pins).filter(([q,x])=>x.function==='IRQ'&&q!==pin).map(([q])=>RA_IRQ_PINS[q]));
  const option=(value,label,cur)=>`<option value="${value}" ${String(value)===String(cur)?'selected':''}>${label}</option>`;
  const channels=[...new Set(Object.keys(RA_IRQ_PINS).filter(q=>!used.has(RA_IRQ_PINS[q])&&this.irqFree(q,pin)).map(q=>RA_IRQ_PINS[q]))].sort((a,b)=>a-b);
  const pinsOf=Object.keys(RA_IRQ_PINS).filter(q=>RA_IRQ_PINS[q]===ch&&this.irqFree(q,pin));
  return `<article class="ra-stack" data-ra-irq="${pin}"><header><b>${g}</b><span>External IRQ (r_icu)</span><button type="button" data-ra-goto="${pin}">Pins: ${pin}</button><button type="button" data-ra-irq-remove="${pin}">삭제</button></header><div class="ra-stack-fields"><label>Name<input value="${g}" readonly title="이름은 채널 번호를 따릅니다"></label><label>Channel<select data-ra-irq-field="channel">${channels.map(c=>option(c,c,ch)).join('')}</select></label><label>Pin<select data-ra-irq-field="pin">${pinsOf.map(q=>option(q,`${q} (${raIrqName(q)})`,pin)).join('')}</select></label><label>Trigger<select data-ra-irq-field="edge">${[['FALLING','Falling'],['RISING','Rising'],['BOTH','Both Edges'],['LOW','Low Level']].map(([v,l])=>option(v,l,p.edge||'FALLING')).join('')}</select></label><label>Digital Filtering<select data-ra-irq-field="filter">${option('0','Disabled',p.filter?'1':'0')}${option('1','Enabled',p.filter?'1':'0')}</select></label><label>Callback<input data-ra-irq-field="callback" value="${esc(p.callback||`external_irq${ch}_callback`)}" spellcheck="false"></label><label>Pin Interrupt Priority<select data-ra-irq-field="priority">${PRIORITIES(p.priority??12)}</select></label><label>Pin Input Pull-up<select data-ra-irq-field="pull">${option('NONE','None',p.pull||'NONE')}${option('PULLUP','input pull-up',p.pull||'NONE')}</select></label></div><p class="form-hint">${pin} · ${raIrqName(pin)} · R_ICU_ExternalIrqOpen(&amp;${g}_ctrl, &amp;${g}_cfg) · R_ICU_ExternalIrqEnable(&amp;${g}_ctrl) 뒤에 콜백이 불립니다. IRQ${ch}와 IRQ${ch}-DS는 같은 채널이라 한 핀만 씁니다.</p></article>`;
 },
 irqChange(pin,el){
  const pins=this.draft.pins,p=pins[pin],f=el.dataset.raIrqField,v=el.value.trim();
  if(f==='channel'||f==='pin'){
   const to=f==='pin'?v:Object.keys(RA_IRQ_PINS).find(q=>RA_IRQ_PINS[q]===Number(v)&&this.irqFree(q,pin));if(!to||to===pin||!this.irqFree(to,pin))return;
   const was=`external_irq${RA_IRQ_PINS[pin]}_callback`;delete pins[pin];pins[to]={...p,callback:!p.callback||p.callback===was?`external_irq${RA_IRQ_PINS[to]}_callback`:p.callback};if(this.pin===pin)this.pin=to;
  }
  else if(f==='priority')p.priority=Number(v);else if(f==='filter'){if(v==='1')p.filter=true;else delete p.filter;}else p[f]=v;
  this.validate();this.renderStacks();
 },
 stackChange(el){
  const irqPin=el.closest('[data-ra-irq]')?.dataset.raIrq;if(irqPin&&el.dataset.raIrqField)return this.irqChange(irqPin,el);
  if(el.dataset.raSpi){this.spiValue(el);this.validate();this.renderStacks();return;}
  if(el.dataset.raTransferField){this.transferValue(el);this.validate();this.renderStacks();return;}
  if(el.dataset.raElcAdc!==undefined){const per=this.draft.peripherals||={};if(el.value){per.ADC0={mode:'SINGLE',resolution:12,callback:'',priority:12,...per.ADC0,enabled:per.ADC0?.enabled??false,trigger:'ELC',elcEvent:el.value};}else if(per.ADC0){delete per.ADC0.trigger;delete per.ADC0.elcEvent;}this.validate();this.renderStacks();return;}
  const id=el.closest('[data-ra-stack]')?.dataset.raStack;
  // Low Power Modes: the source check boxes and the edge of an IRQn-DS source.
  if(id==='LPM'&&(el.dataset.raLpm||el.dataset.raLpmEdge)){
   const q=this.draft.peripherals.LPM,set=(key,name,on)=>{q[key]=(q[key]||[]).filter(x=>x!==name);if(on)q[key].push(name);};
   if(el.dataset.raLpm){set(el.dataset.raLpm,el.value,el.checked);if(el.dataset.raLpm==='cancel'&&!el.checked)set('cancelRising',el.value,false);}
   else set('cancelRising',el.dataset.raLpmEdge,el.value==='RISING');
   this.validate();this.renderStacks();return;
  }
  // CAN (feature 40): a mailbox's type or ID, and the mask, in hexadecimal (0x100). Text that is not hexadecimal leaves
  // the value as it was (the field shows it again).
  const hexValue=v=>/^(0x)?[0-9a-f]{1,8}$/i.test(v)?parseInt(v.replace(/^0x/i,''),16):NaN;
  if(id==='CAN0'&&el.dataset.raCanMb!==undefined){const q=this.draft.peripherals.CAN0,j=Number(el.dataset.raCanMb),v=el.value.trim();if(el.dataset.raCanKey==='id'&&Number.isNaN(hexValue(v))){this.renderStacks();return;}q.mailboxes=(q.mailboxes||RA_CAN_DEFAULTS.mailboxes).map((m,i)=>i===j?{...m,[el.dataset.raCanKey]:el.dataset.raCanKey==='id'?hexValue(v):v}:{...m});this.validate();this.renderStacks();return;}
  const k=el.dataset.raField;if(!id||!k)return;
  const v=el.value.trim(),q=this.draft.peripherals[id];
  if(id==='CAN0'&&k==='mask'){if(!Number.isNaN(hexValue(v))){q.mask=hexValue(v);this.validate();}this.renderStacks();return;}
  if(['unit','callback','startMode','reset','clockSource','start','mode','power','idMode'].includes(k)){
    q[k]=v;
    // CAN: the mask follows the ID mode — all ID bits compared (the mailbox IDs stay).
    if(id==='CAN0'&&k==='idMode')q.mask=v==='EXTENDED'?0x1FFFFFFF:0x7FF;
  }
  else if(k==='stopInSleep'||k==='ioKeep'||k==='bgo')q[k]=v==='1';
  else if(/Priority$/.test(k)&&v==='')q[k]=null;
  else q[k]=Number(v);
  // A watchdog's callback goes with the NMI output: a default name when NMI is chosen, none with Reset.
  if(k==='reset'&&RA_WDT[id]){if(v==='NMI'&&!q.callback)q.callback=id.toLowerCase()+'_nmi_callback';if(v==='RESET')q.callback='';}
  // The flash callback goes with background operation, the same way.
  if(k==='bgo'&&id==='FLASH'){if(q.bgo&&!q.callback)q.callback='flash_callback';if(!q.bgo)q.callback='';}
  this.validate();this.renderStacks();
 },
 stackClick(el){
  const per=this.draft.peripherals||={};
  const gone=el.closest('[data-ra-irq-remove]')?.dataset.raIrqRemove;if(gone){delete this.draft.pins[gone];this.validate();this.renderStacks();return;}
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').value==='IRQ'){
   // The board's S1 (IRQ1-DS) first, then the first free channel.
   const pins=this.draft.pins,used=new Set(Object.entries(pins).filter(([,x])=>x.function==='IRQ').map(([q])=>RA_IRQ_PINS[q])),pin=['P205',...Object.keys(RA_IRQ_PINS)].find(q=>!used.has(RA_IRQ_PINS[q])&&this.irqFree(q));
   if(!pin){$('ra-pinout-error').textContent='External IRQ를 둘 수 있는 빈 핀이 없습니다.';return;}
   pins[pin]={function:'IRQ',edge:'FALLING',pull:'PULLUP',priority:12,callback:`external_irq${RA_IRQ_PINS[pin]}_callback`};this.validate();this.renderStacks();return;
  }
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').selectedOptions[0]?.hasAttribute('data-ra-transfer-add')){const id=this.newTransfer($('ra-stack-add').value);this.validate();this.renderStacks();document.querySelector(`#ra-stacks [data-ra-transfer="${id}"]`)?.scrollIntoView?.({block:'nearest'});return;}
  const transferGone=el.closest('[data-ra-transfer-remove]')?.dataset.raTransferRemove;
  if(transferGone){delete per[transferGone];for(const u of Object.values(per))for(const k of ['transferTx','transferRx'])if(u?.[k]===transferGone)delete u[k];this.validate();this.renderStacks();return;}
  const spiGone=el.closest('[data-ra-spi-remove]')?.dataset.raSpiRemove;
  if(spiGone){for(const [pin,p]of Object.entries(this.draft.pins))if(p.function==='Peripheral'&&p.signal.startsWith(spiGone+'_'))delete this.draft.pins[pin];delete per[spiGone];this.validate();this.renderStacks();return;}
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').selectedOptions[0]?.hasAttribute('data-ra-spi-add'))return this.addSpiStack($('ra-stack-add').value);
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').selectedOptions[0]?.hasAttribute('data-ra-iic-slave-add'))return this.addIicSlaveStack($('ra-stack-add').value);
  if(el.closest('[data-ra-add]')&&RA_WDT[$('ra-stack-add').value]){const id=$('ra-stack-add').value;per[id]=WDT_DEFAULTS(id);this.validate();this.renderStacks();return;}
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').value==='RTC'){per.RTC={enabled:true,...RA_RTC_DEFAULTS};this.validate();this.renderStacks();return;}
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').value==='FLASH'){per.FLASH={enabled:true,...RA_FLASH_DEFAULTS};this.validate();this.renderStacks();return;}
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').value==='USB'){per.USB={enabled:true,...RA_USB_DEFAULTS};this.validate();this.renderStacks();return;}
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').value==='CAN0'){per.CAN0={enabled:true,...RA_CAN_DEFAULTS,mailboxes:RA_CAN_DEFAULTS.mailboxes.map(m=>({...m}))};this.validate();this.renderStacks();return;}
  // The saved data flash contents are the project's, not this dialog's draft: erased at once (undo brings them back).
  if(el.closest('[data-ra-flash-clear]')){this.clearDataFlash?.();this.renderStacks();return;}
  if(el.closest('[data-ra-add]')&&$('ra-stack-add').value==='LPM'){
   // The External IRQ stacks there are become the first sources: every one wakes Software Standby, the ones on an
   // IRQn-DS pin cancel Deep Software Standby (the board's S1 on P205 is IRQ1-DS).
   const irqs=Object.keys(this.draft.pins).filter(q=>this.draft.pins[q].function==='IRQ');
   per.LPM={enabled:true,...RA_LPM_DEFAULTS,wake:irqs.map(q=>'IRQ'+RA_IRQ_PINS[q]).filter(n=>RA_LPM_WAKE.includes(n)),cancel:irqs.filter(q=>RA_IRQ_DS.includes(q)).map(q=>'IRQ'+RA_IRQ_PINS[q]).filter(n=>RA_LPM_CANCEL.includes(n)),cancelRising:[]};
   this.validate();this.renderStacks();return;
  }
  if(el.closest('[data-ra-add]')){const id=$('ra-stack-add').value;if(!id)return;per[id]=id.startsWith('AGT')?{enabled:true,period:100,unit:'ms',callback:`agt${id.slice(3)}_callback`,priority:12}:{enabled:true,mode:'PERIODIC',period:100,unit:'ms',duty:50,callback:`gpt${id.slice(3)}_callback`,priority:12};this.validate();this.renderStacks();return;}
  const rm=el.closest('[data-ra-remove]')?.dataset.raRemove;if(rm){delete per[rm];if(rm==='ELC'&&per.ADC0?.trigger==='ELC'){delete per.ADC0.trigger;delete per.ADC0.elcEvent;}this.validate();this.renderStacks();return;}
  const go=el.closest('[data-ra-goto]')?.dataset.raGoto;if(go){this.pin=go;this.tab='pins';this.render();}
 },
};
