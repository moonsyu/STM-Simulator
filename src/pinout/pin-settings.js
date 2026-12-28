// Methods of PinoutPanel: the signal menu of a pin and the settings of the selected pin.
import {MODES,pinFunctions,irqForPin} from '../mcu-config.js';
import {serialFunction,assignSerialPin,setSerialEnabled} from '../serial-config.js';
import {familyProfile,routesOf} from '../mcu-family.js';
import {$,esc} from '../common.js';
import {speedsOf,SPEED_NAMES,defaultSpeed,gpioMode,hasSpeed,signalName} from '../gpio-config.js';
import {PULL_NAMES,EDGE_NAMES,MODE_NAMES,RESET_PIN,sysSignal,alignSerialRemap} from './fields.js';

export const pinSettings={
  // A pin's new function (CubeMX pin menu): serial pins bring their peripheral and partner pins, a peripheral signal
  // turns its peripheral on, EXTI starts with CubeMX's rising edge.
  choose(pin,fn){
    this.sync();const before=structuredClone(this.draft),fam=familyProfile(this.draft.family),old=this.draft.pins[pin]||RESET_PIN;this.pin=pin;
    const next={...old,function:fn};if(fn!==old.function){delete next.speed;delete next.outputType;if(fn==='GPIO_EXTI')next.edge='RISING';}
    this.draft.pins[pin]=next;const id=serialFunction(fn);
    try{
      if(id){assignSerialPin(this.draft,id,fn.endsWith('_TX')?'TX':'RX',pin,fam.serial);alignSerialRemap(this.draft,id,pin);this.draft=setSerialEnabled(this.draft,id,true,fam.serial,fam.remaps?.[id]);}
      // A CK pin means synchronous mode: the USART is turned on with its TX/RX (the CK's remap group on F1).
      else if(/^USART\d_CK$/.test(fn)){const usart=fn.slice(0,-3);this.draft.peripherals[usart]={...this.draft.peripherals[usart],enabled:true,mode:'synchronous'};alignSerialRemap(this.draft,usart,pin);this.draft=setSerialEnabled(this.draft,usart,true,fam.serial,fam.remaps?.[usart]);}
      // Choosing a peripheral signal for a pin turns that peripheral on, as the serial pins already do.
      else{const owner=fn.split('_')[0];if(!MODES.includes(fn)&&routesOf(this.draft.family)[owner]&&!this.draft.peripherals[owner]?.enabled)this.draft.peripherals[owner]={...this.draft.peripherals[owner],enabled:true};}
      this.render();
    }catch(e){this.draft=before;this.render();$('pinout-errors').textContent=e.message;}
  },
  openMenu(pin){
    const menu=$('pin-menu'),tile=$('pinout-pins').querySelector(`[data-config-pin="${pin}"]`),current=this.draft.pins[pin]?.function??'Reset',sys=sysSignal(this.draft,pin);
    // CubeMX order: Reset_State, the peripheral signals (A→Z), then GPIO_Input / Output / Analog / EXTIn.
    const all=pinFunctions(pin,this.draft.family),gpio=['GPIO_Input','GPIO_Output','Analog','GPIO_EXTI'];
    const options=[...(current==='Reserved'?['Reserved']:[]),'Reset',...all.filter(fn=>!MODES.includes(fn)).sort(),...gpio.filter(fn=>all.includes(fn))];
    // A Serial Wire pin keeps its SYS signal (CubeMX shows it in green and locked).
    if(sys)menu.innerHTML=`<div class="pin-menu-title">${pin}</div><button type="button" role="menuitemradio" aria-checked="true" class="current" data-sys-signal>${sys}</button><p class="pin-menu-note">System Core › SYS · Debug: Serial Wire 핀이라 바꿀 수 없습니다.</p>`;
    else menu.innerHTML=`<div class="pin-menu-title">${pin}</div>`+options.map(fn=>`<button type="button" role="menuitemradio" aria-checked="${fn===current}" data-pin-signal="${fn}" class="${fn===current?'current':''}">${esc(signalName(fn,pin))}</button>`).join('');
    menu.querySelectorAll('[data-pin-signal]').forEach(b=>b.onclick=()=>{this.closeMenu();this.choose(pin,b.dataset.pinSignal);});menu.querySelector('[data-sys-signal]')?.addEventListener('click',()=>this.closeMenu(true));
    menu.hidden=false;menu.dataset.pin=pin;
    const r=tile?.getBoundingClientRect(),h=menu.offsetHeight,w=menu.offsetWidth;
    if(r){menu.style.left=Math.max(4,Math.min(innerWidth-w-4,r.left))+'px';menu.style.top=(r.bottom+h+4<innerHeight?r.bottom+2:Math.max(4,r.top-h-2))+'px';}
    (menu.querySelector('.current')||menu.querySelector('button'))?.focus();
  },
  closeMenu(focusTile=false){const menu=$('pin-menu');if(menu.hidden)return;const pin=menu.dataset.pin;menu.hidden=true;if(focusTile)$('pinout-pins').querySelector(`[data-config-pin="${pin}"]`)?.focus();},
  // The settings of the selected pin.
  renderPin(config){
    const p=config.pins[this.pin]||RESET_PIN,f1=familyProfile(config.family).pinMux==='remap';
    // CubeMX GPIO configuration of the selected pin: only the fields its mode has.
    const mode=p.function==='Reset'||p.function==='Reserved'?null:gpioMode(p,config,f1),select=(id,label,options,value)=>`<label>${label}<select id="${id}">${Object.entries(options).map(([v,name])=>`<option value="${v}" ${String(value)===v?'selected':''}>${esc(name)}</option>`).join('')}</select></label>`;
    const speed=p.speed??defaultSpeed(p.function,f1),exti=p.function==='GPIO_EXTI'?irqForPin(this.pin):null;
    const sys=sysSignal(config,this.pin);
    // Serial Wire pins: nothing to set (sync() leaves them alone).
    $('pinout-properties').dataset.pin=sys?'':this.pin;
    if(sys)$('pinout-properties').innerHTML=`<h3>${this.pin} Configuration</h3><label>신호<input value="${sys}" readonly></label><p>System Core › SYS의 Debug: Serial Wire가 쓰는 핀입니다(ST-LINK ${this.pin==='PA13'?'SWDIO':'SWCLK'}). 다른 기능으로 바꾸면 보드 쓰기와 디버깅이 끊기므로 바꿀 수 없습니다.</p>`;
    else $('pinout-properties').innerHTML=`<h3>${this.pin} Configuration</h3><label>신호<select id="pin-function">${pinFunctions(this.pin,config.family).filter(v=>v!=='Reserved'||p.function==='Reserved').map(v=>`<option value="${v}" ${p.function===v?'selected':''}>${esc(signalName(v,this.pin))}</option>`).join('')}</select></label>`
      +(p.function==='GPIO_Output'?select('pin-level','GPIO output level',{0:'Low',1:'High'},p.initial):'')
      +(p.function==='GPIO_Output'?select('pin-otype','GPIO mode',{PP:MODE_NAMES.OUTPUT_PP,OD:MODE_NAMES.OUTPUT_OD},p.outputType??'PP'):exti?select('pin-edge','GPIO mode',EDGE_NAMES,p.edge):mode?`<label>GPIO mode<input value="${MODE_NAMES[mode]}" readonly></label>`:'')
      +(mode&&mode!=='ANALOG'?select('pin-pull','GPIO Pull-up/Pull-down',PULL_NAMES,p.pull):'')
      +(mode&&hasSpeed(mode)?select('pin-speed','Maximum output speed',Object.fromEntries(speedsOf(f1).map(s=>[s,SPEED_NAMES[s]])),speed):'')
      +(p.function==='Reserved'?'':`<label>User Label<input id="pin-label" maxlength="40" value="${esc(p.label)}" placeholder="예: LD2"></label>`)
      +(exti?`<div class="card-nvic"><strong>NVIC</strong>${this.irqRow(config,exti,{card:true})}</div>`:'')
      +(mode?'':'<p>핀을 눌러 나오는 목록이나 위의 신호에서 용도를 고르세요.</p>');
    for(const id of ['pin-pull','pin-edge','pin-level','pin-speed','pin-otype'])if($(id))$(id).onchange=()=>{this.sync();this.render();};
    if($('pin-function'))$('pin-function').onchange=()=>this.choose(this.pin,$('pin-function').value);
    if(exti)this.bindIrqRows($('pinout-properties'),{card:true});
  },
};
