// Methods of RaPinoutPanel: the Clocks, BSP and Summary tabs.
import {$,esc} from '../common.js';
import {RA_IRQ_PINS,RA_CLOCK_LIMITS,raFamily,RA_BSP_DEFAULTS,RA_RTC_DEFAULTS} from '../ra-config.js';
import {STACK_NAMES,isTransfer,SUBCLOCK_NOTE} from './names.js';

export const otherTabs={
 // Clocks tab: HOCO → PLL → the internal clock dividers, with the resulting frequencies and their limits.
 renderClocks(){
  const fam=raFamily(this.draft.family),c={...fam.clock,...(this.draft.clock||{})},pll=c.hocoMHz/c.pllDiv*c.pllMul;
  const sel=(k,values,fmt=v=>v)=>`<select data-ra-clock="${k}">${values.map(v=>`<option value="${v}" ${v===c[k]?'selected':''}>${fmt(v)}</option>`).join('')}</select>`;
  const divs=[1,2,4,8,16,32,64],rows=Object.entries(RA_CLOCK_LIMITS).map(([k,max])=>{const f=pll/c[k+'Div'];return `<tr class="${f>max+1e-9?'over':''}"><th>${k.toUpperCase()}</th><td>${sel(k+'Div',divs,v=>'/ '+v)}</td><td>${+f.toFixed(3)} MHz</td><td>최대 ${max} MHz</td></tr>`;}).join('');
  $('ra-clocks').innerHTML=`<div class="ra-clock-tree"><label>HOCO ${sel('hocoMHz',[16,18,20],v=>v+' MHz')}</label><span>→</span><label>PLL Src: HOCO · Div ${sel('pllDiv',[1,2,3],v=>'/ '+v)}</label><label>Mul ${sel('pllMul',Array.from({length:21},(_,i)=>i+10),v=>'x '+v+'.0')}</label><span>→</span><strong>PLL ${+pll.toFixed(3)} MHz</strong><span class="form-hint">(입력 ${+(c.hocoMHz/c.pllDiv).toFixed(3)} MHz: 8~24, 출력 120~200 MHz)</span></div>
<table class="ra-clock-table"><thead><tr><th>클록</th><th>분주</th><th>주파수</th><th>한계</th></tr></thead><tbody>${rows}</tbody></table><p class="form-hint">Clock Src: PLL. 메인 크리스털(24 MHz)은 FPB-RA6E1에 실장되어 있지 않아 HOCO를 씁니다. PCLKA는 SCI, PCLKB는 AGT, PCLKC는 ADC, PCLKD는 GPT의 기준 클록입니다. 적용하면 bsp_clock_cfg.h가 바뀌고, 에뮬레이터는 FSP가 설정한 레지스터대로 동작합니다.</p>`
   +(()=>{const rtc=this.draft.peripherals?.RTC?.enabled?{...RA_RTC_DEFAULTS,...this.draft.peripherals.RTC}:null,sub=rtc?.clockSource==='SUBCLOCK';
    return `<table class="ra-clock-table" data-ra-low-clocks><thead><tr><th>저속 클록</th><th>주파수</th><th>쓰임</th></tr></thead><tbody><tr><th>LOCO</th><td>32.768 kHz</td><td>${rtc&&!sub?'RTC 카운트 소스 · ':''}AGT LOCO 카운트 소스</td></tr><tr><th>SOSC (Sub-Clock)</th><td>32.768 kHz</td><td>${sub?'RTC 카운트 소스 · Populated (BSP_CLOCK_CFG_SUBCLOCK_POPULATED 1)':'Not Populated'}</td></tr></tbody></table><p class="form-hint">${esc(SUBCLOCK_NOTE)} RTC의 카운트 소스는 Stacks의 g_rtc0에서 고릅니다.</p>`;})();
 },
 renderSummary(){
  const fam=raFamily(this.draft.family),c={...fam.clock,...(this.draft.clock||{})},pll=c.hocoMHz/c.pllDiv*c.pllMul,pins=this.draft.pins,per=this.draft.peripherals||{};
  const stacks=['g_ioport (r_ioport)',...Object.entries(pins).filter(([,p])=>p.function==='IRQ').map(([q])=>`g_external_irq${RA_IRQ_PINS[q]} (r_icu)`),...Object.entries(per).filter(([,p])=>p.enabled).map(([id,p])=>{const n=id.replace(/\D/g,'');return STACK_NAMES[id]?`${STACK_NAMES[id][0]} (${STACK_NAMES[id][1].match(/\((.+)\)/)[1]})`:isTransfer(id)?`g_transfer${n} (r_${p.driver==='DMAC'?'dmac':'dtc'})`:id.startsWith('SCI')?(p.mode==='SPI'?`g_sci_spi${n} (r_sci_spi)`:`g_uart${n} (r_sci_uart)`):id.startsWith('SPI')?`g_spi${n} (r_spi)`:id.startsWith('GPT')?`g_timer${n} (r_gpt)`:id.startsWith('AGT')?`g_agt${n} (r_agt)`:id.startsWith('IIC')?(p.mode==='SLAVE'?`g_i2c_slave${n} (r_iic_slave)`:`g_i2c_master${n} (r_iic_master)`):'g_adc0 (r_adc)';})];
  const row=(k,v)=>`<tr><th>${k}</th><td>${esc(String(v))}</td></tr>`;
  $('ra-summary').innerHTML=`<table class="ra-clock-table ra-summary-table"><tbody>${row('Board','FPB-RA6E1')}${row('Device',fam.part)}${row('Core','CM33')}${row('Package','LQFP100')}${row('Toolchain','GNU ARM Embedded (arm-none-eabi-gcc)')}${row('FSP','앱에 설치된 FSP (ra/fsp/inc/fsp_version.h)')}${row('Project Type','Flat (Non-TrustZone) Project')}${row('RTOS','No RTOS (Bare Metal)')}${row('Clock',`HOCO ${c.hocoMHz} MHz → PLL ${+pll.toFixed(3)} MHz → ICLK ${+(pll/c.iclkDiv).toFixed(3)} MHz`)}${row('Pins',`${Object.keys(pins).length}개 설정`)}${row('Stacks',stacks.join(', '))}</tbody></table><p class="form-hint">문서: FSP User's Manual (renesas.github.io/fsp) · RA6E1 Group User's Manual: Hardware (R01UH0930) · FPB-RA6E1 v1 User's Manual (R20UT4960). 앱은 바깥 링크를 열지 않으니 브라우저에서 찾아 여세요. 설정은 BSP · Clocks · Pins · Stacks 탭에서 바꿉니다.</p>`;
 },
 renderBsp(){
  const b={...RA_BSP_DEFAULTS,...(this.draft.bsp||{})},hex=v=>Number.isInteger(v)?'0x'+v.toString(16).toUpperCase():'';
  const fixed=[['MCU Vcc (mV)','3300'],['Parameter checking','Enabled'],['Assert Failures','Return FSP_ERR_ASSERTION'],['Error Log','No Error Log'],['PFS Protect','Enabled'],['C Runtime Initialization','Enabled'],['Main Oscillator Populated','Not Populated (FPB-RA6E1)'],['RTOS','No RTOS']];
  $('ra-bsp').innerHTML=`<table class="ra-clock-table"><thead><tr><th>Property</th><th>Value</th></tr></thead><tbody><tr><th>Main stack size (bytes)</th><td><input data-ra-bsp="stackBytes" value="${hex(b.stackBytes)}" spellcheck="false"></td></tr><tr><th>Heap size (bytes)</th><td><input data-ra-bsp="heapBytes" value="${hex(b.heapBytes)}" spellcheck="false"></td></tr>${fixed.map(([k,v])=>`<tr><th>${k}</th><td>${v}</td></tr>`).join('')}</tbody></table><p class="form-hint">Main stack size와 Heap size는 ra_cfg/fsp_cfg/bsp/bsp_cfg.h의 BSP_CFG_STACK_MAIN_BYTES · BSP_CFG_HEAP_BYTES가 됩니다(8의 배수). printf·malloc을 쓰면 Heap이 필요합니다. 나머지 항목은 앱이 고정해 둔 값입니다.</p>`;
 },
 bspChange(el){
  const k=el.dataset.raBsp;if(!k)return;const v=el.value.trim();
  this.draft.bsp={...RA_BSP_DEFAULTS,...(this.draft.bsp||{}),[k]:/^(0x[0-9a-f]+|\d+)$/i.test(v)?Number(v):NaN};this.validate();
 },
};
