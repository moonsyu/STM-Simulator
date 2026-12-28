// Runs cargo for the crates in rust/: from PATH, or from the per-user install this project uses on Windows (not on the
// system PATH).
import {spawnSync} from 'node:child_process';
import {existsSync} from 'node:fs';
import path from 'node:path';
import {RUST_ROOT} from './rust-source-hash.mjs';

const local=process.env.LOCALAPPDATA?path.join(process.env.LOCALAPPDATA,'Programs','rust'):null,own={...process.env};
if(local&&existsSync(path.join(local,'cargo','bin'))&&!process.env.CARGO_HOME){
 own.CARGO_HOME=path.join(local,'cargo');own.RUSTUP_HOME=path.join(local,'rustup');own.PATH=path.join(local,'cargo','bin')+path.delimiter+own.PATH;
}
const home=own.CARGO_HOME||path.join(process.env.USERPROFILE||process.env.HOME||'','.cargo');
const run=(crate,args,options={})=>{
 // The same names in the program whatever folder the sources are in.
 const env={...own,...options.env,RUSTFLAGS:`${own.RUSTFLAGS||''} --remap-path-prefix=${path.join(RUST_ROOT,crate)}=${crate} --remap-path-prefix=${home}=cargo`.trim()};
 const r=spawnSync('cargo',args,{cwd:path.join(RUST_ROOT,crate),env,stdio:'inherit',maxBuffer:1<<28,...options.spawn});
 if(r.error)throw new Error(`cargo를 실행할 수 없습니다(${r.error.message}). Rust(rustup)를 설치하세요.`);
 if(r.status!==0)process.exit(r.status??1);
 return r.stdout;
};
export const cargo=(crate,...args)=>run(crate,args);
export const cargoOutput=(crate,...args)=>run(crate,args,{spawn:{stdio:['ignore','pipe','inherit'],encoding:'utf8'}});
/** Format, lints and tests of a crate. */
export function check(crate){cargo(crate,'fmt','--check');cargo(crate,'clippy','--all-targets','--locked','--','-D','warnings');cargo(crate,'test','--locked');}
/** Where cargo puts a crate's programs. */
export const releaseFolder=crate=>path.join(process.env.CARGO_TARGET_DIR||path.join(RUST_ROOT,crate,'target'),'release');
