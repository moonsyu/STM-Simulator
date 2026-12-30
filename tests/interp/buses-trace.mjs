// Runs a random list of calls on the interpreter's buses (src/buses.js of any version) with a small circuit of its own
// and gives what they answered, reported and recorded: for the comparison with the module before it moved to Rust
// (feature 62 stage 7, feature 63 ③). `load(file)` imports a module of that version.
const random=seed=>()=>{seed=seed*48271%2147483647;return seed/2147483647;};
const wires={term:['VCC','GND','PA3','PA2'],term2:['VCC','GND','PA3','PA2'],mem:['VCC','GND','PB9','PB8'],twin:['VCC','GND','PB9','PB8'],sht:['VCC','GND','PB9','PB8'],flash:['VCC','GND','PB6','PA5','PA7','PA6'],eeprom:['VCC','GND','PB7','PA5','PA7','PA6']};
const PARTS=[{id:'term',type:'uart',baud:9600},{id:'term2',type:'uart',baud:115200},{id:'mem',type:'i2c',address:0x50},{id:'twin',type:'i2c',address:0x51},{id:'sht',type:'sht31',address:0x44,temperature:23.5,humidity:51},{id:'flash',type:'spi'},{id:'eeprom',type:'spi',catalogVariant:'spi-eeprom-8'}];
// The buses of the recording kept the last 512 characters of what a port received; today's keep far more (1.66.1), so
// the end of the text is what is compared.
const kept=text=>typeof text==='string'?text.slice(-512):text;
export async function replayBuses(load,seed,steps=500){
 const {BusDevices}=await load('buses.js'),{SignalRecorder,NoiseModel}=await load('signals.js'),next=random(seed),pick=list=>list[Math.floor(next()*list.length)];
 const levels={VCC:3.3,GND:0,PB9:3.3,PB8:3.3,PB6:3.3,PB7:3.3},joined={},reports=[],out=[];let fault=false,parts={};
 const net=id=>{const m=/^part:(\w+):p(\d+)$/.exec(id),pin=m?wires[m[1]]?.[m[2]-1]??id:id.replace('signal:','');return joined[pin]??pin;};
 const result={get fault(){return fault;},uf:{find:net},voltage:id=>levels[net(id)]??null,get parts(){return parts;}};
 const project={components:PARTS.map(p=>({...p}))},bus=new BusDevices(project,()=>result,e=>reports.push([e.micros,e.protocol,e.message]));
 if(seed%3)bus.signals=new SignalRecorder();if(seed%2)bus.noise=new NoiseModel({enabled:true,bitErrorRate:seed%5?.004:0,glitchRate:.0005,jitterNs:40},seed);
 const runtime={microTime:0,time:0,pin:p=>p,call:(name,args)=>{if(name==='digitalWrite')levels[args[0]]=args[1]?3.3:0;return 0;},api:{changed:()=>{}},format:a=>String(a[0]),get:v=>v,pointerCell:(list,i)=>{if(i>=list.length)throw new Error('범위');return list[i];}};
 const byte=()=>Math.floor(next()*256),bytes=n=>Array.from({length:Math.floor(next()*n)},byte);
 const boards=[{part:{id:'other'},i2cSlave:()=>({address:0x30,sda:'PB9',scl:'PB8'}),i2cProbe:()=>{reports.push('probe');},i2cReceive:b=>{reports.push(['got',...b]);return b[0]!==7;},i2cRequest:n=>bytes(n+1).concat(Array(n).fill(9)).slice(0,n),spiSlave:()=>null}];
 const wild=()=>pick([0,-1,1.5,7,8,0x30,0x44,0x50,0x51,0x52,119,120,300,1000,9600,115200,2e6,2e7,2e7+1,undefined,'x',null,NaN]);
 const acts=[
  ()=>bus.call('Serial1.begin',[pick([9600,115200,9600,wild()])],runtime),()=>bus.call('Serial1.setPins',[pick(['PA3','PA10']),pick(['PA2','PA9'])],runtime),
  ()=>bus.call('Serial1.'+pick(['print','println']),['시a'.repeat(Math.floor(next()*90))],runtime),()=>{const b=bytes(20);return bus.call('Serial1.write',[b,b.length+(next()<.05?1:0)],runtime);},()=>bus.call('Serial1.write',[byte()],runtime),
  ()=>bus.call('Serial1.available',[],runtime),()=>bus.call('Serial1.read',[],runtime),()=>bus.call('Serial1.read',[],runtime),()=>next()<.2?bus.call('Serial1.end',[],runtime):0,
  ()=>bus.inject(pick(['hello','한글😀a','x'.repeat(300),'']),runtime.microTime,pick(['auto','vcp','external'])),
  ()=>bus.call('Wire.begin',[],runtime),()=>bus.call('Wire.setClock',[pick([100000,400000,wild()])],runtime),
  ()=>bus.call('Wire.beginTransmission',[pick([0x50,0x51,0x44,0x30,0x20,wild()])],runtime),()=>bus.call('Wire.write',[pick([byte(),'ab'])],runtime),()=>{const b=bytes(40);return bus.call('Wire.write',[b,b.length],runtime);},()=>bus.call('Wire.endTransmission',[],runtime),
  ()=>bus.call('Wire.requestFrom',[pick([0x50,0x51,0x44,0x30,0x20,wild()]),pick([1,2,6,16,0,wild()])],runtime),()=>bus.call('Wire.available',[],runtime),()=>bus.call('Wire.read',[],runtime),
  ()=>bus.i2cWrite(pick([0x50,0x44,0x30,0x21]),bytes(8),runtime,runtime.microTime+pick([0,50])),()=>bus.i2cRead(pick([0x50,0x44,0x30,0x21]),pick([0,1,5]),runtime),
  ()=>bus.call('SPI.begin',[],runtime),()=>bus.call('SPI.setClock',[pick([1e6,wild()])],runtime),()=>bus.call('SPI.setPins',['PA7',pick(['PA6',null]),'PA5'],runtime),()=>next()<.1?bus.call('SPI.end',[],runtime):0,
  ()=>{const chip=pick(['PB6','PB7']),list=pick([[6],[4],[5,0],[2,byte(),...bytes(6)],[3,byte(),0,0,0],[2,byte(),...bytes(6)],[3,254,0,0,0]]);levels[chip]=0;let got;try{got=list.map(v=>bus.call('SPI.transfer',[v],runtime));}finally{if(next()<.9){levels[chip]=3.3;bus.update(result);}}return got;},
  ()=>{const pin=pick(['VCC','PB9','PB6','PB7']);levels[pin]=pin==='VCC'?pick([3.3,3.3,0,5]):pick([3.3,3.3,0]);parts={};bus.update(result);return Object.entries(parts).map(([id,p])=>[id,p.powered,p.on,kept(p.received),p.memory?.join('')]);},
  ()=>{joined.PA3=next()<.5?'PA2':undefined;joined.PA6=next()<.5?'PA7':undefined;bus.boards=next()<.5?()=>boards:undefined;fault=next()<.1;return 0;},()=>{fault=false;levels.VCC=3.3;levels.PB9=3.3;return 0;},
 ];
 bus.call('Serial1.begin',[9600],runtime);bus.call('Wire.begin',[],runtime);bus.call('SPI.begin',[],runtime);
 for(let i=0;i<steps;i++){
  let answer;try{answer=pick(acts)();}catch(error){answer={error:error.message};}
  if(answer&&typeof answer==='object'&&!Array.isArray(answer))answer=Object.fromEntries(Object.entries(answer).sort().filter(([,v])=>v!==undefined));
  out.push([answer??null,runtime.microTime,...reports.splice(0)]);runtime.microTime+=pick([0,10,300,1041.7,5000]);
 }
 const lines=bus.signals?bus.signals.channels().flatMap(c=>c.lines.map(l=>[l.id,l.label,l.pins.join(),bus.signals.samples(l.id)])):null;
 out.push([lines,[...bus.received].map(([id,text])=>[id,kept(text)]),kept(bus.vcpOutput),bus.noise?.state??null,bus.uart.baud,bus.wire.clock]);
 return out;
}
