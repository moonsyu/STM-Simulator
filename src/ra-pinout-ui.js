import {$,esc} from './common.js';
import {RA6E1_PORTS,RA_IRQ_PINS,RA_RESERVED,RA_ADC_CHANNELS,RA_GPT_32BIT,RA_TIMER_UNITS,RA_IIC_RATES,raIicSlaveClock,RA_SCI_SPI_CHANNELS,raIicClock,raGptCounts,raClockHz,validateRaMcu,raDefaultMcu,raIrqName,RA_ADC_ELC_EVENTS} from './ra-config.js';
import {sciBaudSetting,raPclka} from './ra-generator.js';
import {MODES,signalsOf,signalLabel,PRIORITIES,SPI_DEFAULTS,DEFAULTS,EVENT_LABEL,ARDUINO_OF,NOTES} from './ra-pinout/names.js';
import {channelStacks} from './ra-pinout/channel-stacks.js';
import {stacksTab} from './ra-pinout/stacks-tab.js';
import {pinlessStacks} from './ra-pinout/pinless-stacks.js';
import {transferStacks} from './ra-pinout/transfer-stacks.js';
import {otherTabs} from './ra-pinout/other-tabs.js';

export class RaPinoutPanel {
 constructor({getProject,apply,isRunning,onError,clearDataFlash}){
  Object.assign(this,{getProject,apply,isRunning,onError,clearDataFlash});this.pin='P408';
  document.body.insertAdjacentHTML('beforeend',`<dialog id="ra-pinout-dialog" class="ra-pinout" aria-labelledby="ra-pinout-title"><div class="ra-pinout-head"><h2 id="ra-pinout-title">FPB-RA6E1 · RA Configuration</h2><span class="form-hint">R7FA6E10F2CFP · LQFP100 · RA Smart Configurator의 Summary · BSP · Clocks · Pins · Stacks 탭과 같은 설정입니다. 적용하면 다음 빌드의 ra_gen(pin_data.c, hal_data.c, vector_data.c, bsp_clock_cfg.h)과 ra_cfg에 반영됩니다.</span><div class="ra-tabs" role="tablist"><button type="button" role="tab" data-ra-tab="summary">Summary</button><button type="button" role="tab" data-ra-tab="bsp">BSP</button><button type="button" role="tab" data-ra-tab="clocks">Clocks</button><button type="button" role="tab" data-ra-tab="pins">Pins</button><button type="button" role="tab" data-ra-tab="stacks">Stacks</button></div></div>
<div class="ra-pinout-body" data-ra-view="pins"><div id="ra-pin-grid" class="ra-pin-grid" role="listbox" aria-label="핀 목록"></div><section id="ra-pin-props" class="ra-pin-props" aria-live="polite"></section></div>
<section id="ra-summary" class="ra-config-view" data-ra-view="summary" hidden></section><section id="ra-bsp" class="ra-config-view" data-ra-view="bsp" hidden></section><section id="ra-clocks" class="ra-config-view" data-ra-view="clocks" hidden></section><section id="ra-stacks" class="ra-config-view" data-ra-view="stacks" hidden></section>
<p id="ra-pinout-error" class="form-error" role="alert"></p><div class="dialog-actions"><button type="button" id="ra-pinout-reset">보드 기본값</button><button type="button" id="ra-pinout-close">닫기</button><button type="button" id="ra-pinout-apply" class="run-button">적용</button></div></dialog>`);
  this.tab='pins';
  $('ra-pinout-dialog').querySelector('.ra-tabs').onclick=e=>{const b=e.target.closest('[data-ra-tab]');if(b){this.tab=b.dataset.raTab;this.render();}};
  $('ra-clocks').addEventListener('change',e=>{const k=e.target.dataset.raClock;if(!k)return;this.draft.clock={...(this.draft.clock||{}),[k]:Number(e.target.value)};this.validate();this.render();});
  $('ra-bsp').addEventListener('change',e=>this.bspChange(e.target));
  $('ra-pin-props').addEventListener('click',e=>{if(e.target.closest('[data-ra-to-stacks]')){this.tab='stacks';this.render();}});
  $('ra-stacks').addEventListener('change',e=>this.stackChange(e.target));
  $('ra-stacks').addEventListener('click',e=>this.stackClick(e.target));
  $('ra-pinout-close').onclick=()=>$('ra-pinout-dialog').close();
  $('ra-pinout-apply').onclick=()=>this.commit();
  $('ra-pinout-reset').onclick=()=>{this.draft=raDefaultMcu(this.draft.family);this.render();};
  $('ra-pin-grid').onclick=e=>{const b=e.target.closest('[data-ra-pin]');if(b){this.pin=b.dataset.raPin;this.render();}};
  $('ra-pin-props').addEventListener('change',e=>this.change(e.target));
 }
 open(pin){
  if(this.isRunning())return;const project=this.getProject();
  this.draft=structuredClone(project.mcu);if(pin&&RA6E1_PORTS.includes(pin)){this.pin=pin;this.tab='pins';}
  $('ra-pinout-error').textContent='';this.render();$('ra-pinout-dialog').showModal();
 }
 validate(){$('ra-pinout-error').textContent='';try{validateRaMcu(this.draft);}catch(error){$('ra-pinout-error').textContent=error.message;}}
 render(){
  for(const b of $('ra-pinout-dialog').querySelectorAll('[data-ra-tab]')){b.classList.toggle('active',b.dataset.raTab===this.tab);b.setAttribute('aria-selected',String(b.dataset.raTab===this.tab));}
  for(const v of $('ra-pinout-dialog').querySelectorAll('[data-ra-view]'))v.hidden=v.dataset.raView!==this.tab;
  if(this.tab==='summary')return this.renderSummary();
  if(this.tab==='bsp')return this.renderBsp();
  if(this.tab==='clocks')return this.renderClocks();
  if(this.tab==='stacks')return this.renderStacks();
  const pins=this.draft.pins;
  $('ra-pin-grid').innerHTML=RA6E1_PORTS.map(pin=>{const p=pins[pin],locked=RA_RESERVED[pin];return `<button type="button" role="option" data-ra-pin="${pin}" class="ra-pin ${p?'mode-'+p.function:''} ${locked?'locked':''} ${pin===this.pin?'active':''}" aria-selected="${pin===this.pin}" title="${esc([pin,ARDUINO_OF[pin]&&'Arduino '+ARDUINO_OF[pin],NOTES[pin],locked,p?.label].filter(Boolean).join(' · '))}"><b>${pin}</b><small>${esc(p?.label||ARDUINO_OF[pin]||(locked?'잠김':''))}</small></button>`;}).join('');
  const pin=this.pin,p=pins[pin],locked=RA_RESERVED[pin],irq=RA_IRQ_PINS[pin];
  const option=(value,label,cur)=>`<option value="${value}" ${value===cur?'selected':''}>${label}</option>`;
  const signals=signalsOf(pin),modes=MODES.filter(([m])=>(m!=='IRQ'||irq!=null)&&(m!=='Peripheral'||signals.length)).map(([m,l])=>option(m,m==='IRQ'?`${raIrqName(pin)} (Input mode · 외부 인터럽트)`:l,p?.function||'')).join('');
  let html=`<h3>${pin}${ARDUINO_OF[pin]?` · Arduino ${ARDUINO_OF[pin]}`:''}</h3>${NOTES[pin]?`<p class="form-hint">${NOTES[pin]}</p>`:''}`;
  if(locked&&!['P212','P213','P200'].includes(pin))html+=`<p class="form-hint">${esc(locked)} — 보드가 쓰는 핀이라 바꿀 수 없습니다.</p>`;
  else{
   html+=`<label>Mode<select data-ra="function">${modes}</select></label>`;
   if(p){
    html+=`<label>Symbolic Name<input data-ra="label" value="${esc(p.label||'')}" placeholder="예: LED1" spellcheck="false"></label>`;
    if(p.function==='GPIO_Output')html+=`<label>Output Data (초기값)<select data-ra="initial">${option('0','Low',String(p.initial??0))}${option('1','High',String(p.initial??0))}</select></label><label>Drive Capacity<select data-ra="drive">${['LOW','MID','HIGH'].map(d=>option(d,{LOW:'Low',MID:'Middle',HIGH:'High'}[d],p.drive||'LOW')).join('')}</select></label><label>Output type<select data-ra="outputType">${option('CMOS','CMOS',p.outputType||'CMOS')}${option('NMOS','n-ch open drain',p.outputType||'CMOS')}</select></label>`;
    if(p.function==='GPIO_Input')html+=`<label>Pull up/down<select data-ra="pull">${option('NONE','None',p.pull||'NONE')}${option('PULLUP','input pull-up',p.pull||'NONE')}</select></label>`;
    if(p.function==='Analog'&&RA_ADC_CHANNELS[pin]!=null){
     const u={mode:'SINGLE',resolution:12,callback:'',priority:12,...this.draft.peripherals?.ADC0},an=String(RA_ADC_CHANNELS[pin]).padStart(3,'0'),scan=Object.entries(pins).filter(([q,x])=>x.function==='Analog'&&RA_ADC_CHANNELS[q]!=null).map(([q])=>'AN'+String(RA_ADC_CHANNELS[q]).padStart(3,'0'));
     html+=`<fieldset><legend>g_adc0 (r_adc · ADC0) · AN${an}</legend><label>Mode<select data-ra-adc="mode">${option('SINGLE','Single Scan',u.mode)}${option('CONTINUOUS','Continuous Scan',u.mode)}</select></label><label>Resolution<select data-ra-adc="resolution">${[12,10,8].map(b=>option(String(b),`${b}-Bit`,String(u.resolution))).join('')}</select></label><label>Callback<input data-ra-adc="callback" value="${esc(u.callback)}" placeholder="NULL" spellcheck="false"></label>${u.callback?`<label>Scan End Interrupt Priority<select data-ra-adc="priority">${PRIORITIES(u.priority)}</select></label>`:''}<label>Start Trigger<select data-ra-adc="trigger">${option('SOFTWARE','Software (R_ADC_ScanStart)',u.trigger||'SOFTWARE')}${option('ELC','ELC Event (ELC_PERIPHERAL_ADC0)',u.trigger||'SOFTWARE')}</select></label>${u.trigger==='ELC'?`<label>ELC Event<select data-ra-adc="elcEvent">${RA_ADC_ELC_EVENTS.map(k=>option(k,EVENT_LABEL(k),u.elcEvent||'GPT1_COUNTER_OVERFLOW')).join('')}</select></label><p class="form-hint">g_elc_cfg의 링크 ELC_PERIPHERAL_ADC0 ← ELC_EVENT_${esc(u.elcEvent||'GPT1_COUNTER_OVERFLOW')}. R_ELC_Open · R_ELC_Enable 뒤 R_ADC_ScanStart가 트리거를 켜면 그 이벤트마다 스캔합니다.</p>`:''}<p class="form-hint">스캔 채널: ${scan.join(', ')} (Analog로 정한 핀). hal_entry()에서 R_ADC_Open(&amp;g_adc0_ctrl, &amp;g_adc0_cfg), R_ADC_ScanCfg(&amp;g_adc0_ctrl, &amp;g_adc0_channel_cfg) 후 R_ADC_ScanStart · R_ADC_StatusGet · R_ADC_Read(&amp;g_adc0_ctrl, ADC_CHANNEL_${RA_ADC_CHANNELS[pin]}, &amp;value)로 읽습니다. VREFH0 3.3 V 기준입니다.</p></fieldset>`;
    }
    else if(p.function==='Analog')html+=`<p class="form-hint">이 핀에는 ADC12 입력(AN 채널)이 없습니다.</p>`;
    if(p.function==='IRQ')html+=`<label>Pull up/down<select disabled title="인터럽트 핀의 풀업은 Stacks 탭에서 정합니다"><option>${p.pull==='PULLUP'?'input pull-up':'None'}</option></select></label><fieldset><legend>g_external_irq${irq} (r_icu) · ${raIrqName(pin)}</legend><p class="form-hint">Trigger ${({FALLING:'Falling',RISING:'Rising',BOTH:'Both Edges',LOW:'Low Level'})[p.edge||'FALLING']} · Priority ${p.priority??12} · ${esc(p.callback||`external_irq${irq}_callback`)}. 인터럽트 핀의 Trigger · Callback · 우선순위 · 풀업은 RASC처럼 Stacks 탭의 g_external_irq${irq} Properties에서 정합니다.</p><button type="button" data-ra-to-stacks>Stacks: g_external_irq${irq} Properties</button></fieldset>`;
    if(p.function==='Peripheral'&&p.signal.startsWith('SPI')){
     const id=p.signal.split('_')[0],ch=Number(id.slice(3)),u={...DEFAULTS.SPI(ch),...this.draft.peripherals?.[id]};
     html+=`<label>Signal<select data-ra="signal">${signals.map(sg=>option(sg,signalLabel(sg),p.signal)).join('')}</select></label><fieldset><legend>g_spi${ch} (r_spi · SPI${ch})</legend>${this.spiFields(id,u)}</fieldset>`;
    }
    else if(p.function==='Peripheral'&&p.signal.startsWith('IIC')){
     const id=p.signal.split('_')[0],ch=Number(id.slice(3)),u={...DEFAULTS.IIC(ch),...this.draft.peripherals?.[id]};
     let info='';try{const c=raIicClock(raClockHz(this.draft,'pclkb'),u.rate);info=`PCLKB ${raClockHz(this.draft,'pclkb')/1e6} MHz / ${2**c.cks} · ICBRH ${c.brh} · ICBRL ${c.brl} → ${Math.round(c.actual)} bps (듀티 ${Math.round(c.duty)} %)`;}catch(error){info=error.message;}
     const iicMode=`<label>Mode<select data-ra-iic="mode">${option('MASTER','Master (r_iic_master)',u.mode||'MASTER')}${option('SLAVE','Slave (r_iic_slave)',u.mode||'MASTER')}</select></label>`,rates=`<select data-ra-iic="rate">${Object.keys(RA_IIC_RATES).filter(r=>r!=='FASTPLUS'||ch===0).map(r=>option(r,{STANDARD:'Standard (100 kHz)',FAST:'Fast-mode (400 kHz)',FASTPLUS:'Fast-mode plus (1 MHz)'}[r],u.rate)).join('')}</select>`;
     // Slave mode (r_iic_slave): the address is this board's own, and the callback serves every transfer.
     if(u.mode==='SLAVE'){
      let slaveInfo='';try{const c=raIicSlaveClock(raClockHz(this.draft,'pclkb'),u.rate);slaveInfo=`PCLKB ${raClockHz(this.draft,'pclkb')/1e6} MHz / ${2**c.cks} · ICBRL ${c.brl} (SCL은 마스터가 만듭니다)`;}catch(error){slaveInfo=error.message;}
      html+=`<label>Signal<select data-ra="signal">${signals.map(sg=>option(sg,signalLabel(sg),p.signal)).join('')}</select></label><fieldset><legend>g_i2c_slave${ch} (r_iic_slave · IIC${ch})</legend>${iicMode}<label>Rate${rates}</label><p class="form-hint">${esc(slaveInfo)}</p><label>Slave Address (이 보드의 주소)<input data-ra-iic="slave" value="0x${Number(u.slave).toString(16).padStart(2,'0')}" spellcheck="false"></label><label>Callback<input data-ra-iic="callback" value="${esc(u.callback)}" spellcheck="false"></label><label>Interrupt Priority<select data-ra-iic="priority">${PRIORITIES(u.priority)}</select></label><p class="form-hint">SCL과 SDA를 모두 이 채널로 정합니다(P400/P401은 보드의 2.2 kΩ 풀업${ch===1?' · IIC1의 SCL P205는 보드의 S1 스위치 핀이라 S1을 함께 쓸 수 없습니다':''}). hal_entry()에서 R_IIC_SLAVE_Open(&amp;g_i2c_slave${ch}_ctrl, &amp;g_i2c_slave${ch}_cfg)을 부르면 다른 보드(마스터)가 이 주소로 쓰고 읽을 수 있습니다. 콜백에서 I2C_SLAVE_EVENT_RX_REQUEST에는 R_IIC_SLAVE_Read, TX_REQUEST에는 R_IIC_SLAVE_Write로 버퍼를 주고, RX_COMPLETE · TX_COMPLETE에서 p_args-&gt;bytes로 옮겨진 바이트 수를 받습니다. 7비트 주소 · General Call 사용 안 함 · Clock Stretching 사용.</p></fieldset>`;
     }else
     html+=`<label>Signal<select data-ra="signal">${signals.map(sg=>option(sg,signalLabel(sg),p.signal)).join('')}</select></label><fieldset><legend>g_i2c_master${ch} (r_iic_master · IIC${ch})</legend>${iicMode}<label>Rate<select data-ra-iic="rate">${Object.keys(RA_IIC_RATES).filter(r=>r!=='FASTPLUS'||ch===0).map(r=>option(r,{STANDARD:'Standard (100 kHz)',FAST:'Fast-mode (400 kHz)',FASTPLUS:'Fast-mode plus (1 MHz)'}[r],u.rate)).join('')}</select></label><p class="form-hint">${esc(info)}</p><label>Slave Address<input data-ra-iic="slave" value="0x${u.slave.toString(16).padStart(2,'0')}" spellcheck="false"></label><label>Callback<input data-ra-iic="callback" value="${esc(u.callback)}" spellcheck="false"></label><label>Interrupt Priority<select data-ra-iic="priority">${PRIORITIES(u.priority)}</select></label><p class="form-hint">SCL과 SDA를 모두 이 채널로 정합니다(P400/P401은 보드의 2.2 kΩ 풀업). hal_entry()에서 R_IIC_MASTER_Open(&amp;g_i2c_master${ch}_ctrl, &amp;g_i2c_master${ch}_cfg) 후 R_IIC_MASTER_Write · R_IIC_MASTER_Read를 부르고, 콜백에서 I2C_MASTER_EVENT_TX_COMPLETE · RX_COMPLETE · ABORTED를 받습니다.</p></fieldset>`;
    }
    else if(p.function==='Peripheral'&&p.signal.startsWith('GPT')){
     const id=p.signal.split('_')[0],ch=Number(id.slice(3)),u={...DEFAULTS.GPT(),...this.draft.peripherals?.[id]},pwm=u.mode==='PWM';
     let info='';try{const c=raGptCounts(raClockHz(this.draft),ch,u.period,u.unit,u.duty);info=`PCLKD ${raClockHz(this.draft)/1e6} MHz / ${2**c.div} → ${c.counts} counts${pwm?`, 듀티 ${c.duty} counts`:''} (${Number(c.hz.toPrecision(6))} Hz, ${RA_GPT_32BIT.includes(ch)?32:16}비트)`;}catch(error){info=error.message;}
     html+=`<label>Signal<select data-ra="signal">${signals.map(sg=>option(sg,signalLabel(sg),p.signal)).join('')}</select></label><fieldset><legend>g_timer${ch} (r_gpt · GPT${ch})</legend><label>Mode<select data-ra-gpt="mode">${option('PWM','PWM',u.mode)}${option('PERIODIC','Periodic',u.mode)}</select></label><label>Period<input type="number" data-ra-gpt="period" min="0" step="any" value="${u.period}"></label><label>Period Unit<select data-ra-gpt="unit">${RA_TIMER_UNITS.map(x=>option(x,{Hz:'Hertz',kHz:'Kilohertz',s:'Seconds',ms:'Milliseconds',us:'Microseconds'}[x],u.unit)).join('')}</select></label>${pwm?`<label>Duty Cycle Percent<input type="number" data-ra-gpt="duty" min="0" max="100" step="any" value="${u.duty}"></label>`:''}<p class="form-hint">${esc(info)}</p><label>Callback<input data-ra-gpt="callback" value="${esc(u.callback)}" placeholder="NULL" spellcheck="false"></label>${u.callback?`<label>Overflow/Crest Interrupt Priority<select data-ra-gpt="priority">${PRIORITIES(u.priority)}</select></label>`:''}<p class="form-hint">hal_entry()에서 R_GPT_Open(&amp;g_timer${ch}_ctrl, &amp;g_timer${ch}_cfg)과 R_GPT_Start(&amp;g_timer${ch}_ctrl)를 부릅니다.${pwm?` 듀티는 R_GPT_DutyCycleSet(&amp;g_timer${ch}_ctrl, counts, GPT_IO_PIN_${p.signal.split('_')[1]})로 바꿉니다.`:''}${u.callback?` 주기마다 ${esc(u.callback)}(TIMER_EVENT_CYCLE_END)가 불립니다.`:' 콜백 이름을 쓰면 주기 끝 인터럽트가 켜집니다.'}</p></fieldset>`;
    }
    else if(p.function==='Peripheral'&&this.draft.peripherals?.[p.signal.split('_')[0]]?.mode==='SPI'){
     const id=p.signal.split('_')[0],ch=id.slice(3),u={...SPI_DEFAULTS,callback:`sci_spi${ch}_callback`,...this.draft.peripherals[id]};
     html+=`<label>Signal<select data-ra="signal">${signals.map(sg=>option(sg,signalLabel(sg),p.signal)).join('')}</select></label><fieldset><legend>g_sci_spi${ch} (r_sci_spi · SCI${ch})</legend><label>Mode<select data-ra-sci="mode">${option('UART','UART (r_sci_uart)','SPI')}${option('SPI','Simple SPI (r_sci_spi)','SPI')}</select></label>${this.spiFields(id,u)}</fieldset>`;
    }
    else if(p.function==='Peripheral'){
     const id=p.signal.split('_')[0],ch=id.slice(3),u=this.draft.peripherals?.[id]||{},baud=u.baud??115200;
     let rate='';try{const b=sciBaudSetting(raPclka(this.draft),baud);rate=`PCLKA ${raPclka(this.draft)/1e6} MHz → 실제 ${Math.round(b.actual)} bps (오차 ${b.error.toFixed(2)} %)`;}catch(error){rate=error.message;}
     const mode=RA_SCI_SPI_CHANNELS.includes(Number(ch))?`<label>Mode<select data-ra-sci="mode">${option('UART','UART (r_sci_uart)','UART')}${option('SPI','Simple SPI (r_sci_spi)','UART')}</select></label>`:'';
     html+=`<label>Signal<select data-ra="signal">${signals.map(sg=>option(sg,signalLabel(sg),p.signal)).join('')}</select></label><fieldset><legend>g_uart${ch} (r_sci_uart · SCI${ch})</legend>${mode}<label>Baud Rate<input type="number" data-ra-sci="baud" min="300" max="2000000" step="1" value="${baud}"></label><p class="form-hint">${esc(rate)} · 8N1</p><label>Priority<select data-ra-sci="priority">${Array.from({length:16},(_,i)=>option(String(i),`Priority ${i}${i===0?' (highest)':i===15?' (lowest)':''}`,String(u.priority??12))).join('')}</select></label><label>Callback<input data-ra-sci="callback" value="${esc(u.callback||`user_uart${ch}_callback`)}" spellcheck="false"></label>${['transferTx','transferRx'].map(k=>`<label>${k==='transferTx'?'Transmit (p_transfer_tx)':'Receive (p_transfer_rx)'}<select data-ra-sci-transfer="${k}">${option('','None (CPU interrupt)',u[k]?'DTC':'')}${option('DTC',`Transfer (r_dtc)${u[k]?` · g_transfer${u[k].slice(8)}`:''}`,u[k]?'DTC':'')}</select></label>`).join('')}<p class="form-hint">hal_entry()에서 R_SCI_UART_Open(&amp;g_uart${ch}_ctrl, &amp;g_uart${ch}_cfg) 후 R_SCI_UART_Write · R_SCI_UART_Read를 부르고, 콜백에서 UART_EVENT_RX_CHAR · UART_EVENT_TX_COMPLETE를 받습니다.</p></fieldset>`;
    }
    if(p.label)html+=`<p class="form-hint">bsp_pin_cfg.h: <code>#define ${esc(p.label)} (BSP_IO_PORT_${pin.slice(1,2).padStart(2,'0')}_PIN_${pin.slice(2)})</code></p>`;
   }
  }
  $('ra-pin-props').innerHTML=html;
 }
 change(el){
  const key=el.dataset.ra;if(!key&&!el.dataset.raSci&&!el.dataset.raSciTransfer&&!el.dataset.raGpt&&!el.dataset.raAdc&&!el.dataset.raIic&&!el.dataset.raSpi)return;const pin=this.pin,pins=this.draft.pins;
  if(key==='function'){if(!el.value)delete pins[pin];else{const old=pins[pin]||{};pins[pin]={function:el.value,...(old.label?{label:old.label}:{})};if(el.value==='IRQ')Object.assign(pins[pin],{edge:'FALLING',pull:'PULLUP',priority:12,callback:`external_irq${RA_IRQ_PINS[pin]}_callback`});if(el.value==='GPIO_Output')Object.assign(pins[pin],{initial:0,drive:'LOW'});if(el.value==='GPIO_Input')pins[pin].pull='NONE';if(el.value==='Peripheral')pins[pin].signal=signalsOf(pin)[0];}}
  else if(el.dataset.raSpi)this.spiValue(el);
  else if(el.dataset.raSciTransfer){const id=pins[pin]?.signal?.split('_')[0];if(id)this.uartTransfer(id,el.dataset.raSciTransfer,el.value);}
  else if(el.dataset.raSci==='mode'){const id=pins[pin]?.signal?.split('_')[0];if(id)this.sciMode(id,el.value);}
  else if(el.dataset.raSci){const id=pins[pin]?.signal?.split('_')[0];if(!id)return;const u=this.draft.peripherals[id];const v=el.value.trim();u[el.dataset.raSci]=el.dataset.raSci==='callback'?v:Number(v);}
  else if(el.dataset.raAdc){const per=this.draft.peripherals||={},u=(per.ADC0||={enabled:true}),k=el.dataset.raAdc,v=el.value.trim();u[k]=['mode','callback','trigger','elcEvent'].includes(k)?v:Number(v);
   // An ELC start trigger needs the g_elc stack: it comes with the choice (RASC adds the dependency the same way).
   if(k==='trigger'){if(v==='ELC'){u.elcEvent??='GPT1_COUNTER_OVERFLOW';if(!per.ELC?.enabled)per.ELC={enabled:true};}else{delete u.trigger;delete u.elcEvent;}}}
  else if(el.dataset.raIic==='mode'){const id=pins[pin]?.signal?.split('_')[0];if(id)this.iicMode(id,el.value);}
  else if(el.dataset.raIic){const id=pins[pin]?.signal?.split('_')[0];if(!id)return;const u=this.draft.peripherals[id],k=el.dataset.raIic,v=el.value.trim();u[k]=k==='slave'?(/^(0x[0-9a-f]+|\d+)$/i.test(v)?Number(v):NaN):['rate','callback'].includes(k)?v:Number(v);}
  else if(el.dataset.raGpt){const id=pins[pin]?.signal?.split('_')[0];if(!id)return;const u=this.draft.peripherals[id],k=el.dataset.raGpt,v=el.value.trim();u[k]=['mode','unit','callback'].includes(k)?v:Number(v);}
  else if(key){const p=pins[pin];if(!p)return;let v=el.value.trim();if(['initial','priority'].includes(key))v=Number(v);if(key==='label'&&!v)delete p.label;else if(key==='outputType'&&v==='CMOS')delete p.outputType;else p[key]=v;}
  this.syncChannels();
  $('ra-pinout-error').textContent='';try{validateRaMcu(this.draft);}catch(error){$('ra-pinout-error').textContent=error.message;}
  this.render();
 }
 commit(){
  try{const mcu=validateRaMcu(this.draft);this.apply({mcu});$('ra-pinout-dialog').close();}
  catch(error){$('ra-pinout-error').textContent=error.message;this.onError?.(error.message);}
 }
}
Object.assign(RaPinoutPanel.prototype,channelStacks,stacksTab,pinlessStacks,transferStacks,otherTabs);
