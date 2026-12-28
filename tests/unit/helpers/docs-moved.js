// What docs-moved.test.js records of one device, by whichever Docs functions it is given (the fixture was made with the
// JavaScript of 1.63.78): the panel's contents, the examples applied through HAL and registers, and the removal.
const sorted=v=>Array.isArray(v)?v.map(sorted):v&&typeof v==='object'?Object.fromEntries(Object.keys(v).sort().map(k=>[k,sorted(v[k])])):v;
export const docsMoved=({applyDeviceExample,removeDeviceExample,deviceDocs,deviceExamplePreview,cards,cardText,PART_DEFS,blankProject,hash})=>(type,board)=>{
 const result=f=>{try{return hash(JSON.stringify(sorted(JSON.parse(JSON.stringify(f())))));}catch(e){return e.message;}};
 let docs;try{docs=deviceDocs(type,board);}catch(e){return [e.message];}// no example for this board
 const mcu=docs.sample.mcu;
 const project={...blankProject(board==='nucleo-f103rb'?'STM32F103RB':'STM32F446RE'),boardId:board,name:'x'},surface=type==='board'||type==='breadboard',target=surface?{type:'surface',id:type}:{type:'part',id:'sel'};
 if(!surface)project.components.push({id:'sel',type,name:type,x:800,y:350,rotation:0,span:70,...PART_DEFS[type]?.defaults,...(type==='resistor'?{value:10000}:{}),...(type==='led'?{color:'red'}:{})});
 const out=[result(()=>docs),result(()=>docs.functions.map(f=>deviceExamplePreview(project,type,{api:f.name}))),result(()=>cards(mcu,type,docs.sample).map(c=>[c.id,c.name,c.description,cardText(c.code)]))];
 for(const mode of ['hal','baremetal']){
  let done=null;out.push(result(()=>done=applyDeviceExample(project,target,{mode})));
  if(done)out.push(result(()=>removeDeviceExample(done.project,target,{circuit:true})));
 }
 return out;
};
