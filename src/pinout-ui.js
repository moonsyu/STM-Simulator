import {defaultMcu,validateMcu,configProblems,generateHal} from './mcu-config.js';
import {expandC} from './c-format.js';
import {regenerateMain} from './c-source-edit.js';
import {generationPlan,generatorTexts} from './project-overrides.js';
import {isSerial} from './serial-config.js';
import {familyProfile} from './mcu-family.js';
import {renderClockPanel} from './clock-ui.js';
import {projectBoard} from './boards.js';
import {$,esc} from './common.js';
import {tickPriority,priorityLimits} from './nvic-config.js';
import {defaultSpeed,signalName} from './gpio-config.js';
import {RESET_PIN,sysSignal,numberInput,numberText} from './pinout/fields.js';
import {pinSettings} from './pinout/pin-settings.js';
import {nvicDma} from './pinout/nvic-dma.js';
import {peripheralCards} from './pinout/peripheral-cards.js';

// What the project's current settings generate: sections still equal to it were never edited.
const previousDefault=mcu=>{try{return expandC(generateHal(mcu));}catch{return '';}};

export class PinoutPanel {
  constructor({getProject,apply,isRunning,onError}){
    Object.assign(this,{getProject,apply,isRunning,onError});this.pin='PA5';
    $('pinout-open').onclick=()=>this.open();$('pinout-close').onclick=()=>$('pinout-dialog').close();
    // NVIC, numeric fields and pin properties re-render nothing: refresh the problem list (this bubbling listener runs after their own onchange).
    $('pinout-dialog').addEventListener('change',e=>{if(!e.target.matches('[data-irq],[data-priority],[data-sub],[data-peripheral-value],#timer-clock,#pin-label,#pin-pull,#pin-edge,#pin-level,#pin-speed,#pin-otype'))return;
      if(e.target.matches('#pin-label,#pin-pull,#pin-edge,#pin-level,#pin-speed,#pin-otype'))this.sync();try{$('pinout-errors').textContent=configProblems(this.draft).join('\n');}catch{}});
    // Right column: pin settings or the NVIC table (CubeMX System Core > NVIC).
    $('pinout-dialog').querySelectorAll('[data-side-tab]').forEach(b=>b.onclick=()=>this.showSide(b.dataset.sideTab));
    $('nvic-show').onchange=()=>this.renderNvic();$('nvic-search').oninput=()=>this.renderNvic();
    // A new group narrows the ranges: priorities above them (the time base's 15 too) become the new maximum.
    $('nvic-group').onchange=()=>{const d=this.draft;d.nvicGroup=Number($('nvic-group').value);const lim=priorityLimits(d.nvicGroup);
      for(const n of Object.values(d.nvic)){n.priority=Math.min(n.priority,lim.preempt);if(n.sub!==undefined){n.sub=Math.min(n.sub,lim.sub);if(!n.sub)delete n.sub;}}
      if(tickPriority(d)>lim.preempt)d.tickPriority=lim.preempt;this.render();};
    // The pin click menu (CubeMX): Esc or a click elsewhere closes it, not the dialog.
    $('pin-menu').addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();this.closeMenu(true);}
      if(['ArrowDown','ArrowUp'].includes(e.key)){e.preventDefault();const items=[...$('pin-menu').querySelectorAll('button')],i=items.indexOf(document.activeElement);items[(i+(e.key==='ArrowDown'?1:-1)+items.length)%items.length]?.focus();}});
    $('pinout-dialog').addEventListener('pointerdown',e=>{if(!$('pin-menu').hidden&&!e.target.closest('#pin-menu,[data-config-pin]'))this.closeMenu();});
    $('pinout-dialog').addEventListener('cancel',e=>{if(!$('pin-menu').hidden){e.preventDefault();this.closeMenu(true);}});
    $('pinout-dialog').addEventListener('close',()=>this.closeMenu());
    $('pinout-couple').onchange=e=>{if(e.target.checked)this.draft.coupleFiles=true;else delete this.draft.coupleFiles;};
    $('pinout-apply').onclick=()=>this.commit(false);$('hal-generate').onclick=()=>{if(this.isRunning())return;this.sync();if(!this.getProject().code.trim()){this.commit(true);return;}$('hal-replace-dialog').showModal();};
    $('hal-replace-cancel').onclick=()=>$('hal-replace-dialog').close();$('hal-replace-confirm').onclick=()=>{$('hal-replace-dialog').close();this.commit(true);};
  }
  open(pin){if(this.isRunning())return;const project=this.getProject();
    // Renesas RA projects have their own Pins dialog (RA Smart Configurator style, ra-pinout-ui.js).
    if(project.firmware?.mode==='fsp'){this.ra?.open(pin);return;}
    this.draft=structuredClone(project.mcu||defaultMcu(projectBoard(project).mcuFamily));const fam=familyProfile(this.draft.family);if(fam.gpioPins.includes(pin))this.pin=pin;
    // A pin chosen on the other board (PH1 on F446RE, PB11 on F103RB) does not exist here.
    else if(!fam.gpioPins.includes(this.pin))this.pin=fam.gpioPins.includes('PA5')?'PA5':fam.gpioPins[0];
    $('pinout-dialog').querySelector('footer > span').textContent=`HAL GPIO · UART/USART ${Object.keys(fam.serial).length}개 · ${['I2C1','SPI1','ADC1'].filter(id=>fam.extra[id]).join(' · ').replace('I2C','I²C')} · TIM${Object.keys(fam.timers).map(t=>t.slice(3)).join('/')}`;
    this.side='pin';this.render();$('pinout-dialog').showModal();}
  // The fields shown for the selected pin; its function only changes through choose() (pin menu or the signal list).
  sync(){
    if(!$('pinout-properties').dataset.pin)return;const pin=$('pinout-properties').dataset.pin,old=this.draft.pins[pin]||RESET_PIN,f1=familyProfile(this.draft.family).pinMux==='remap';
    const next={function:old.function,pull:$('pin-pull')?.value??old.pull,edge:$('pin-edge')?.value??old.edge,initial:$('pin-level')?Number($('pin-level').value):old.initial,label:$('pin-label')?.value.trim()??old.label};
    const speed=$('pin-speed')?.value;if(speed&&(speed!==defaultSpeed(old.function,f1)||old.speed))next.speed=speed;
    const type=$('pin-otype')?.value;if(type==='OD'||type==='PP'&&old.outputType)next.outputType=type;
    this.draft.pins[pin]=next;
  }
  refreshProblems(){try{$('pinout-errors').textContent=configProblems(this.draft).join('\n');}catch(e){$('pinout-errors').textContent=e.message;}}
  showSide(side){this.side=side;for(const b of $('pinout-dialog').querySelectorAll('[data-side-tab]'))b.setAttribute('aria-selected',String(b.dataset.sideTab===side));$('pinout-pin-panel').hidden=side!=='pin';$('pinout-nvic-panel').hidden=side!=='nvic';$('pinout-clock-panel').hidden=side!=='clock';if(side==='nvic')this.renderNvic();if(side==='clock')this.renderClock();}
  // Clock Configuration: every edit re-checks the draft, so limits show while choosing.
  renderClock(){renderClockPanel($('pinout-clock-panel'),this.draft,()=>{try{const v=validateMcu(this.draft);this.draft.timerClockHz=v.timerClockHz;$('pinout-errors').textContent=configProblems(v).join('\n');}catch(e){$('pinout-errors').textContent=e.message;}this.syncTimerClock();this.renderClock();});}
  syncTimerClock(){const tree=!!this.draft.clock;$('timer-clock').value=numberText(this.draft.timerClockHz);$('timer-clock').disabled=tree;$('timer-clock-tree').hidden=!tree;}
  // Feature 45: what generating the code now does to the project — main.c and the regenerated files it has edited (it.c,
  // main.h, the per-peripheral pairs, hal_conf.h) keep their USER CODE sections; the user's lines outside them go.
  plan(){try{const mcu=validateMcu(this.draft),project=this.getProject(),previous=previousDefault(project.mcu),regen=regenerateMain(project.code,expandC(generateHal(mcu)),previous,(project.firmware?.files||[]).map(f=>f.text),generatorTexts(project.mcu,mcu));return {...generationPlan(project,mcu,{main:regen.code,previousMain:previous}),regen};}catch{return null;}}
  commit(generate){try{this.sync();for(const el of $('pinout-dialog').querySelectorAll('input[type="number"]'))if(!Number.isFinite(numberInput(el)))throw new Error(`${el.getAttribute('aria-label')||(el.id==='timer-clock'?'APB1 타이머 입력 클록':'숫자 설정')}: 숫자를 입력하세요.`);const mcu=validateMcu(this.draft),plan=generate?this.plan():null;if(generate&&!plan)generateHal(mcu);const regen=plan?.regen??null,code=regen?.code??null;this.apply({mcu,code,moved:regen?.moved??[],files:plan?.files});$('pinout-dialog').close();}catch(e){$('pinout-errors').textContent=e.message;this.onError(e.message);}}
  render(){
    $('pinout-couple').checked=!!this.draft.coupleFiles;
    const config=this.draft,fam=familyProfile(config.family);
    document.querySelector('.pinout-heading .eyebrow').textContent=`${fam.id} · LQFP64 · ${fam.core}`;$('timer-clock').title=`APB1 타이머 클록: ${fam.clock.label}`;$('timer-clock').min=fam.clock.minHz;$('timer-clock').max=fam.clock.maxHz;$('timer-clock-hint').textContent=`새 프로젝트: HSI ${fam.clock.defaultHz/1e6} MHz · PLL OFF · AHB/APB 분주 1 · 설정 범위 ${fam.clock.label}. 예제와 저장된 설정은 각 프로젝트 값을 사용합니다.`;
    $('pinout-pins').innerHTML=[...fam.gpioPins].sort((a,b)=>a.localeCompare(b,undefined,{numeric:true})).map(pin=>{const value=config.pins[pin],sys=sysSignal(config,pin);if(sys)return `<button class="pin-tile enabled sys ${pin===this.pin?'selected':''}" data-config-pin="${pin}" aria-haspopup="menu" title="${pin}: ${sys} (Serial Wire 디버그, 잠김)"><strong>${pin}</strong><small>${sys}</small></button>`;return `<button class="pin-tile ${pin===this.pin?'selected':''} ${value&&!['Reset','Reserved'].includes(value.function)?'enabled':''} ${value?.function==='Reserved'?'reserved':''}" data-config-pin="${pin}" aria-haspopup="menu" title="${pin}: 눌러서 신호 선택"><strong>${pin}</strong><small>${esc(value?.label||signalName(value?.function||'Reset',pin))}</small>${value?.label?`<small class="pin-signal">${esc(signalName(value.function,pin))}</small>`:''}</button>`;}).join('');
    // CubeMX: clicking a pin selects it and opens the list of its signals.
    $('pinout-pins').querySelectorAll('button').forEach(b=>b.onclick=()=>{const pin=b.dataset.configPin,again=!$('pin-menu').hidden&&$('pin-menu').dataset.pin===pin;this.sync();this.pin=pin;if(this.side!=='pin')this.showSide('pin');this.render();if(!again)this.openMenu(pin);});
    this.renderPin(config);this.renderPeripherals(config);this.bindPeripherals(config);
    this.renderNvic();this.showSide(this.side??'pin');
    this.syncTimerClock();$('timer-clock').onchange=()=>config.timerClockHz=numberInput($('timer-clock'));
    $('pinout-errors').textContent=configProblems(config).join('\n');
    $('pinout-summary').textContent=`${Object.values(config.pins).filter(p=>!['Reset','Reserved'].includes(p.function)).length}개 핀 활성 · ${[...new Set(Object.entries(config.peripherals).filter(([,p])=>p.enabled).map(([id])=>'HAL_'+(isSerial(id)?'UART':id.replace(/\d$/,''))))].join(' · ')||'HAL_GPIO'}`;
  }
}
Object.assign(PinoutPanel.prototype,pinSettings,nvicDma,peripheralCards);
