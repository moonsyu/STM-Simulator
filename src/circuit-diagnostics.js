// What the circuit is to be warned about. The checks and their messages are in Rust (rust/stm-core/src/cdiag.rs, feature
// 62 stage 8): this file hands over the nets and voltages of the solved circuit, which live on this side.
import {topology,solveCircuit} from './engine.js';
import {PINS,activeBoard} from './pins.js';
import {terminalKeys} from './components.js';
import {rustExact} from './rust-core.js';

const SOURCES=['GND','3V3','VDD','AVDD','IOREF','5V','U5V'];
/** [{id, message, target, severity}] for a project, from the result it was solved to (solved here without one). */
export function circuitDiagnostics(project,result=null,pressed={}){
  const measured=result||solveCircuit(project,{},pressed),uf=measured.uf||topology(project,pressed),numbers=new Map(),fault=!!measured.fault,mcu=project.mcu;
  const net=id=>{const root=uf.find(id);if(!numbers.has(root))numbers.set(root,numbers.size);return numbers.get(root);};
  const components=project.components.map(p=>{const ids=terminalKeys(p).map(key=>`part:${p.id}:${key}`);
    return {id:p.id,name:p.name,type:p.type,catalogVariant:p.catalogVariant,address:p.address,electricalPins:p.electricalPins,nets:ids.map(net),volts:fault?[]:ids.map(id=>measured.voltage(id)??null)};});
  const l298={};for(const p of project.components)if(p.type==='l298n'){const read=measured.parts[p.id];l298[p.id]={powered:!!read?.powered,invalid:Object.values(read?.channels??{}).some(c=>c.mode==='invalid')};}
  const signals={};if(mcu&&!fault)for(const pin of PINS)if(!(pin.signal in signals))signals[pin.signal]=measured.voltage(`signal:${pin.signal}`)??null;
  return rustExact('circuit_diagnostics',{board:activeBoard(),components,fault,l298,signals,mcu,wires:project.wires.flatMap(w=>[net(w.from),net(w.to)]),sources:SOURCES.map(s=>net('signal:'+s)),
    pins:PINS.filter(pin=>pin.signal!=='NC').map(pin=>net(pin.id)),files:mcu?[{name:'main.c',text:project.code||''},...(project.firmware?.files||[]).map(f=>({name:f.name,text:f.text||''}))]:[],
    diagnostics:(measured.diagnostics||[]).map(d=>({message:d.message,target:d.target})),warnings:measured.warnings||[]});
}
