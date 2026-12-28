// Methods of RaPinoutPanel: the cards of the stacks without pins (watchdogs, RTC, flash, low power, USB, CAN …).
import {esc} from '../common.js';
import {RA_IRQ_PINS,raAgtCounts,raClockHz,RA_WDT,RA_WDT_WINDOW_START,RA_WDT_WINDOW_END,raWdtTiming,RA_RTC_DEFAULTS,RA_LPM_DEFAULTS,RA_LPM_MODES,RA_LPM_MODE_NAMES,RA_LPM_WAKE,RA_LPM_CANCEL,raDsPin,RA_FLASH_DEFAULTS,RA_ADC_ELC_EVENTS,RA_USB_DEFAULTS,RA_CAN_DEFAULTS,RA_CAN_BITRATES} from '../ra-config.js';
import {RA_DF_BASE,RA_DF_SIZE,RA_DF_BLOCK,RA_DF_UNIT,dataFlashUsed} from '../ra-data-flash.js';
import {lpmWakeLabel,lpmCancelLabel} from '../ra-lpm.js';
import {PRIORITIES,STACK_NAMES,EVENT_LABEL,SUBCLOCK_NOTE,WDT_DEFAULTS,hexAddr} from './names.js';

export const pinlessStacks={
 // A stack without pins (New Stack → Monitoring · System): the watchdogs with the Properties RASC shows for them.
 pinlessCard(id){
  const p=this.draft.peripherals[id],[name,module]=STACK_NAMES[id],option=(value,label,cur)=>`<option value="${value}" ${String(value)===String(cur)?'selected':''}>${label}</option>`;
  const sel=(field,values,cur)=>`<select data-ra-field="${field}">${values.map(([v,l])=>option(v,l,cur)).join('')}</select>`;
  let fields='',hint='';
  if(RA_WDT[id]){
   const q={...WDT_DEFAULTS(id),...p};let timing='';try{const t=raWdtTiming(this.draft,id);timing=`${id==='IWDT'?'IWDTCLK 15 kHz':`PCLKB ${raClockHz(this.draft,'pclkb')/1e6} MHz`} / ${q.clockDiv} = ${Number(t.hz.toPrecision(6))} Hz × ${q.timeout} 클록 → ${Number(t.ms.toPrecision(4))} ms 안에 새로 고침해야 합니다.`;}catch(error){timing=error.message;}
   fields=(id==='WDT'?`<label>Start Mode${sel('startMode',[['REGISTER','Register Start Mode'],['AUTO','Auto Start Mode (OFS0)']],q.startMode)}</label>`:`<label>Start Mode<input value="Auto Start Mode (OFS0)" readonly title="RA6E1의 IWDT는 OFS0으로만 시작합니다"></label>`)
    +`<label>Timeout${sel('timeout',RA_WDT[id].timeouts.map(v=>[v,`${v} Cycles`]),q.timeout)}</label><label>Clock Division Ratio${sel('clockDiv',RA_WDT[id].dividers.map(v=>[v,`${id==='IWDT'?'IWDTCLK':'PCLKB'}/${v}`]),q.clockDiv)}</label>`
    +`<label>Window Start Position${sel('windowStart',RA_WDT_WINDOW_START.map(v=>[v,v===100?'100 (Window Position Not Specified)':`${v} %`]),q.windowStart)}</label><label>Window End Position${sel('windowEnd',RA_WDT_WINDOW_END.map(v=>[v,v===0?'0 (Window Position Not Specified)':`${v} %`]),q.windowEnd)}</label>`
    +`<label>Reset Control${sel('reset',[['RESET','Reset Output'],['NMI','NMI Generated']],q.reset)}</label><label>Stop Control${sel('stopInSleep',[[0,'WDT Count Enabled in Low Power Mode'],[1,'WDT Count Disabled in Low Power Mode']],q.stopInSleep?1:0)}</label>`
    +`<label>NMI Callback<input data-ra-field="callback" value="${esc(q.reset==='NMI'?q.callback:'')}" placeholder="NULL" spellcheck="false"${q.reset==='NMI'?'':' disabled title="Reset Output에서는 콜백이 없습니다(FSP: p_callback이 NULL이어야 R_'+id+'_Open이 성공). NMI Generated로 바꾸면 쓸 수 있습니다."'}></label>`;
   hint=`${esc(timing)} ${id==='IWDT'||q.startMode==='AUTO'?'리셋 직후부터 셉니다(OFS0, bsp_mcu_ofs_cfg.h).':'R_WDT_Open 뒤 첫 R_WDT_Refresh부터 셉니다.'} R_${id}_Open(&amp;${name}_ctrl, &amp;${name}_cfg) · R_${id}_Refresh(&amp;${name}_ctrl). 시간 초과면 ${q.reset==='NMI'?`NMI로 ${esc(q.callback||'콜백')}을 부릅니다`:'MCU가 리셋되고 실행 로그에 남습니다'}. 리셋 원인은 R_SYSTEM-&gt;RSTSR1_b.${id}RF로 읽습니다.`;
  }
  if(id==='RTC'){
   const q={...RA_RTC_DEFAULTS,...p},prio=(field,cur,none)=>`<select data-ra-field="${field}">${PRIORITIES(cur===null?'':cur,none)}</select>`;
   fields=`<label>Clock Source${sel('clockSource',[['LOCO','LOCO'],['SUBCLOCK','Sub-Clock']],q.clockSource)}</label>`
    +(q.clockSource==='LOCO'?`<label>Frequency Comparison Value (LOCO)<input type="number" data-ra-field="freqCompare" min="8" max="510" step="1" value="${q.freqCompare}"></label>`:'')
    +`<label>시작 시각 (시뮬레이터)${sel('start',[['SIMULATION','시뮬레이션: 2000-01-01 00:00:00'],['HOST_TIME','PC 시각 (배터리로 계속 돈 RTC처럼)']],q.start)}</label>`
    +`<label>Callback<input data-ra-field="callback" value="${esc(q.callback)}" placeholder="NULL" spellcheck="false"></label><label>Alarm Interrupt Priority${prio('alarmPriority',q.alarmPriority,true)}</label><label>Period Interrupt Priority${prio('periodicPriority',q.periodicPriority,true)}</label><label>Carry Interrupt Priority${prio('carryPriority',q.carryPriority,false)}</label>`;
   hint=`${q.clockSource==='SUBCLOCK'?esc(SUBCLOCK_NOTE)+' ':'LOCO 32.768 kHz로 셉니다(RFRL '+q.freqCompare+'). '}${q.start==='HOST_TIME'?'실행을 시작할 때 RTC가 PC 시각을 갖고 돌고 있으며, R_RTC_Open이 멈추지 않습니다(r_rtc_cfg.h RTC_CFG_OPEN_SET_CLOCK_SOURCE 0) — R_RTC_CalendarTimeGet이 바로 PC 시각을 읽습니다.':'실행마다 2000-01-01 00:00:00에서 시작하고, R_RTC_Open이 RTC를 멈추니 R_RTC_CalendarTimeSet으로 시각을 정하세요.'} R_RTC_PeriodicIrqRateSet(1/256~2초) · R_RTC_CalendarAlarmSet의 콜백은 ${esc(q.callback||'(없음)')}에서 RTC_EVENT_PERIODIC_IRQ · RTC_EVENT_ALARM_IRQ로 옵니다. MCU 리셋에도 시각은 이어집니다.`;
  }
  if(id==='FLASH'){
   const q={...RA_FLASH_DEFAULTS,...p},saved=dataFlashUsed(this.getProject().dataFlash);
   fields=`<label>Code Flash Programming<input value="Disabled" readonly title="시뮬레이터는 데이터 플래시만 프로그램합니다(r_flash_hp_cfg.h FLASH_HP_CFG_CODE_FLASH_PROGRAMMING_ENABLE 0)"></label><label>Data Flash Programming<input value="Enabled" readonly></label>`
    +`<label>Data Flash Background Operation${sel('bgo',[[0,'Disabled'],[1,'Enabled']],q.bgo?1:0)}</label>`
    +`<label>Callback<input data-ra-field="callback" value="${esc(q.bgo?q.callback:'')}" placeholder="NULL" spellcheck="false"${q.bgo?'':' disabled title="Background Operation이 Disabled면 r_flash_hp가 콜백을 부르지 않습니다(R_FLASH_HP_Open이 콜백을 받지 않음). Enabled로 바꾸면 쓸 수 있습니다."'}></label>`
    +(q.bgo?`<label>Flash Ready Interrupt Priority<select data-ra-field="readyPriority">${PRIORITIES(q.readyPriority)}</select></label><label>Flash Error Interrupt Priority<select data-ra-field="errorPriority">${PRIORITIES(q.errorPriority)}</select></label>`:'');
   hint=`데이터 플래시: ${hexAddr(RA_DF_BASE)}~${hexAddr(RA_DF_BASE+RA_DF_SIZE-1)} (${RA_DF_SIZE/1024} KB) · 지우기 블록 ${RA_DF_BLOCK}바이트 · 쓰기 단위 ${RA_DF_UNIT}바이트. R_FLASH_HP_Open(&amp;${name}_ctrl, &amp;${name}_cfg) 뒤 R_FLASH_HP_Erase(&amp;${name}_ctrl, 주소, 블록 수)로 지운 곳에만 R_FLASH_HP_Write(&amp;${name}_ctrl, (uint32_t) 버퍼, 주소, 바이트 수)로 쓸 수 있습니다(지우지 않고 다시 쓰면 FSP_ERR_WRITE_FAILED). 읽기는 주소를 포인터로 — *(uint32_t *) ${hexAddr(RA_DF_BASE)}. 지운 곳을 읽은 값은 실제 칩에서 정해지지 않으니, 썼는지는 R_FLASH_HP_BlankCheck로 확인하세요. `
    +(q.bgo?`Background Operation: 호출이 바로 돌아오고 끝나면 ${esc(q.callback||'콜백(R_FLASH_HP_CallbackSet)')}이 FLASH_EVENT_ERASE_COMPLETE · WRITE_COMPLETE · BLANK · NOT_BLANK · ERR_FAILURE로 불립니다. 그동안 데이터 플래시는 읽지 못합니다. `:'Background Operation 없이는 호출이 끝날 때까지 기다립니다(인터럽트 없음). ')
    +`내용은 MCU 리셋에도, 실행을 멈췄다 다시 실행해도 남습니다(프로젝트에 저장).</p><p class="form-hint" data-ra-flash-saved>프로젝트에 저장된 데이터 플래시: ${saved?`${saved}바이트`:'없음(모두 지워진 상태)'} <button type="button" data-ra-flash-clear${saved?'':' disabled'}>데이터 플래시 지우기</button>`;
  }
  if(id==='ELC'){
   const adc=this.draft.peripherals?.ADC0,cur=adc?.trigger==='ELC'?adc.elcEvent||'GPT1_COUNTER_OVERFLOW':'';
   fields=`<label>ELC_PERIPHERAL_ADC0 (ADC0 Start)<select data-ra-elc-adc>${option('','No allocation',cur)}${RA_ADC_ELC_EVENTS.map(k=>option(k,EVENT_LABEL(k),cur)).join('')}</select></label>`;
   hint=`g_elc_cfg (ra_gen/elc_data.c)의 링크: ${cur?`ADC0 ← ${esc(cur)}`:'없음'}. 링크된 이벤트는 CPU 인터럽트 없이 주변장치를 바로 움직입니다(예: GPT1 주기 → ADC0 스캔 시작). R_ELC_Open(&amp;g_elc_ctrl, &amp;g_elc_cfg) · R_ELC_Enable(&amp;g_elc_ctrl) 뒤에 동작하고, R_ELC_LinkSet · LinkBreak로 바꾸며, R_ELC_SoftwareEventGenerate(&amp;g_elc_ctrl, ELC_SOFTWARE_EVENT_0)는 코드에서 이벤트를 냅니다. 시뮬레이터가 받는 쪽은 ADC0 스캔 시작이고(그룹 A), GPT 시작·정지 · ADC 그룹 B · I/O 포트 링크는 실행 로그에 안내만 남깁니다.${adc?.enabled?'':' ADC0은 Pins에서 AN 핀을 Analog로 정하면 켜집니다.'}`;
  }
  if(id==='LPM'){
   const q={...RA_LPM_DEFAULTS,...p},pins=this.draft.pins,irqPin=ch=>Object.keys(pins).find(x=>pins[x].function==='IRQ'&&RA_IRQ_PINS[x]===ch);
   const check=(list,value,label,on)=>`<label class="ra-lpm-check"><input type="checkbox" data-ra-lpm="${list}" value="${value}" ${on?'checked':''}>${esc(label)}</label>`;
   fields=`<label>Low Power Mode${sel('mode',RA_LPM_MODES.map(m=>[m,`${RA_LPM_MODE_NAMES[m]} mode`]),q.mode)}</label>`;
   if(q.mode==='STANDBY'){
    // The IRQ channels that have an External IRQ stack (others have no interrupt to wake with), and what is already chosen.
    const names=RA_LPM_WAKE.filter(n=>{const m=/^IRQ(\d+)$/.exec(n);return !m||q.wake.includes(n)||irqPin(Number(m[1]));});
    fields+=`<div class="ra-lpm-list" data-ra-lpm-wake><span>Wake Sources (WUPEN)</span>${names.map(n=>{const m=/^IRQ(\d+)$/.exec(n),pin=m&&irqPin(Number(m[1]));return check('wake',n,m?`${n}${pin?` · ${pin}`:' · External IRQ 스택 없음'}`:lpmWakeLabel(n),q.wake.includes(n));}).join('')}</div>`;
   }
   if(q.mode==='DEEP'){
    fields+=`<label>I/O Port Retention${sel('ioKeep',[[1,'Maintain the IO port states (IOKEEP)'],[0,'Do not maintain (reset state)']],q.ioKeep?1:0)}</label><label>Power-Supply Control${sel('power',[['DEEPCUT0','DEEPCUT0 · LOCO · AGT 전원 유지'],['DEEPCUT1','DEEPCUT1 · LOCO · AGT 전원 끔'],['DEEPCUT3','DEEPCUT3 · LOCO · AGT 끔, LVD 끔']],q.power)}</label>`
     +`<div class="ra-lpm-list" data-ra-lpm-cancel><span>Cancel Sources (DPSIER)</span>${RA_LPM_CANCEL.map(n=>check('cancel',n,lpmCancelLabel(n),q.cancel.includes(n))).join('')}</div>`
     +q.cancel.filter(n=>/^IRQ/.test(n)).map(n=>`<label>${n}-DS Edge<select data-ra-lpm-edge="${n}">${option('FALLING','Falling',q.cancelRising.includes(n)?'RISING':'FALLING')}${option('RISING','Rising',q.cancelRising.includes(n)?'RISING':'FALLING')}</select></label>`).join('');
   }
   const notes=[];
   // An AGT source needs its stack, and a count source that runs in the mode (LOCO: the period decides, raAgtCounts).
   const agtNote=(n,mode)=>{const t=this.draft.peripherals?.['AGT'+n];let source='';try{source=t?.enabled?raAgtCounts(raClockHz(this.draft,'pclkb'),Number(n),t.period,t.unit).source:'';}catch{source='';}
    if(!t?.enabled)notes.push(`AGT${n} 스택이 없습니다(New Stack → Timers).`);else if(source!=='LOCO')notes.push(`AGT${n}은 PCLKB로 세어 ${mode}에서 멈춥니다 — 주기를 ${Number((65536*8/raClockHz(this.draft,'pclkb')*1000).toFixed(1))} ms보다 길게 정해 LOCO로 세게 하세요.`);};
   if(q.mode==='SLEEP')notes.push('CPU만 멈추고 주변장치는 계속 동작합니다. 켜 둔 인터럽트가 깨웁니다.');
   if(q.mode==='STANDBY'){
    notes.push('클록이 멈춥니다(GPT · PCLKB로 세는 AGT · WDT · SCI 등). RTC와 LOCO로 세는 AGT는 계속 돕니다. 고른 소스의 인터럽트만 깨우며, 그 인터럽트가 켜져 있어야 합니다.');
    if(!q.wake.length)notes.push('깨우는 소스가 없습니다 — 리셋으로만 깨어납니다.');
    for(const n of q.wake){const m=/^AGT(\d)UD$/.exec(n);if(m)agtNote(m[1],'Software Standby');}
    if(q.wake.some(n=>/^RTC/.test(n))&&!this.draft.peripherals?.RTC?.enabled)notes.push('RTC 스택이 없습니다(New Stack → Realtime Clock).');
   }
   if(q.mode==='DEEP'){
    notes.push('해제 소스가 오면 MCU가 리셋되어 처음부터 다시 실행됩니다(R_SYSTEM-&gt;RSTSR0_b.DPSRSTF가 1). 핀으로는 IRQn-DS 핀만 해제합니다.');
    notes.push(q.ioKeep?'I/O 포트 상태는 리셋 뒤에도 그대로이고 R_LPM_IoKeepClear(NULL)를 부를 때 풀립니다.':'해제되면 I/O 포트는 리셋 상태가 됩니다.');
    if(!q.cancel.length)notes.push('해제 소스가 없습니다 — 리셋으로만 깨어납니다.');
    for(const n of q.cancel){const m=/^IRQ(\d+)$/.exec(n);if(!m)continue;const ch=Number(m[1]),used=irqPin(ch),ds=raDsPin(ch);if(used&&used!==ds)notes.push(`IRQ${ch} 스택은 ${used}(IRQ${ch})에 있습니다 — Deep Software Standby는 IRQ${ch}-DS 핀 ${ds}의 엣지로만 해제됩니다.`);}
    for(const n of q.cancel){const m=/^AGT(\d)$/.exec(n);if(m)agtNote(m[1],'Deep Software Standby');}
    if(q.power!=='DEEPCUT0'&&q.cancel.some(n=>/^(RTC|AGT)/.test(n)))notes.push(`${q.power}에서는 LOCO와 AGT 전원이 꺼집니다 — LOCO로 세는 RTC와 AGT는 해제하지 못합니다.`);
    if(q.cancel.some(n=>/^RTC/.test(n))&&!this.draft.peripherals?.RTC?.enabled)notes.push('RTC 스택이 없습니다(New Stack → Realtime Clock).');
   }
   hint=`${notes.join(' ')} R_LPM_Open(&amp;g_lpm0_ctrl, &amp;g_lpm0_cfg) · R_LPM_LowPowerModeEnter(&amp;g_lpm0_ctrl). 다른 모드는 코드에서 lpm_cfg_t를 만들어 R_LPM_LowPowerReconfigure로 바꿉니다. 진입과 깨어남은 실행 로그(LPM)에 남습니다.`;
  }
  if(id==='USB'){
   const q={...RA_USB_DEFAULTS,...p};
   fields=`<label>Interrupt Priority (USBI)<select data-ra-field="priority">${PRIORITIES(q.priority)}</select></label><label>Interrupt Priority (USBR)<select data-ra-field="resumePriority">${PRIORITIES(q.resumePriority)}</select></label><label>Callback<input data-ra-field="callback" value="${esc(q.callback)}" placeholder="NULL" spellcheck="false"></label>`;
   hint='실물 보드는 J3·J4의 USB 신호를 USB 커넥터에 직접 배선해야 합니다.';
  }
  // CAN (r_can, feature 40): bit rate, ID mode, four mailboxes (transmit or receive, with the ID) and their mask; no hint line.
  if(id==='CAN0'){
   const q={...RA_CAN_DEFAULTS,...p},hexId=v=>Number.isInteger(v)?'0x'+v.toString(16).toUpperCase().padStart(3,'0'):'';
   fields=`<label>Bit Rate${sel('bitrate',RA_CAN_BITRATES.map(v=>[v,`${v} kbps`]),q.bitrate)}</label><label>ID Mode${sel('idMode',[['STANDARD','Standard'],['EXTENDED','Extended']],q.idMode)}</label>`
    +q.mailboxes.map((m,j)=>`<label>MB${j}<select data-ra-can-mb="${j}" data-ra-can-key="type">${option('TRANSMIT','Transmit',m.type)}${option('RECEIVE','Receive',m.type)}</select><input data-ra-can-mb="${j}" data-ra-can-key="id" value="${hexId(m.id)}" spellcheck="false"></label>`).join('')
    +`<label>Mask<input data-ra-field="mask" value="${hexId(q.mask)}" spellcheck="false"></label><label>Interrupt Priority<select data-ra-field="priority">${PRIORITIES(q.priority)}</select></label><label>Callback<input data-ra-field="callback" value="${esc(q.callback)}" spellcheck="false"></label>`;
  }
  return `<article class="ra-stack" data-ra-stack="${id}"><header><b>${name}</b><span>${module}</span><button type="button" data-ra-remove="${id}">삭제</button></header><div class="ra-stack-fields">${fields}</div>${id==='CAN0'?'':`<p class="form-hint">${hint}</p>`}</article>`;
 },
};
