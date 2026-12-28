// Runs a random conversation with the wireless modules (src/wireless.js of any version) without a board and gives what
// they sent, noted and showed: for the comparison with the module before it moved to Rust (feature 62 stage 7, 63 ③).
const random=seed=>()=>{seed=seed*48271%2147483647;return seed/2147483647;};
export async function replayWireless(load,seed,steps=400){
 const {WirelessHub,ROUTER,PC,INTERNET}=await load('wireless.js'),next=random(seed*7919),pick=list=>list[Math.floor(next()*list.length)],out=[];
 const make=(id,catalogVariant,part={})=>({id,type:'wireless',catalogVariant,name:id.toUpperCase(),baud:catalogVariant==='esp01-wifi-8'?115200:9600,role:'slave',btPin:'1234',...part});
 const components=[make('a','hc05-bluetooth-6',{role:seed%4?'master':'slave'}),make('b','hc06-bluetooth-4',{name:''}),make('c','hc05-bluetooth-6',seed%3?{}:{btPin:'4321'}),make('w','esp01-wifi-8'),make('x','esp01-wifi-8'),make('y','esp01-wifi-8',{airLoss:seed%5?0:40}),{id:'led',type:'led'}];
 if(seed%2)components[1].airLoss=60;
 const volts={};for(const p of components)volts[p.id]=p.catalogVariant==='esp01-wifi-8'?{p1:3.3,p2:0,p5:3.3,p6:3.3}:{p1:5,p2:0,p5:seed%2&&p.id==='c'?3.3:0,p6:null};
 const result={fault:false,parts:{},voltage:id=>{const [,part,pin]=id.split(':');return volts[part][pin];}};
 const session={project:{components},buses:{trace:e=>out.push(['note',e.micros,e.protocol,e.message])},wirelessRx(m,frames,baud){out.push(['sent',m.id,baud,frames.map(f=>[f.at,f.value])]);}};
 const hub=new WirelessHub(session);let now=0;
 const ids=['a','b','c','w','x','y'],wifi=['w','x','y'],part=id=>components.find(p=>p.id===id);
 const advance=us=>{for(let i=0;i<us;i+=5000){now+=5000;hub.advance(now,result,session);}const r=result.parts,m=components.slice(0,6);out.push(['now',now,m.map(p=>[p.linked,r[p.id].powered,r[p.id].led,r[p.id].status,r[p.id].voltage])]);};
 const send=(id,bytes,baud)=>{const m=hub.module(part(id)),list=typeof bytes==='string'?[...bytes].map(c=>c.charCodeAt(0)&255):bytes;out.push(['took',hub.transmit(list.map((value,i)=>({value,at:now+i*87})),baud??m.uartBaud,x=>x===id,e=>out.push(['why',e]))]);};
 const q=s=>'"'+s+'"',str=s=>[s.length>>8,s.length&255,...[...s].map(c=>c.charCodeAt(0))],mqtt=(type,b)=>[type,...(b.length>127?[b.length&127|128,b.length>>7]:[b.length]),...b];
 const hosts=()=>pick([PC.ip,'192.168.4.1','192.168.4.2','192.168.4.3','192.168.1.2','192.168.1.3',INTERNET.web.name,INTERNET.broker.name,INTERNET.web.ip,'nowhere']);
 const ports=()=>pick([PC.port,80,1883,333,8000,'x',50]),id=()=>pick([0,0,1,2,5]);
 const at=()=>pick(['AT','ATE0','ATE1','AT+GMR','AT+CWMODE=3','AT+CWMODE='+pick([0,1,2,3,4]),'AT+CWMODE?','AT+CWLAP','AT+CWJAP?',`AT+CWJAP=${q(ROUTER.ssid)},${q(pick([ROUTER.pwd,ROUTER.pwd,'no']))}`,`AT+CWJAP=${q(pick(['AP-W','AP-X','AP-Y']))},"password1"`,
  `AT+CWSAP="AP-${pick(['W','X','Y'])}",${q(pick(['password1','password1','short']))},${pick([5,'',0])},${pick([3,0,3,1])}`,'AT+CWSAP?','AT+CIFSR','AT+CIPMUX='+pick([0,1,1,2]),'AT+CIPMUX?','AT+CIPMODE='+pick([0,1]),'AT+CIPMODE?','AT+CIPSERVER=1,'+pick([333,8000]),'AT+CIPSERVER=1','AT+CIPSERVER=0',
  `AT+CIPSTART=${q(pick(['TCP','TCP','UDP','SSL']))},${q(hosts())},${ports()}`,`AT+CIPSTART=${id()},${q(pick(['TCP','TCP','UDP']))},${q(hosts())},${ports()}${pick(['',',8000'])}`,'AT+CIPDOMAIN='+q(hosts()),'AT+CIPSTATUS','AT+CIPSEND='+pick([1,4,3000,'x']),`AT+CIPSEND=${id()},${pick([2,5])}`,'AT+CIPSEND','AT+CIPCLOSE','AT+CIPCLOSE='+id(),'AT+CWQAP','AT+UART_CUR='+pick([9600,115200,1])+',8,1,0,0','AT+WHAT=1','hello','',' AT ']);
 const at05=()=>pick(['AT','at+role?','AT+ROLE='+pick([0,1,2]),'AT+NAME?','AT+NAME=길이 abc','AT+NAME','AT+PSWD="4321"','AT+PSWD='+pick(['1234','12']),'AT+PSWD?','AT+ADDR?','AT+ADDR','AT+STATE?','AT+VERSION?','AT+CMODE='+pick([0,1,3]),'AT+CMODE?','AT+BIND='+pick(['98d3,31,f5a1b3','98D3,31,F5A1B4','zz']),'AT+BIND?','AT+UART?','AT+UART='+pick(['9600,0,0','38400,0,0','9600,1,0','7,0,0','9600']),'AT+RESET','AT+ORGL','AT+XX','hm','AT+']);
 const request=()=>pick(['GET / HTTP/1.1\r\nHost: a\r\n\r\n','GET /time HTTP/1.1\r\n\r\n','GET /led?state=on HTTP/1.1\r\n\r\n','GET /a/../led?x=1&state=o%66f HTTP/1.1\r\n\r\n','POST /data HTTP/1.1\r\nContent-Length: 7\r\n\r\na "b" \\','POST /data HTTP/1.1\r\ncontent-length:3\r\n\r\nab','PUT /{x} y\r\n\r\n']);
 const packet=()=>pick([mqtt(0x10,[...str('MQTT'),4,2,0,60,...str('id'+seed)]),mqtt(0x82,[0,1,...str(pick(['stm/#','stm/+','#','x'])),0,...str('a/b'),0]),mqtt(0x30,[...str('stm/a'),...[...'hello'].map(c=>c.charCodeAt(0))]),mqtt(0x32,[...str('stm/b'),0,9,...Array(140).fill(66)]),mqtt(0xa2,[0,2,...str('stm/#')]),[0xc0,0],[0xe0,0],[0x30],[0x82,3,0,1]]);
 const acts=[
  ...Array(6).fill(()=>send(pick(wifi),at()+'\r\n')),()=>send(pick(wifi),pick(['hi','data!','+++',request()])),
  ()=>{const w=pick(wifi),data=pick([request(),packet(),packet(),'x'.repeat(30)]),mux=next()<.5;send(w,`AT+CIPSEND=${mux?id()+',':''}${data.length}\r\n`);advance(5000);send(w,data);},
  ()=>{const w=pick(wifi),web=next()<.5;for(const line of ['ATE0','AT+CWMODE=3',`AT+CWJAP=${q(ROUTER.ssid)},${q(ROUTER.pwd)}`]){send(w,line+'\r\n');advance(line.startsWith('AT+CWJ')?1600000:5000);}send(w,`AT+CIPSTART="TCP",${q(web?INTERNET.web.name:INTERNET.broker.name)},${web?80:1883}\r\n`);advance(80000);for(let i=0;i<2;i++){const data=web?request():packet();send(w,`AT+CIPSEND=${data.length}\r\n`);advance(5000);send(w,data);advance(60000);}},
  ()=>send(pick(['a','c']),at05()+'\r\n'),()=>send(pick(['a','c']),at05()+'\r\n'),()=>{send('b',pick(['AT','AT+VERSION','AT+NAMEabc','AT+NAME','AT+PIN'+pick(['1234','4321','12']),'AT+BAUD'+pick([4,8,'A','Z']),'AT+NO','zz']));advance(pick([100000,600000]));},
  ()=>send(pick(['a','b','c']),'hello world'.slice(0,1+Math.floor(next()*11))),()=>send(pick(ids),'z',pick([9600,1200])),
  ()=>{const target=pick(['pc','broker','web','phone:b','phone:c','phone:a','phone:none']);out.push([target,hub.outsideInput(target,target==='broker'?pick(['stm/a 안녕\nstm/led 1\r\n','bad','','  stm/x   y ']):pick(['pc text','안녕']),now)]);},
  ()=>{const t=pick(ids);volts[t].p1=pick([0,3.3,5,3.25,null]);advance(20000);volts[t].p1=wifi.includes(t)?3.3:5;},()=>{const t=pick(ids);volts[t].p5=pick([0,3.3,null]);if(wifi.includes(t)){advance(20000);volts[t].p5=3.3;}},()=>{const t=pick(wifi);volts[t].p6=0;advance(10000);volts[t].p6=pick([3.3,null]);},
  ()=>advance(pick([5000,30000,300000,1600000])),()=>advance(60000),
 ];
 advance(400000);
 for(let i=0;i<steps;i++){try{pick(acts)();}catch(error){if(/null|undefined|URL/.test(error.message)){out.push(['stopped']);break;}out.push(['error',error.message]);}advance(pick([5000,5000,20000,100000]));}
 for(const target of ['pc','broker','web','phone:b'])out.push([target,hub.outsideOutput(target)]);
 return out;
}
