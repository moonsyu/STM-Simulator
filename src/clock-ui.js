// Pinout & Configuration › Clock: CubeMX's Clock Configuration as a table — sources, PLL, AHB/APB and ADC dividers,
// the frequencies they give and CubeMX's limits. Off, the project keeps the single APB1 timer clock (HSI only).
import {AHB_DIVIDERS,APB_DIVIDERS,ADC_PRESCALERS,PLLP_VALUES,LIMITS,isF1Clock,clockFrequencies,clockTreeProblems,adcClockProblem,flashLatency,needsOverDrive,treeFromTimerHz,solveClockTree} from './clock-tree.js';
import {familyProfile} from './mcu-family.js';

const mhz=hz=>hz==null?'—':`${Number((hz/1e6).toFixed(3))} MHz`;
const esc=s=>String(s).replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'})[c]);
// Ready-made trees: CubeMX's NUCLEO board defaults (HSI PLL) and the fastest clock from the ST-LINK 8 MHz (HSE BYPASS).
export const CLOCK_PRESETS={
 STM32F446RE:[{id:'board',label:'NUCLEO 보드 기본 · HSI PLL 84 MHz',tree:{sysclkSource:'PLLCLK',pllSource:'HSI',pllM:16,pllN:336,pllP:4,pllQ:7,ahb:1,apb1:2,apb2:1,adcPrescaler:4}},
  {id:'max',label:'최대 · HSE 8 MHz PLL 180 MHz',tree:{sysclkSource:'PLLCLK',pllSource:'HSE',pllM:4,pllN:180,pllP:2,pllQ:2,ahb:1,apb1:4,apb2:2,adcPrescaler:4}}],
 STM32F103RB:[{id:'board',label:'NUCLEO 보드 기본 · HSI/2 PLL 64 MHz',tree:{sysclkSource:'PLLCLK',pllSource:'HSI',hsePrediv:1,pllMul:16,ahb:1,apb1:2,apb2:1,adcPrescaler:6}},
  {id:'max',label:'최대 · HSE 8 MHz PLL 72 MHz',tree:{sysclkSource:'PLLCLK',pllSource:'HSE',hsePrediv:1,pllMul:9,ahb:1,apb1:2,apb2:1,adcPrescaler:6}}]
};

// The frequencies a wanted value can be written for (feature 64), and how a changed setting is named in the note.
const TARGET_NAMES={pll:'PLLCLK',sysclk:'SYSCLK',hclk:'HCLK',pclk1:'PCLK1',tim1:'APB1 타이머',pclk2:'PCLK2',tim2:'APB2 타이머',adc:'ADC'};
const FIELD_TEXT={sysclkSource:v=>`System Clock Mux ${v}`,pllSource:v=>`PLL Source ${v}`,hsePrediv:v=>`HSE Prediv /${v}`,pllMul:v=>`PLLMul ×${v}`,pllM:v=>`PLLM /${v}`,pllN:v=>`PLLN ×${v}`,pllP:v=>`PLLP /${v}`,
 ahb:v=>`AHB /${v}`,apb1:v=>`APB1 /${v}`,apb2:v=>`APB2 /${v}`,adcPrescaler:v=>`ADC Prescaler /${v}`};
// What the last "반영" did, shown once by the panel that is drawn after it.
let solveNote='';

const select=(field,value,options,label)=>`<label>${label}<select data-clock-field="${field}">${options.map(([v,text])=>`<option value="${v}"${String(v)===String(value)?' selected':''}>${esc(text)}</option>`).join('')}</select></label>`;
const number=(field,value,[lo,hi],label)=>`<label>${label}<input type="number" data-clock-field="${field}" min="${lo}" max="${hi}" step="1" value="${value}" aria-label="${label}"></label>`;

