import {CatalogSingleWire} from './catalog-singlewire.js';
import {PinDuty,shownResult} from './pin-duty.js';
import {CatalogMotion} from './catalog-motion.js';
import {physicalToModel,physicalResult} from './catalog-model.js';
import {MotionDevices} from './device-motion.js';
import {PassiveBuzzers} from './passive-buzzer.js';
import {CircuitSimulation,digitalRead} from './engine.js';
import {Runtime} from './runtime.js';
import {compile} from './parser.js';
import {UltrasonicSignals} from './sensors.js';
import {LCDController,constructLCD,callLCD} from './lcd.js';
import {BusDevices} from './buses.js';
import {WaveRecorder} from './trace.js';
import {VariableRecorder} from './variable-graph.js';
import {watchExpression,readExpression,numericValue} from './debug-tools.js';
import {compileHal} from './hal-source.js';
import {halFiles} from './peripheral-files.js';
import {HalAdapter,halConstantsFor,coreClockHz} from './hal.js';
import {ButtonBounce} from './button-bounce.js';
import {FspAdapter,compileFsp,fspConstants} from './fsp-interp.js';
import {SignalRecorder,NoiseModel,signalsApi,validateNoise} from './signals.js';
import {WirelessHub,deliverToBuses} from './wireless.js';

