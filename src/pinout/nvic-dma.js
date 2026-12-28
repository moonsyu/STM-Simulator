// Methods of PinoutPanel: the NVIC table, the NVIC settings on a card and the DMA requests.
import {validateMcu,configProblems,DMA_MODES,DMA_PRIORITIES,dmaPeripheral,dmaDirection,dmaRequestsOf} from '../mcu-config.js';
import {familyProfile,irqNamesOf} from '../mcu-family.js';
import {$,esc} from '../common.js';
import {IRQ_NUMBERS} from '../hal-nvic.js';
import {SYSTEM_IRQS,irqLabel,irqAvailable,dmaForced,nvicGroup,tickPriority,priorityLimits,NVIC_GROUP_DEFAULT} from '../nvic-config.js';
import {numberInput,numberText} from './fields.js';

export const nvicDma={
  // One NVIC row (the table and a peripheral's NVIC Settings use the same config entry).
  irqRow(config,irq,{card=false}={}){
    const n=config.nvic[irq]||{enabled:false,priority:0},forced=dmaForced(config,irq),lim=priorityLimits(nvicGroup(config)),k=card?'card-':'';
    return `<div class="irq-row" role="row"><label class="irq-name" role="cell"><input type="checkbox" data-${k}irq="${irq}" ${n.enabled||forced?'checked':''} ${forced?'disabled title="사용 중인 DMA 스트림의 인터럽트는 항상 켜집니다 (CubeMX Force DMA channels Interrupts)."':''}><span title="${irq}">${esc(irqLabel(irq))}</span></label><input type="number" role="cell" min="0" max="${lim.preempt}" value="${numberText(n.priority)}" data-${k}priority="${irq}" aria-label="${irq} Preemption Priority"><input type="number" role="cell" min="0" max="${lim.sub}" value="${numberText(n.sub??0)}" data-${k}sub="${irq}" aria-label="${irq} Sub Priority" ${lim.sub?'':'disabled'}></div>`;
  },
  bindIrqRows(root,{card=false}={}){
    const k=card?'card':'',on=(name,fn)=>root.querySelectorAll(`[data-${card?'card-':''}${name}]`).forEach(el=>el.onchange=()=>{fn(el.dataset[k?k+name[0].toUpperCase()+name.slice(1):name],el);card?this.render():(this.updateNvicCount(),this.refreshProblems());});
    const entry=irq=>this.draft.nvic[irq]??={enabled:dmaForced(this.draft,irq),priority:0};
    on('irq',(irq,el)=>{entry(irq).enabled=el.checked;});
    on('priority',(irq,el)=>{entry(irq).priority=numberInput(el);});
    on('sub',(irq,el)=>{const v=numberInput(el);if(v)entry(irq).sub=v;else delete entry(irq).sub;});
  },
  updateNvicCount(){const config=this.draft,on=Object.entries(config.nvic).filter(([irq,n])=>n.enabled||dmaForced(config,irq)).length;$('pinout-nvic-count').textContent=on?`(${on})`:'';const open=$('pinout-peripherals').querySelector('[data-open-nvic] small');if(open)open.textContent=`켜진 인터럽트 ${on}개 · Priority Group ${nvicGroup(config)}`;},
  renderNvic(){
    const config=this.draft,fam=familyProfile(config.family),numbers=fam.irqNumbers??IRQ_NUMBERS,lim=priorityLimits(nvicGroup(config)),show=$('nvic-show').value,q=$('nvic-search').value.trim().toLowerCase();
    $('nvic-group').innerHTML=[0,1,2,3,4].map(g=>`<option value="${g}" ${nvicGroup(config)===g?'selected':''}>${g} bits for pre-emption priority ${4-g} bits for subpriority</option>`).join('');
    $('nvic-group-hint').textContent=`NVIC_PRIORITYGROUP_${nvicGroup(config)} · Preemption 0~${lim.preempt}, Sub 0~${lim.sub}${nvicGroup(config)===NVIC_GROUP_DEFAULT?' (HAL 기본값)':''}`;
    const match=(irq,label)=>!q||irq.toLowerCase().includes(q)||label.toLowerCase().includes(q);
    const irqs=irqNamesOf(config.family).filter(irq=>(show==='all'||show==='enabled'&&(config.nvic[irq]?.enabled||dmaForced(config,irq))||show==='available'&&(irqAvailable(config,irq)||dmaForced(config,irq)))&&match(irq,irqLabel(irq))).sort((a,b)=>(numbers[a]??99)-(numbers[b]??99));
    const system=SYSTEM_IRQS.filter(([irq,label])=>match(irq,label)).map(([irq,label])=>irq==='SysTick_IRQn'?`<div class="irq-row system" role="row"><label class="irq-name" role="cell"><input type="checkbox" checked disabled><span title="${irq}">${label}</span></label><input type="number" role="cell" id="nvic-tick" min="0" max="${lim.preempt}" value="${tickPriority(config)}" aria-label="SysTick_IRQn Preemption Priority"><input type="number" role="cell" value="0" disabled aria-label="SysTick_IRQn Sub Priority"></div>`:`<div class="irq-row system" role="row"><label class="irq-name" role="cell"><input type="checkbox" checked disabled><span title="${irq}">${label}</span></label><input type="number" role="cell" value="0" disabled aria-label="${irq} Preemption Priority"><input type="number" role="cell" value="0" disabled aria-label="${irq} Sub Priority"></div>`).join('');
    $('pinout-nvic').innerHTML=`<div class="irq-row irq-head" role="row"><span role="columnheader">NVIC Interrupt Table · Enabled</span><span role="columnheader" title="Preemption Priority">Pre.</span><span role="columnheader" title="Sub Priority">Sub</span></div>${system}${irqs.map(irq=>this.irqRow(config,irq)).join('')}${irqs.length?'':`<p class="pinout-hint">${show==='available'?'켜진 주변장치·EXTI 핀·DMA가 없습니다. 주변장치를 켜거나 "모든 인터럽트"를 고르세요.':'맞는 인터럽트가 없습니다.'}</p>`}`;
    this.bindIrqRows($('pinout-nvic'));
    $('nvic-tick')&&($('nvic-tick').onchange=()=>{const v=numberInput($('nvic-tick'));config.tickPriority=v;this.refreshProblems();});
    this.updateNvicCount();
  },
  // DMA requests of the enabled peripherals: stream/channel, direction, normal/circular, priority.
  dmaCard(config){
    const requestsOf=dmaRequestsOf(config.family),f1=familyProfile(config.family).pinMux==='remap',enabled=id=>id===null||config.peripherals[id]?.enabled,requests=Object.keys(requestsOf).filter(r=>enabled(dmaPeripheral(r)));
    const dir={P2M:'주변장치→메모리',M2P:'메모리→주변장치',M2M:'메모리→메모리'};
    return `<section class="peripheral-card dma-card"><strong>DMA</strong><small class="serial-mode-note">활성화한 주변장치의 DMA 요청 · ${f1?'요청마다 고정된 DMA1 채널(RM0008)':'스트림/채널은 RM0390 매핑만 표시'} · 생성 코드에 MX_DMA_Init와 __HAL_LINKDMA를 추가합니다.</small>${requests.map(r=>{const d=config.dma?.[r],on=!!d;return `<div class="dma-row"><label class="check-label"><input type="checkbox" data-dma-request="${r}" ${on?'checked':''}>${r} · ${dir[dmaDirection(r)]}</label>${on?`<label>${f1?'채널':'스트림'}<select data-dma-field="${r}" data-key="route" aria-label="${r} ${f1?'채널':'스트림'}">${requestsOf[r].map(([st,ch])=>`<option value="${st}:${ch??0}" ${d.stream===st&&(ch===null||d.channel===ch)?'selected':''}>${st}${ch===null?'':' · CH'+ch}</option>`).join('')}</select></label><label>모드<select data-dma-field="${r}" data-key="mode" aria-label="${r} 모드">${DMA_MODES.filter(m=>r!=='MEMTOMEM'||m==='normal').map(m=>`<option value="${m}" ${d.mode===m?'selected':''}>${m==='circular'?'Circular':'Normal'}</option>`).join('')}</select></label><label>우선순위<select data-dma-field="${r}" data-key="priority" aria-label="${r} 우선순위">${DMA_PRIORITIES.map(v=>`<option value="${v}" ${d.priority===v?'selected':''}>${v.replace('_',' ')}</option>`).join('')}</select></label>`:''}</div>`;}).join('')||'<small>DMA를 사용할 UART/ADC/SPI/I2C/TIM(PWM)/DCMI/SDIO를 먼저 활성화하세요.</small>'}</section>`;
  },
  bindDma(config){
    const root=$('pinout-peripherals');
    root.querySelectorAll('[data-dma-request]').forEach(el=>el.onchange=()=>{this.sync();const r=el.dataset.dmaRequest;config.dma??={};if(el.checked){const options=dmaRequestsOf(config.family)[r],used=new Set(Object.values(config.dma).map(d=>d.stream)),[stream,channel]=options.find(([st])=>!used.has(st))??options[0];config.dma[r]={stream,channel:channel??0,mode:'normal',priority:'low'};}else delete config.dma[r];if(!Object.keys(config.dma).length)delete config.dma;this.render();});
    root.querySelectorAll('[data-dma-field]').forEach(el=>el.onchange=()=>{const d=config.dma[el.dataset.dmaField];if(el.dataset.key==='route'){const [stream,channel]=el.value.split(':');d.stream=stream;d.channel=Number(channel);}else d[el.dataset.key]=el.value;$('pinout-errors').textContent=(()=>{try{validateMcu(config);return configProblems(config).join('\n');}catch(e){return e.message;}})();});
  },
};