/** The Clock panel for the draft MCU settings; `changed()` is called after every edit. */
export function renderClockPanel(root,config,changed){
 const family=config.family,f1=isF1Clock(family),t=config.clock,fam=familyProfile(family);
 const head=`<p class="pinout-hint">CubeMX Clock Configuration과 같습니다. HSE는 NUCLEO의 ST-LINK MCO 8 MHz(BYPASS)입니다. 끄면 APB1 타이머 입력 클록 하나(HSI)만 정합니다.</p>
  <label class="clock-toggle"><input type="checkbox" id="clock-tree-on"${t?' checked':''}> 클록 트리 사용</label>`;
 if(!t){root.innerHTML=head+`<p class="pinout-hint">지금: APB1 타이머 클록 ${mhz(config.timerClockHz)} (${esc(fam.clock.label)}).</p>`;bind(root,config,changed);return;}
 const q=clockFrequencies(family,t),L=LIMITS[family],problems=[...clockTreeProblems(family,t),...(config.peripherals.ADC1?.enabled&&adcClockProblem(family,t)?[adcClockProblem(family,t)]:[])];
 const src=[['HSI',`HSI ${mhz(q.hsi)}`],['HSE','HSE 8 MHz (BYPASS)'],['PLLCLK','PLLCLK']];
 const pll=f1?[select('pllSource',t.pllSource,[['HSI','HSI / 2'],['HSE','HSE']],'PLL Source Mux'),select('hsePrediv',t.hsePrediv,[[1,'/1'],[2,'/2']],'HSE Prediv'),select('pllMul',t.pllMul,Array.from({length:15},(_,i)=>[i+2,'× '+(i+2)]),'PLLMul')]
  :[select('pllSource',t.pllSource,[['HSI','HSI'],['HSE','HSE']],'PLL Source Mux'),number('pllM',t.pllM,L.pllM,'PLLM (/M)'),number('pllN',t.pllN,L.pllN,'PLLN (×N)'),select('pllP',t.pllP,PLLP_VALUES.map(v=>[v,'/'+v]),'PLLP (/P)'),number('pllQ',t.pllQ,L.pllQ,'PLLQ (/Q)')];
 const div=(field,list,label)=>select(field,t[field],list.map(v=>[v,'/'+v]),label);
 // A row of the table: the frequency, its limit, and (with `target`) a box for the value the user wants instead (a
 // text box: the dialog asks every number box for a number when it is applied, and these are empty most of the time).
 const row=(name,hz,max,target)=>`<tr${max&&hz>max?' class="clock-over"':''}><th>${name}</th><td>${mhz(hz)}</td><td>${max?'최대 '+mhz(max):''}</td><td>${target?`<input type="text" inputmode="decimal" class="clock-target" data-clock-target="${target}" placeholder="${Number((hz/1e6).toFixed(3))}" aria-label="${name} 원하는 값 (MHz)">`:''}</td></tr>`;
 root.innerHTML=head+`<div class="clock-presets">${CLOCK_PRESETS[family].map(p=>`<button type="button" data-clock-preset="${p.id}">${esc(p.label)}</button>`).join('')}</div>
  <fieldset class="clock-group"><legend>원본</legend>${select('sysclkSource',t.sysclkSource,src,'System Clock Mux')}</fieldset>
  <fieldset class="clock-group"><legend>PLL</legend>${pll.join('')}</fieldset>
  <fieldset class="clock-group"><legend>분주</legend>${div('ahb',AHB_DIVIDERS,'AHB Prescaler')}${div('apb1',APB_DIVIDERS,'APB1 Prescaler')}${div('apb2',APB_DIVIDERS,'APB2 Prescaler')}${div('adcPrescaler',ADC_PRESCALERS,'ADC Prescaler (PCLK2)')}</fieldset>
  <table class="clock-table" aria-label="클록 주파수"><tbody>
   ${f1?'':row('VCO 입력',q.vcoIn)+row('VCO 출력',q.vco)}${row('PLLCLK',q.pll,t.sysclkSource==='PLLCLK'?L.pll[1]:0,'pll')}
   ${row('SYSCLK',q.sysclk,L.sysclk,'sysclk')}${row('HCLK (AHB)',q.hclk,L.hclk,'hclk')}${row('APB1 (PCLK1)',q.pclk1,L.pclk1,'pclk1')}${row('APB1 타이머',q.tim1,0,'tim1')}${row('APB2 (PCLK2)',q.pclk2,L.pclk2,'pclk2')}${row('APB2 타이머',q.tim2,0,'tim2')}${row('ADC',q.adc,L.adc,'adc')}
   <tr><th>Flash latency</th><td>${flashLatency(family,q.hclk)} WS</td><td>${needsOverDrive(family,q.hclk)?'Over-drive 켬':''}</td><td></td></tr>
  </tbody></table>
  <p id="clock-target-reasons" class="clock-problems" role="status"></p>
  <div class="clock-solve"><button type="button" id="clock-solve">반영</button><span class="pinout-hint">표의 오른쪽 칸에 원하는 값(MHz)을 적고 반영을 누르면, 그 값이 되도록 위 설정을 맞춥니다.</span></div>
  <p id="clock-solve-status" class="clock-solve-status" role="status">${esc(solveNote)}</p>
  <p id="clock-problems" class="clock-problems" role="status">${problems.map(esc).join('<br>')}</p>`;
 solveNote='';
 bind(root,config,changed);
}
// The wanted values as they stand in the boxes, judged: the boxes whose value cannot be made are struck through in
// red, and the reasons (with the nearest value that can be made) are written right under the table. Answers what
// "반영" needs: the tree that was found, or null when there is nothing to apply.
function judge(root,config){
 const reasons=root.querySelector('#clock-target-reasons'),boxes=[...root.querySelectorAll('[data-clock-target]')],targets={},lines=[],bad=new Set();
 for(const el of boxes){
  if(el.value.trim()==='')continue;
  const hz=Number(el.value)*1e6;
  if(!Number.isFinite(hz)||hz<=0){bad.add(el.dataset.clockTarget);lines.push(`${TARGET_NAMES[el.dataset.clockTarget]}: 0보다 큰 값(MHz)을 적으세요.`);continue;}
  targets[el.dataset.clockTarget]=hz;
 }
 let found=null;
 if(Object.keys(targets).length){
  try{found=solveClockTree(config.family,config.clock,targets,!!config.peripherals.ADC1?.enabled);for(const m of found.missed){bad.add(m.name);lines.push(m.text);}}
  catch(error){lines.push(error.message);}
 }
 for(const el of boxes)el.classList.toggle('clock-target-bad',bad.has(el.dataset.clockTarget));
 reasons.textContent=lines.join('\n');
 return {found,typed:boxes.some(el=>el.value.trim()!==''),ok:!lines.length};
}
// "반영": the rows with a wanted value are the targets; the tree that gives them replaces the draft's.
function solve(root,config,changed){
 const status=root.querySelector('#clock-solve-status'),{found,typed,ok}=judge(root,config);
 if(!typed){status.textContent='원하는 값을 적은 줄이 없습니다. 표의 오른쪽 칸에 MHz 값을 적으세요.';return;}
 if(!ok||!found){status.textContent='만들 수 없는 값이 있어 바꾸지 않았습니다. 표 아래의 설명을 보고 값을 고치세요.';return;}
 if(!found.changed.length){status.textContent='지금 설정이 이미 그 값입니다.';return;}
 config.clock=found.tree;
 solveNote=`반영했습니다: ${found.changed.map(field=>FIELD_TEXT[field](found.tree[field])).join(', ')}.`;
 changed();
}
function bind(root,config,changed){
 root.querySelector('#clock-tree-on').onchange=e=>{
  if(e.target.checked)config.clock=treeFromTimerHz(config.family,config.timerClockHz);
  else{const hz=Math.round(clockFrequencies(config.family,config.clock).tim1),fam=familyProfile(config.family);delete config.clock;config.timerClockHz=fam.clock.valid(hz)?hz:fam.clock.defaultHz;}
  changed();
 };
 const solveButton=root.querySelector('#clock-solve');if(solveButton)solveButton.onclick=()=>solve(root,config,changed);
 // Each value is judged as it is typed.
 root.querySelectorAll('[data-clock-target]').forEach(el=>el.oninput=()=>{judge(root,config);const status=root.querySelector('#clock-solve-status');if(status)status.textContent='';});
 root.querySelectorAll('[data-clock-preset]').forEach(b=>b.onclick=()=>{config.clock={...CLOCK_PRESETS[config.family].find(p=>p.id===b.dataset.clockPreset).tree};changed();});
 root.querySelectorAll('[data-clock-field]').forEach(el=>el.onchange=()=>{
  const f=el.dataset.clockField,v=['sysclkSource','pllSource'].includes(f)?el.value:Number(el.value);
  if(typeof v==='number'&&!Number.isInteger(v))return;config.clock={...config.clock,[f]:v};changed();
 });
}