const definedLabel=(project,label)=>[project.code||'',...(project.firmware?.files||[]).map(f=>f.text||'')].some(text=>new RegExp(`^[ \\t]*#[ \\t]*define[ \\t]+${label}_(?:Pin|GPIO_Port)\\b`,'m').test(text));
export class SimulationSession {
  constructor(project,{print=()=>{},trace=()=>{},uart=()=>{},warn,channels,debug,program,storage,hostTime}={}){
    // The PC time an RTC with the start time "PC 시각" starts from (an FSP project; tests give a fixed one).
    this.hostTime=hostTime??Date.now();
    const source=project;project=physicalToModel(project);
    this.signalRecorder=new SignalRecorder();this.noise=new NoiseModel(project.simulation?.noise);this.recordPins=new Set();this.warnings=[];this.onStorage=storage;
    this.duty=new PinDuty();
    this.signals=signalsApi(this.signalRecorder,this.noise,{now:()=>this.runtime.microTime,record:pins=>this.record(pins),onNoise:cfg=>{for(const p of new Set([source,project]))if(p.simulation)p.simulation.noise=cfg;else p.simulation={stepMs:this.stepMs,pwmWaveform:false,noise:cfg};}});
    const warnOut=warn??(message=>trace({micros:this.runtime?.microTime??0,protocol:'경고',message}));
    this.passiveBuzzers=new PassiveBuzzers();
    this.project=project;this.bounce=new ButtonBounce(project.simulation?.bounceMs??0);this.pressed={};this.result=null;this.time=0;this.integrated=-1;this.stepMs=project.simulation?.stepMs??1;this.circuit=new CircuitSimulation();this.motion=new MotionDevices();this.catalogMotion=new CatalogMotion();this.singleWire=new CatalogSingleWire();this.sensors=new UltrasonicSignals();this.lcds=new Map();this.wave=new WaveRecorder(channels);this.vars=new VariableRecorder(source.ide?.plots||[]);this.varExprs=new Map();this.serial=[];
    this.buses=new BusDevices(project,()=>this.result,trace);this.buses.signals=this.signalRecorder;this.buses.noise=this.noise;new WirelessHub(this);
    // An FSP project (FPB-RA6E1) runs its hal_entry.c with FspAdapter in place of the HAL (fsp-interp.js).
    this.fsp=project.firmware?.mode==='fsp';this.hal=project.firmware?.mode==='hal'||this.fsp?this.createHal():null;
    program??=this.fsp?compileFsp(project.code,project.firmware.files,project.mcu):this.hal?compileHal(project.code,halFiles(project),project.mcu?.family):compile(project.code);
    this.runtime=new Runtime(program,{
      debug,preciseTiming:project.components.some(p=>p.type==='catalog_singlewire'),
      // Pinout labels give CubeMX-style LABEL_Pin / LABEL_GPIO_Port names, as main.h does in an ARM build,
      // unless the sources (an imported CubeMX main.h) already #define them.
      constants:this.fsp?fspConstants(program):this.hal?{...halConstantsFor(project.mcu?.family),...(project.mcu?.timerClockHz?{SystemCoreClock:coreClockHz(project.mcu)}:{}),...Object.fromEntries(Object.entries(project.mcu?.pins||{}).filter(([,p])=>p.label&&!definedLabel(project,p.label)).flatMap(([pin,p])=>[[p.label+'_Pin',1<<Number(pin.slice(2))],[p.label+'_GPIO_Port','GPIO'+pin[1]]]))}:undefined,
      invoke:(name,args,runtime)=>this.hal?.invoke(name,args,runtime),poll:runtime=>this.hal?.poll(runtime),
      preempt:runtime=>this.hal?.preempt(runtime)??false,declareGlobals:runtime=>this.hal?.declareGlobals?.(runtime),register:(object,key,runtime)=>this.hal?.register?.(object,key,runtime)??null,memory:(address,type,runtime)=>this.hal?.memory?.(address,type,runtime)??null,
      warn:message=>{this.warnings.push(message);if(this.warnings.length>50)this.warnings.shift();warnOut(message);},reset:runtime=>{if(this.hal){const old=this.hal;this.hal=this.createHal();this.hal.inheritReset(old,runtime);if(this.hal.nvicModel)this.hal.nvicModel.tick.lost=Math.floor(runtime.microTime/1000);}},
      print,uart,pwmEnabled:project.simulation?.pwmWaveform??false,
      beforeChange:us=>this.advance(us),changed:us=>this.changed(us),advance:us=>this.advance(us),
      // Feature 57: plain writes of output pins are measured; a timer's averaged output is not.
      level:(pin,us,value)=>{if(value===null)this.duty.clear(pin,us);else this.duty.level(pin,us,value);},
      read:pin=>digitalRead(pin,this.result),voltage:pin=>this.result?.voltage('signal:'+pin),
      pulseIn:(pin,state,timeout,us)=>{this.changed(us);return this.sensors.pulseIn(project,this.result,pin,state,timeout,us);},
      construct:(name,args,runtime)=>constructLCD(args,runtime),deviceCall:(device,method,args,runtime)=>callLCD(device,method,args,runtime),
      call:(name,args,runtime)=>this.hal?.call(name,args,runtime)??this.buses.call(name,args,runtime),serialAvailable:()=>this.serial.length,serialRead:()=>this.serial.shift()??-1
    });
  }
  // A global (or an expression of globals: arr[2], s.x, a+b) as one number for the variable graph, read in the
  // global scope wherever the program is, as STM Studio reads RAM.
  readVariable(name){
    let expr=this.varExprs.get(name);if(expr===undefined){try{expr=watchExpression(name);}catch(error){expr=error;}this.varExprs.set(name,expr);}
    if(expr instanceof Error)throw expr;
    const value=numericValue(readExpression(this.runtime,expr,[this.runtime.globals]));
    if(value===null)throw new Error('숫자 하나로 읽을 수 없는 값입니다(배열·구조체는 [0]·.멤버로 고르세요).');
    return value;
  }
  wirelessRx(module,frames,baud){deliverToBuses(this,module,frames,baud);}
  createHal(){return this.fsp?new FspAdapter(this.project.mcu,this.buses,{session:this}):new HalAdapter(this.project.mcu,this.buses,{session:this});}
  // GPIO pins captured as 'gpio' signal channels (logic analyzer).
  record(pins=[]){for(const pin of pins){const id='GPIO.'+pin;this.recordPins.add(pin);this.signalRecorder.define(id,{label:pin,pins:[pin],protocol:'gpio'});}return [...this.recordPins];}
  recordSignals(micros,result){
    if(!result||result.fault)return;const level=id=>{const v=result.voltage(id);return v==null?null:v>1.65?1:0;};
    for(const pin of this.recordPins){const v=level('signal:'+pin);if(v!=null)this.signalRecorder.edge('GPIO.'+pin,micros,v);}
    for(const p of this.project.components)if(p.type==='catalog_singlewire'){const v=level(`part:${p.id}:p3`);if(v==null)continue;const id='1WIRE.'+p.id;if(!this.signalRecorder.has(id))this.signalRecorder.define(id,{label:'1-Wire '+(p.name||p.id),protocol:p.catalogVariant?.startsWith('ds18b20')?'onewire':'gpio'});this.signalRecorder.edge(id,micros,v);}
  }
  get camera(){return this.hal?.camera?.api;}
  get storage(){return this.hal?.storage?.api;}
  // An FSP project's data flash after this run (RaDataFlash; the app saves it into the project when the run ends).
  get dataFlash(){return this.fsp?this.hal.dataFlash:null;}
  /** What the device sent the PC over the USB virtual COM port (byte codes, the serial monitor's output; feature 41). */
  get usbOutput(){return this.fsp?this.hal.usbOutput():[];}
  /** The frames the board sent the virtual CAN node, one line each (the serial monitor's output; feature 40). */
  get canOutput(){return this.hal?.canOutput?.()??[];}
  // The CAN bus of an STM32 board and the controllers that hear it now, for the other boards (stm32-boards.js).
  get canWires(){return this.hal?.can?.wires??null;}
  canControllers(){return this.hal?.can?.controllers?.()??[];}
  enrich(micros){
    this.hal?.catalog?.update(this.project,this.result,micros);
    this.singleWire.update(this.project,this.result,micros,this.runtime);
    this.passiveBuzzers.update(this.project,this.result,micros);
    if(!this.result||this.result.fault)return;
    this.sensors.update(this.project,this.result,micros);
    for(const p of this.project.components.filter(p=>p.type==='lcd')){if(!this.lcds.has(p.id))this.lcds.set(p.id,new LCDController());const lcd=this.lcds.get(p.id).update(p,this.result,micros);this.result.parts[p.id]={...this.result.parts[p.id],lcd};}
    this.motion.update(this.project,this.result,micros,this.runtime,us=>this.changed(us));this.hal?.timerModel?.observe(this.runtime,micros);this.buses.update(this.result);this.catalogMotion.update(this.project,this.result,micros,this.runtime);this.wave.record(micros,this.result);this.vars.record(micros,name=>this.readVariable(name));this.recordSignals(micros,this.result);this.hal?.update?.(this.result,micros);this.wireless.advance(micros,this.result,this);
    // Parts another STM32 board drives show that board's device state.
    for(const d of this.circuit.drivers)d.decorate?.(this.result);
  }
  advance(micros){
    const target=micros/1000;if(target<this.integrated)return;
    if(this.integrated<0){this.result=this.circuit.solve(this.project,this.runtime.gpio,this.pressed,0,this.sensors.echoHigh(0),this.motion.signals);this.integrated=0;this.enrich(0);}
    let count=0;
    while(target-this.integrated>1e-8){if(++count>20000)throw new Error('회로 시간 간격이 너무 큽니다.');const next=Math.min(target,this.integrated+this.stepMs);this.result=this.circuit.solve(this.project,this.runtime.gpio,this.pressed,next,this.sensors.echoHigh(next*1000),this.motion.signals);this.integrated=next;this.enrich(next*1000);if(this.result.fault)throw new Error(this.result.warnings[0]||'회로 해석 오류');}
    this.time=Math.max(this.time,target);
  }
  changed(micros=this.runtime.microTime){
    this.advance(micros);this.result=this.circuit.hold(this.project,this.runtime.gpio,this.pressed,this.sensors.echoHigh(micros),this.motion.signals);this.enrich(micros);if(this.result.fault)throw new Error(this.result.warnings[0]||'회로 해석 오류');return this.result;
  }
  get viewResult(){return physicalResult(this.result,this.project);}
  tick(time){
    // Contact bounce: the program runs up to each queued flip, the input changes there, and it goes on — so polling code
    // and edge interrupts see every flip.
    while(this.bounce.nextAt()<=time&&!this.runtime.debug.paused){const at=Math.max(this.bounce.nextAt(),this.runtime.time);this.runtime.tick(at);const next=this.bounce.apply(this.pressed,at);if(!next)break;this.pressed=next;this.changed(this.runtime.microTime);this.runtime.pollInterrupts();}
    if(this.project.components.some(p=>p.type==='catalog_singlewire')){while(this.runtime.time<time&&!this.runtime.debug.paused)this.runtime.tick(Math.min(time,this.runtime.time+1));if(time===0)this.runtime.tick(0);}else this.runtime.tick(time);const result=this.shown(this.changed(this.runtime.microTime));this.checkNrst();return physicalResult(result,this.project);}
  // Feature 57: what this frame shows. A pin the program switched fast since the last frame counts with its duty (an
  // LED on it is dimmer, not flickering); the program itself goes on reading the circuit as it is (this.result).
  shown(result){
    const view=this.duty.frame(this.runtime.gpio,this.runtime.microTime);if(!view||this.runtime.debug.paused||!this.circuit.withBoards)return result;
    return shownResult(result,this.circuit.hold(this.project,view,this.pressed,this.sensors.echoHigh(this.runtime.microTime),this.motion.signals));
  }
  // The NRST header pin pulled LOW (below VIL(NRST) 0.8 V) resets the MCU: the program restarts and stays at its start
  // while the line is LOW. RCC_FLAG_PINRST is the only cause set.
  checkNrst(){
    const v=this.result?.fault?null:this.result?.voltage?.('signal:NRST'),low=typeof v==='number'&&v<.8;
    if(low&&this.hal){if(!this.nrstLow)this.runtime.api.warn?.('[NRST] 리셋 핀이 LOW입니다 — 프로그램을 처음부터 다시 실행합니다.');this.hal.resetCause=this.fsp?'PIN':26;this.runtime.restart();}
    this.nrstLow=low;
  }
  setPressed(pressed){this.pressed=this.bounce.press(this.pressed,pressed,this.runtime.microTime/1000);this.changed();this.runtime.pollInterrupts();}
  inject(text,target='Serial1'){
    // The USB virtual COM port of an FSP project (feature 41): the PC sends the bytes to the device (fsp-usb.js).
    // The virtual CAN node of an FSP project (feature 40): the line is one frame it puts on the bus (fsp-can.js).
    if(target==='can:node'){if(!this.hal?.canSend)return 0;const count=this.hal.canSend([...String(text)].slice(0,256).join(''),this.runtime);this.runtime.event(this.runtime.microTime/1000,()=>{});return count;}
    if(target==='usb:pcdc'){const bytes=[...String(text)].slice(0,256).map(c=>c.charCodeAt(0)&255);if(!this.fsp||!bytes.length)return 0;const count=this.hal.usbSend(bytes,this.runtime);this.runtime.event(this.runtime.microTime/1000,()=>{});return count;}
    if(target==='Serial'){const bytes=[...String(text)].slice(0,256).map(c=>c.charCodeAt(0)&255);if(this.serial.length+bytes.length>4096)throw new Error('Serial 수신 버퍼가 가득 찼습니다.');this.serial.push(...bytes);return bytes.length;}
    const external=target.endsWith(':external'),id=external?target.slice(0,-9):target,bus=this.hal?this.hal.serials.get(id==='Serial1'?'USART2':id)?.bus:this.buses;
    if(!bus)return 0;
    const count=bus.inject(text,this.runtime.microTime,external?'external':this.hal&&['USART2','Serial1'].includes(id)?'vcp':'external');
    if(this.hal&&count)for(const byte of bus.uart.queue.slice(-count))this.runtime.event(byte.at/1000,()=>{});return count;
  }
}
