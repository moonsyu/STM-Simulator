// Pinout CAN card (CubeMX Connectivity › CAN: Mode and Parameter Settings › Bit Timings Parameters). The pins are the
// card's RX / TX lists; on the F103 the two move together (AFIO remap). The note under the numbers is the bit rate the
// settings give at the configuration's PCLK1.
import {CAN_MODES,CAN_TIMING,canTiming,canRateText} from './can-config.js';
import {familyProfile} from './mcu-family.js';
import {esc} from './common.js';

const LABELS={prescaler:'Prescaler (for Time Quantum)',bs1:'Time Quanta in Bit Segment 1',bs2:'Time Quanta in Bit Segment 2',sjw:'ReSynchronization Jump Width'};
const blank=fn=>({function:fn,pull:'NOPULL',edge:'FALLING',initial:0,label:''});
const pinOf=(config,fn)=>Object.keys(config.pins).find(pin=>config.pins[pin].function===fn);
const free=(config,pin,fn)=>{const other=config.pins[pin]?.function;return !other||other==='Reset'||other===fn;};

export function canFields(config,id,c){
  const routes=familyProfile(config.family).extra[id];
  const pins=['RX','TX'].map(role=>{
    const fn=`${id}_${role}`,current=pinOf(config,fn);
    return `<label>${role} 핀<select data-can-route="${id}" data-role="${role}" aria-label="${id} ${role} 핀"><option value="">선택…</option>${routes[role].map(pin=>{const busy=!free(config,pin,fn);return `<option value="${pin}" ${pin===current?'selected':''} ${busy?'disabled':''}>${pin}${busy?' · '+esc(config.pins[pin].function)+' 사용 중':''}</option>`;}).join('')}</select></label>`;
  }).join('');
  const mode=`<label>Operating Mode<select data-can="${id}" data-key="mode" aria-label="${id} Operating Mode">${Object.entries(CAN_MODES).map(([key,label])=>`<option value="${key}" ${(c.mode??'NORMAL')===key?'selected':''}>${label}</option>`).join('')}</select></label>`;
  const timing=CAN_TIMING.map(t=>`<label>${LABELS[t.key]}<input type="number" data-can="${id}" data-key="${t.key}" aria-label="${id} ${LABELS[t.key]}" min="${t.min}" max="${t.max}" step="1" value="${esc(String(c[t.key]??t.default))}"></label>`).join('');
  let note='';
  try{const q=canTiming(config,id);note=Number.isFinite(q.bitRate)?`비트 속도 ${canRateText(q.bitRate)} · 1비트 = ${q.quanta} tq · 샘플 위치 ${Math.round(q.samplePoint*10)/10} % · PCLK1 ${Math.round(q.pclk1/1e4)/100} MHz`:'';}catch{/* a number that is not one yet: the errors below say so */}
  const modeNote=(c.mode??'NORMAL').includes('LOOPBACK')?'Loopback: 보낸 프레임을 자신이 받습니다(트랜시버 없이도 동작).':'Normal: 버스의 다른 노드가 ACK를 줘야 전송이 끝납니다 — CAN 트랜시버를 연결하세요.';
  return pins+mode+timing+`<small class="serial-mode-note" data-can-note="${id}">${note}${note?' · ':''}${modeNote}</small>`;
}

/** Binds the CAN cards; `before` syncs the open pin panel, `after` redraws the Pinout. */
export function bindCan(root,config,before,after){
  const fam=familyProfile(config.family);
  const release=id=>{for(const [pin,p]of Object.entries(config.pins))if(p.function.startsWith(id+'_'))config.pins[pin]={...p,function:'Reset',label:''};};
  // The pins of one remap option together (the F103), or one pin (the F446 picks RX and TX apart).
  const assign=(id,role,pin)=>{
    const fn=`${id}_${role}`,old=pinOf(config,fn);if(old)config.pins[old]={...config.pins[old],function:'Reset',label:''};
    if(!pin)return;
    config.pins[pin]=blank(fn);
    const group=fam.remaps?.[id]?.find(o=>o.pins[role]===pin);
    if(group)for(const [other,otherPin]of Object.entries(group.pins)){
      const otherFn=`${id}_${other}`;if(other===role||!free(config,otherPin,otherFn))continue;
      const was=pinOf(config,otherFn);if(was&&was!==otherPin)config.pins[was]={...config.pins[was],function:'Reset',label:''};
      config.pins[otherPin]=blank(otherFn);
    }
  };
  root.querySelectorAll('[data-can-route]').forEach(el=>el.onchange=()=>{before();assign(el.dataset.canRoute,el.dataset.role,el.value);after();});
  root.querySelectorAll('[data-can]').forEach(el=>el.onchange=()=>{before();const c=config.peripherals[el.dataset.can]??={enabled:true},k=el.dataset.key;
    c[k]=k==='mode'?el.value:el.value.trim()===''?NaN:Number(el.value);after();});
  // Turning an instance on takes the first pins that are free; turning it off gives its pins back.
  for(const id of Object.keys(fam.extra))root.querySelector(`[data-peripheral="${id}"]`)?.addEventListener('change',e=>{
    if(!fam.extra[id].RX||!/^CAN\d$/.test(id))return;
    if(!e.target.checked){release(id);after();return;}
    const options=fam.remaps?.[id]?.map(o=>o.pins)??fam.extra[id].RX.map((rx,i)=>({RX:rx,TX:fam.extra[id].TX[i]}));
    const pick=options.find(o=>free(config,o.RX,id+'_RX')&&free(config,o.TX,id+'_TX'));
    if(pick&&!pinOf(config,id+'_RX')&&!pinOf(config,id+'_TX')){config.pins[pick.RX]=blank(id+'_RX');config.pins[pick.TX]=blank(id+'_TX');}
    after();
  });
}
