// The board's functions of a sketch — pins, PWM, timers, DMA, pin interrupts, Serial, <math.h>, conversions — called in a
// random order with good and bad arguments while the program runs, in any version of the app (feature 62 stage 7).
const SKETCH=`int samples[8]; int wave[4]={0,64,128,255}; char word[8]="abc"; volatile int edges; volatile int ticks; int full;
float level=1.5f; double ratio=0.1; int values[5]={5,-3,9,0,2};
void onEdge(){ edges++; if(edges%5==0) digitalWrite("PA6",edges&1); }
void onTick(){ ticks++; if(ticks%4==0){ Serial.print(ticks); analogWrite("PB3",ticks%256); } }
void onOnce(){ ticks+=100; Timer.after(3,onTick); }
void onFull(){ full++; if(full%2) DMA.start("PA1",samples,3,2,onFull); }
void onWait(){ delay(1); }
void onLeave(){ detachInterrupt("PC13"); attachInterrupt("PB4",onEdge,CHANGE); }
void withArgs(int a,int b){ values[0]=a; values[1]=b; }
void setup(){ pinMode("PA5",OUTPUT); pinMode("PA6",OUTPUT); pinMode("PB3",OUTPUT); pinMode("PC13",INPUT_PULLUP); }
void loop(){ digitalWrite("PA5",!digitalRead("PA5")); Serial.println(map(analogRead("PA0"),0,4095,-100,100)+constrain(ticks,3,9)); delay(5);
 if(millis()>40) noInterrupts(); if(millis()>60) interrupts(); delayMicroseconds(20); }`;
const PINS=['PA5','PA6','PB3','PC13','PB4','PA0','PA1','D13','A0','D2','P106','PZ9','',7,undefined];
const NUMBERS=[0,1,2,3,5,8,10,16,64,127,255,256,300,-1,-7.5,.5,1.25,3.3,100,1000,1e6,5e9,-3e9,NaN,Infinity,-0,true,null,undefined,'12','x'];
const CALLBACKS=['onEdge','onTick','onOnce','onFull','onWait','onLeave','none'];
const PINNED=['pinMode','digitalWrite','digitalRead','analogRead','analogWrite','analogWriteFrequency','pulseIn','attachInterrupt','detachInterrupt','digitalPinToInterrupt'];
const PLAIN=['millis','micros','delayMicroseconds','noInterrupts','interrupts','Timer.cancel','DMA.busy','DMA.cancel','Serial.begin','Serial.available','Serial.read','Serial.write','Serial.print','Serial.println','constrain','map','bitRead','abs','min','max','int','long','byte','char','uint8_t','uint16_t','uint32_t','float','double','String','strcmp','strncmp','nothing','sinf','floorf','fmod','fmodf','pow','atan2','hypot','fmin','fmaxf','round','trunc','ceil','sqrt','cbrt','log','log2','log10','exp','sin','cos','tan','asin','acos','atan','sinh','cosh','tanh','fabs'];
const digestOf=text=>{let h=7;for(let i=0;i<text.length;i++)h=(Math.imul(h,31)+text.charCodeAt(i))>>>0;return h;};

export async function replayBoard(load,seed,{turns=60,digest=false}={}){
 const [{Runtime},{compile}]=await Promise.all([load('runtime.js'),load('parser.js')]);let s=seed%2147483646+1;const next=n=>{s=s*48271%2147483647;return s%n;},pick=list=>list[next(list.length)];
 const out=[],serial=[65,66,67],levels={},call={kind:'function'};let us=0;
 const r=new Runtime(compile(SKETCH),{pwmEnabled:!!(seed&1),print:t=>out.push('> '+t),read:pin=>levels[pin]??0,voltage:pin=>pin==='PA1'?undefined:(digestOf(pin)%330)/100,
  changed:at=>out.push('c'+at),beforeChange:at=>out.push('b'+at),level:(pin,at,v)=>out.push(`l ${pin} ${at} ${v}`),advance:at=>{us=at;},serialAvailable:()=>serial.length,serialRead:()=>serial.shift(),pulseIn:(pin,state,timeout,at)=>state?timeout/2:undefined,
  warn:m=>out.push('w '+m),call:name=>name==='adapter'?42:undefined});
 const show=v=>typeof v==='number'?Object.is(v,-0)?'-0':String(v):typeof v==='string'?JSON.stringify(v):v===undefined?'undefined':JSON.stringify(v),fn=name=>({...call,name});
 const array=name=>r.vars[name],args=()=>Array.from({length:next(4)},()=>pick(NUMBERS));
 const one=()=>{
  const kind=next(12);
  if(kind<5){const name=pick(PINNED),pin=pick(PINS),rest=name==='pinMode'?[pick(['OUTPUT','INPUT','INPUT_PULLUP','INPUT_PULLDOWN','X',1])]:name==='attachInterrupt'?[fn(pick(CALLBACKS)),pick(['CHANGE','RISING','FALLING','LOW'])]:args();return [name,[pin,...rest]];}
  if(kind<6)return [pick(['Timer.every','Timer.after']),[pick([1,2,7,.5,0,4e6,NaN]),pick([fn(pick(CALLBACKS)),3])]];
  if(kind<7)return [pick(['DMA.start','DMA.write']),[pick(PINS),array(pick(['samples','wave','level'])),pick([1,2,4,8,9,0,5000]),pick([1,2,3,.1]),...(next(2)?[fn(pick(CALLBACKS))]:[])]];
  if(kind<8)return [pick(['Serial.print','Serial.println','String','strcmp','strncmp','format']),[pick([array('word'),array('samples'),'abc','abd','한글 😀',255,-255,3.14159,2.5]),pick([array('word'),'abcd','ab',2,8,10,16,3,0,undefined]),pick([0,1,2,3,-1,undefined])].slice(0,1+next(3))];
  return [pick([...PLAIN,'adapter']),args()];
 };
 r.tick(0);
 for(let i=0;i<turns;i++){
  if(next(3)===0){const pin=pick(['PC13','PB4','PA6']);levels[pin]=next(2);try{r.pollInterrupts();}catch(e){out.push('E '+e.message);}}
  if(next(2)===0){try{r.tick(r.time+next(9));}catch(e){out.push('T '+e.message);}out.push([r.time,r.microTime,r.events.length,r.finished,show(r.vars.ticks),show(r.vars.edges),show(r.vars.full),[...(array('samples')?.cells??[])].map(c=>show(c.value)).join()].join(' '));}
  const [name,list]=one();let got;try{got=name==='format'?show(r.format(list)):show(r.call(name,list));}catch(e){got='E '+e.message;}
  out.push(name+' '+got,JSON.stringify(r.gpio),`${r.microTime} ${r.interruptsEnabled} ${r.pinPending} ${r.atomic}`);
  if(next(40)===0){r.restart();r.tick(r.time);out.push('restart '+r.events.length);}
 }
 return digest?[out.length,digestOf(out.join('\n'))]:out;
}
