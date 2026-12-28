// Puts the files the app shows (and the licences it has to carry) into work/web; rust/app takes that folder into the
// program (tauri.conf.json frontendDist).
import {cp,mkdir,rm} from 'node:fs/promises';
import path from 'node:path';
import {fileURLToPath} from 'node:url';

export const root=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
export const WEB=path.join(root,'work','web');
export const WEB_FILES=['index.html','src','desktop/icons/stm-simulator.png','LICENSE','THIRD_PARTY_NOTICES.md'];
await rm(WEB,{recursive:true,force:true});
for(const file of WEB_FILES){await mkdir(path.dirname(path.join(WEB,file)),{recursive:true});await cp(path.join(root,file),path.join(WEB,file),{recursive:true});}
