// Independent HD44780-compatible write-side model; no vendor library is bundled. The controller is in Rust
// (rust/stm-core/src/devices.rs, feature 62 stage 7).
import {rustExports as wasm} from './rust-core.js';
import {owns} from './emu/core.js';
import {input,output} from './rust-lists.js';

// What the controller shows now, from the numbers the Rust side answered.
function shown(){
  const v=output(),codes=[0,16].map(at=>[...v.subarray(6+at,22+at)]);
  return {powered:v[0]!==0,visible:v[1]!==0,lines:codes.map(row=>row.map(c=>c>=32&&c<127?String.fromCharCode(c):' ').join('')),codes,cgram:[...v.subarray(38,102)],cursor:v[2]!==0,blink:v[3]!==0,address:v[4],shift:v[5]};
}
export class LCDController {
  constructor(){Object.defineProperty(this,'_ptr',{value:owns(this,'stm_lcd_free',wasm.stm_lcd_new())});}
  get powered(){return wasm.stm_lcd_get(this._ptr,0)!==0;}
  set powered(on){wasm.stm_lcd_power(this._ptr,on?1:0);}
  get display(){return wasm.stm_lcd_get(this._ptr,1)!==0;}
  receive(value,data,micros){wasm.stm_lcd_receive(this._ptr,value,data?1:0,micros);}
  update(part,result,micros){
    input(Array.from({length:14},(_,i)=>result?.voltage(`part:${part.id}:p${i+1}`)??NaN));
    wasm.stm_lcd_update(this._ptr,result?.fault?1:0,micros);return shown();
  }
  snapshot(contrast,micros=0){wasm.stm_lcd_snapshot(this._ptr,contrast?1:0,micros);return shown();}
}

export function constructLCD(args,runtime){
  if(![6,7,10,11].includes(args.length))throw new Error('LiquidCrystal(rs, [rw,] enable, d4,d5,d6,d7) 또는 8비트 핀을 지정하세요.');
  const hasRW=args.length===7||args.length===11,pins=args.map(p=>runtime.pin(p));
  if(new Set(pins).size!==pins.length)throw new Error('LCD 제어 핀은 서로 달라야 합니다.');
  return {kind:'device',name:'LiquidCrystal',rs:pins[0],rw:hasRW?pins[1]:null,enable:pins[hasRW?2:1],data:pins.slice(hasRW?3:2),control:4,entry:2,started:false};
}
export function callLCD(device,method,args,runtime){
  const set=(pin,value)=>runtime.call('digitalWrite',[pin,value]);
  const pulse=value=>{device.data.forEach((pin,i)=>set(pin,(value>>i)&1));set(device.enable,1);runtime.microTime+=1;set(device.enable,0);runtime.microTime+=1;};
  const send=(value,data=false)=>{set(device.rs,data?1:0);if(device.rw)set(device.rw,0);if(device.data.length===4){pulse((value>>4)&15);pulse(value&15);}else pulse(value&255);runtime.microTime+=!data&&(value===1||value===2)?2000:40;};
  if(method==='begin'){
    if(args[0]!==16||args[1]!==2)throw new Error('현재 LCD 크기는 begin(16, 2)입니다.');
    for(const pin of [device.rs,device.rw,device.enable,...device.data].filter(Boolean))runtime.call('pinMode',[pin,'OUTPUT']);
    set(device.enable,0);set(device.rs,0);if(device.rw)set(device.rw,0);runtime.microTime+=15000;
    if(device.data.length===4){for(const wait of [4500,150,150]){pulse(3);runtime.microTime+=wait;}pulse(2);runtime.microTime+=150;}
    send(device.data.length===4?0x28:0x38);send(0x0c);send(0x06);send(1);device.control=4;device.entry=2;device.started=true;return 0;
  }
  if(!device.started)throw new Error('lcd.begin(16, 2)를 먼저 호출하세요.');
  if(method==='print'||method==='println'){const text=runtime.format(args);if(text.length>512)throw new Error('LCD 출력은 한 번에 512자 이하로 작성하세요.');for(const char of text)send(char.charCodeAt(0)&255,true);return text.length;}
  if(method==='write'){send(Number(args[0])&255,true);return 1;}
  if(method==='command'){send(Number(args[0])&255);return 0;}
  if(method==='clear'||method==='home'){send(method==='clear'?1:2);return 0;}
  if(method==='setCursor'){const [col,row]=args;if(!Number.isInteger(col)||!Number.isInteger(row)||col<0||col>15||row<0||row>1)throw new Error('LCD 커서 범위는 열 0~15, 행 0~1입니다.');send(128|(row?64:0)|col);return 0;}
  const controls={display:4,noDisplay:-4,cursor:2,noCursor:-2,blink:1,noBlink:-1};
  if(Object.hasOwn(controls,method)){const flag=controls[method];device.control=flag>0?device.control|flag:device.control&~(-flag);send(8|device.control);return 0;}
  if(method==='scrollDisplayLeft'||method==='scrollDisplayRight'){send(method==='scrollDisplayLeft'?0x18:0x1c);return 0;}
  if(['leftToRight','rightToLeft','autoscroll','noAutoscroll'].includes(method)){if(method==='leftToRight')device.entry|=2;if(method==='rightToLeft')device.entry&=~2;if(method==='autoscroll')device.entry|=1;if(method==='noAutoscroll')device.entry&=~1;send(4|device.entry);return 0;}
  if(method==='createChar'){const slot=Number(args[0]);if(!Number.isInteger(slot)||slot<0||slot>7)throw new Error('사용자 문자 번호는 0~7입니다.');send(64|(slot<<3));for(let i=0;i<8;i++)send(runtime.get(runtime.pointerCell(args[1],i))&31,true);send(128);return 0;}
  throw new Error(`지원하지 않는 LCD 함수: ${method}`);
}
