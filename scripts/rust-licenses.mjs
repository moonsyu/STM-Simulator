// The licence texts of the Rust crates inside the app's EXE, read from the crates cargo downloaded.
import {cargoOutput} from './cargo.mjs';
import {existsSync,readFileSync,readdirSync} from 'node:fs';
import path from 'node:path';

const TARGET='x86_64-pc-windows-msvc',NOTICE=/^(licen[cs]e|copying|copyright|notice|unlicense)/i;
/** The crates of the program (no build tools or test helpers): [{name, version, license, source, texts}]. */
export function crates(){
 const meta=JSON.parse(cargoOutput('app','metadata','--locked','--format-version','1','--filter-platform',TARGET));
 const nodes=new Map(meta.resolve.nodes.map(n=>[n.id,n])),packages=new Map(meta.packages.map(p=>[p.id,p])),seen=new Set();
 const visit=id=>{if(seen.has(id))return;seen.add(id);for(const d of nodes.get(id).deps)if(d.dep_kinds.some(k=>k.kind===null))visit(d.pkg);};
 visit(meta.resolve.root);
 return [...seen].map(id=>packages.get(id)).filter(p=>p.source).sort((a,b)=>a.name.localeCompare(b.name)||a.version.localeCompare(b.version)).map(p=>{
  const folder=path.dirname(p.manifest_path),names=readdirSync(folder,{withFileTypes:true}).filter(e=>e.isFile()&&NOTICE.test(e.name)).map(e=>e.name);
  if(p.license_file&&!names.includes(p.license_file)&&existsSync(path.join(folder,p.license_file)))names.push(p.license_file);
  return {name:p.name,version:p.version,license:p.license||'',authors:p.authors,source:p.repository||`https://crates.io/crates/${p.name}`,texts:names.sort().map(n=>readFileSync(path.join(folder,n),'utf8').replace(/\r\n/g,'\n').trim())};
 });
}
/** One text: the crates, then every licence text once with the crates that carry it. */
export function licensesText(list=crates()){
 const texts=new Map();
 for(const c of list)for(const t of c.texts)texts.set(t,[...(texts.get(t)||[]),`${c.name} ${c.version}`]);
 const none=list.filter(c=>!c.texts.length);
 return ['STM Simulator is built with the Rust crates below. Each is used under the licence its author names.','',
  ...list.map(c=>`${c.name} ${c.version} — ${c.license||'see its licence text'} — ${c.source}`),'',
  ...(none.length?['These crates name their licence without shipping its text; the texts of the same licences are below:',...none.map(c=>`${c.name} ${c.version} — ${c.license} — ${c.authors.join(', ')||'its authors'}`),'']:[]),
  ...[...texts].flatMap(([text,names])=>['='.repeat(80),names.join(', '),'-'.repeat(80),text,''])].join('\n')+'\n';
}
