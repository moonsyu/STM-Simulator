// Every catalog part as the simulator's model has it, in any version of the app: its fields, the names of its contacts
// and what is one inside it, with its contacts in holes and without (feature 62 stage 7, feature 63 ③).
export async function modelsOf(load){
 const [{physicalToModel},{CATALOG_BY_TYPE}]=await Promise.all([load('catalog-model.js'),load('catalog-defs.js')]),out={};
 for(const [type,v]of Object.entries(CATALOG_BY_TYPE)){
  const holes=Object.fromEntries(v.pins.map((_,i)=>['p'+(i+1),'bb:a'+(i+1)]));
  out[type]=[{},{attachments:holes,attachA:'bb:c1',attachB:'bb:c4',span:90,color:'green',value:7}].map((more,k)=>{
   const m=physicalToModel({components:[{id:'d',type,name:'D',x:1,y:2,...more},{id:'r',type:'resistor'}],wires:[{id:'w',from:'part:d:p2',to:'signal:PA0'}]}),part=m.components[0];
   return k?{part,ties:m.catalogTies}:{part,ends:v.pins.map((_,i)=>m.physicalEndpoint(`part:d:p${i+1}`)),wires:m.wires};
  });
 }
 return JSON.parse(JSON.stringify(out));
}
