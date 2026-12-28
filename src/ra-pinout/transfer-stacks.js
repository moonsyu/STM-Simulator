// Methods of RaPinoutPanel: the transfer stacks (r_dtc, r_dmac; feature 36).
import {esc} from '../common.js';
import {RA_TRANSFER_DEFAULTS,RA_TRANSFER_MODES,RA_TRANSFER_ADDR_MODES,RA_DMAC_CHANNELS,raTransferEvents,raEventHasVector} from '../ra-config.js';
import {EVENT_LABEL} from './names.js';

export const transferStacks={
 // ---- Transfers (feature 36): New Stack → Transfer, and a UART's transmit / receive transfer.
 newTransfer(driver,extra={}){
  const per=this.draft.peripherals||={};let n=0;while(per['TRANSFER'+n])n++;
  const used=new Set(Object.values(per).filter(t=>t?.driver==='DMAC').map(t=>t.channel)),channel=RA_DMAC_CHANNELS.find(c=>!used.has(c))??0;
  // A DTC needs an event with a vector: the first one this configuration has (the ADC scan end, a timer, an IRQ pin).
  const events=raTransferEvents(driver),activation=driver==='DMAC'?'SOFTWARE':events.find(ev=>raEventHasVector(this.draft,ev))??'ADC0_SCAN_END';
  per['TRANSFER'+n]={enabled:true,...RA_TRANSFER_DEFAULTS,driver,activation,...(driver==='DMAC'?{channel,srcMode:'INCREMENTED',size:1,length:1}:{}),callback:'',...extra};
  if(driver!=='DMAC')delete per['TRANSFER'+n].channel;
  return 'TRANSFER'+n;
 },
 uartTransfer(id,key,value){
  const per=this.draft.peripherals||={},u=per[id];if(!u)return;
  if(u[key]){delete per[u[key]];delete u[key];}
  if(value==='DTC')u[key]=this.newTransfer('DTC',{activation:`${id}_${key==='transferTx'?'TXI':'RXI'}`});
 },
 transferValue(el){
  const id=el.dataset.raTransferId,k=el.dataset.raTransferField,q=this.draft.peripherals?.[id];if(!q)return;const v=el.value.trim();
  q[k]=['activation','mode','srcMode','destMode','repeatArea','irq','callback'].includes(k)?v:Number(v);
 },
 transferCard(id){
  const p={...RA_TRANSFER_DEFAULTS,...this.draft.peripherals[id]},g=`g_transfer${id.slice(8)}`,dmac=p.driver==='DMAC',api=dmac?'DMAC':'DTC';
  const owner=Object.entries(this.draft.peripherals).find(([k,u])=>/^SCI\d$/.test(k)&&u?.enabled&&(u.transferTx===id||u.transferRx===id));
  const option=(value,label,cur)=>`<option value="${value}" ${String(value)===String(cur)?'selected':''}>${label}</option>`;
  const sel=(k,values)=>`<select data-ra-transfer-field="${k}" data-ra-transfer-id="${id}">${values.map(([v,l])=>option(v,l,p[k])).join('')}</select>`;
  const num=(k,min,max)=>`<input type="number" data-ra-transfer-field="${k}" data-ra-transfer-id="${id}" min="${min}" max="${max}" step="1" value="${p[k]}">`;
  const addr=RA_TRANSFER_ADDR_MODES.map(m=>[m,{FIXED:'Fixed',INCREMENTED:'Incremented',DECREMENTED:'Decremented'}[m]]);
  let fields,hint;
  if(owner){
   const [uart,u]=owner,tx=u.transferTx===id;
   fields=`<label>Activation Source<input value="${uart} ${tx?'TXI':'RXI'}" readonly title="r_sci_uart이 정합니다"></label><label>Mode<input value="Normal · 1 Byte · ${tx?'Source Incremented → TDR':'RDR → Destination Incremented'}" readonly></label>`;
   hint=`g_uart${uart.slice(3)}의 ${tx?'송신':'수신'} 전송입니다. R_SCI_UART_Open이 이 DTC를 열고, ${tx?'R_SCI_UART_Write는 첫 바이트만 CPU가 쓰고 나머지는 TXI마다 DTC가 TDR로 옮깁니다. 마지막 바이트를 옮기면 TX_DATA_EMPTY, 다 보내면 TX_COMPLETE가 옵니다.':'R_SCI_UART_Read의 버퍼로 RXI마다 DTC가 RDR을 옮기고, 다 받으면 RX_COMPLETE가 옵니다.'} Pins의 ${uart} 카드에서 None으로 바꾸면 없어집니다.`;
  }else{
   const events=raTransferEvents(p.driver);
   fields=(dmac?`<label>Channel${sel('channel',RA_DMAC_CHANNELS.map(c=>[c,'Channel '+c]))}</label>`:'')
    +`<label>Activation Source${sel('activation',events.map(ev=>[ev,EVENT_LABEL(ev)+(!dmac&&!raEventHasVector(this.draft,ev)?' (벡터 없음)':'')]))}</label>`
    +`<label>Mode${sel('mode',RA_TRANSFER_MODES.map(m=>[m,{NORMAL:'Normal',REPEAT:'Repeat',BLOCK:'Block'}[m]]))}</label><label>Transfer Size${sel('size',[[1,'1 Byte'],[2,'2 Bytes'],[4,'4 Bytes']])}</label>`
    +`<label>Source Address Mode${sel('srcMode',addr)}</label><label>Destination Address Mode${sel('destMode',addr)}</label>`
    +(p.mode!=='NORMAL'?`<label>Repeat Area (Unused in Normal Mode)${sel('repeatArea',[['SOURCE','Source'],['DESTINATION','Destination']])}</label>`:'')
    +`<label>Interrupt Frequency${sel('irq',[['END','After all transfers have completed'],['EACH','After each transfer']])}</label>`
    +`<label>Number of Transfers${num('length',0,p.mode==='NORMAL'?65535:dmac?1024:256)}</label>`+(p.mode!=='NORMAL'?`<label>Number of Blocks${num('blocks',0,65535)}</label>`:'')
    +(dmac?`<label>Callback<input data-ra-transfer-field="callback" data-ra-transfer-id="${id}" value="${esc(p.callback)}" placeholder="NULL" spellcheck="false"></label>${p.callback?`<label>Transfer End Interrupt Priority${sel('priority',Array.from({length:16},(_,i)=>[i,`Priority ${i}`]))}</label>`:''}`:'');
   const mode={NORMAL:'한 번 활성화될 때마다 1단위, Number of Transfers만큼 옮기면 끝',REPEAT:'1단위씩 옮기고 Number of Transfers마다 반복 영역 주소가 처음으로 돌아감(끝나지 않음)'+(dmac?' — DMAC는 Number of Blocks번 반복 뒤 끝':''),BLOCK:'활성화마다 Number of Transfers 단위(한 블록)를 옮기고 Number of Blocks 블록 뒤 끝'}[p.mode];
   hint=`${mode}. R_${api}_Open(&amp;${g}_ctrl, &amp;${g}_cfg) 뒤 R_${api}_Reset(&amp;${g}_ctrl, 소스, 목적지, 횟수)가 주소와 횟수를 정하고 전송을 켭니다. `
    +(dmac?(p.activation==='SOFTWARE'?`R_DMAC_SoftwareStart(&amp;${g}_ctrl, TRANSFER_START_MODE_REPEAT)로 시작합니다. `:`${esc(p.activation)} 이벤트마다 움직입니다(DELSR). `)+(p.callback?`끝나면 ${esc(p.callback)}(dmac_int_isr)이 불립니다.`:'콜백 이름을 쓰면 끝 인터럽트가 켜집니다.')
     :`${esc(p.activation)} 인터럽트를 DTC가 가로채 전송하고, 전송이 끝나면(또는 매번) 그 인터럽트가 CPU로 가 원래 스택의 콜백이 불립니다. ADC 결과는 R_ADC_InfoGet의 p_address에서 읽습니다.`);
  }
  return `<article class="ra-stack" data-ra-transfer="${id}"><header><b>${g}</b><span>Transfer (r_${api.toLowerCase()})</span>${owner?'':`<button type="button" data-ra-transfer-remove="${id}">삭제</button>`}</header><div class="ra-stack-fields">${fields}</div><p class="form-hint">${hint}</p></article>`;
 },
};
