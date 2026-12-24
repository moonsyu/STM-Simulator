// Runs a recorded list of steps on the device models (src/device-buses.js, lcd.js, ds3231.js of any version) and gives
// what each step answered and left: for the comparison with the modules before they moved to Rust (feature 62 stage 7).
const plain=v=>v===undefined?'<undefined>':typeof v==='number'&&!Number.isFinite(v)?`<${v}>`:ArrayBuffer.isView(v)?plain([...v]):Array.isArray(v)?v.map(plain):v&&typeof v==='object'?Object.fromEntries(Object.entries(v).map(([k,x])=>[k,plain(x)])):v;
const sum=list=>{let h=2166136261;for(const v of list||[])h=Math.imul(h^v,16777619)>>>0;return h;};
const SEEN=['version','powered','display','invert','all','remap','flip','startLine','offset','contrast','sleep','test','intensity','scan','cameraBank','grb','color','frames','selected'];
/** `M`: {DeviceBuses, LCDController, ds3231} of one tree. */
export function replayDevices(M,ops){
 const buses=new M.DeviceBuses(),lcd=new M.LCDController(),parts=new Map();let volts={},fault=false,rtc,eeprom;
 const result=()=>({fault,parts:{},voltage:id=>volts[id]??null});
 const look=p=>{const s=buses.states.get(p.id);if(!s)return null;
  return {...Object.fromEntries(SEEN.map(k=>[k,s[k]])),ram:s.ram?sum(s.ram):0,banks:s.cameraBanks?.map(sum),lcd:s.lcd?.snapshot(true),state:{...p.catalogState,sd:p.catalogState?.sd?[p.catalogState.sd.dirty,sum([...p.catalogState.sd.disk.encode()].map(c=>c.charCodeAt(0)))]:null}};};
 const on=(id,run)=>{const p=parts.get(id);let got;try{got=run(p);}catch(e){got={error:e.message};}return {got,left:look(p)};};
 const steps={
  part:p=>{parts.set(p.id,structuredClone(p));},set:(id,values)=>{Object.assign(parts.get(id),values);},volts:v=>{volts=v;},fault:v=>{fault=v;},
  write:(id,bytes,at,address)=>on(id,p=>buses.writeI2c(p,bytes,at,result(),address)),read:(id,count,at,address)=>on(id,p=>buses.readI2c(p,count,at,address)),
  spi:(id,bytes)=>on(id,p=>bytes.map(b=>buses.transfer(p,b,result()))),
  update:()=>{const r=result();try{buses.update({components:[...parts.values()]},r);}catch(e){return {error:e.message};}return Object.entries(r.parts).map(([id,x])=>[id,x.powered,x.on,x.visible,x.lcd,look(parts.get(id))]);},
  receive:(value,data,at)=>{lcd.receive(value,data,at);return lcd.snapshot(true,at);},lcd:(v,at)=>{volts=v;return lcd.update({id:'lcd'},result(),at);},
  clock:now=>{rtc=M.ds3231.resetDs3231(now);eeprom=M.ds3231.resetEeprom();return M.ds3231.ds3231Time(rtc,0);},
  clockWrite:(bytes,at)=>[M.ds3231.writeDs3231(rtc,bytes,at),M.ds3231.ds3231Time(rtc,at)],clockRead:(n,at,t)=>M.ds3231.readDs3231(rtc,n,at,t),
  romWrite:bytes=>M.ds3231.writeEeprom(eeprom,bytes),romRead:n=>M.ds3231.readEeprom(eeprom,n),
 };
 return ops.map(([op,...args])=>{try{return plain(steps[op](...args));}catch(e){return {error:e.message};}});
}
