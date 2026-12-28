// Builds the programs of the desktop side: stm-desktop-rpc (scripts/desktop.cjs asks it) and, with --app, the app's EXE
// (rust/app, with the page of this folder inside).
import {cargo,releaseFolder} from './cargo.mjs';
import path from 'node:path';

cargo('stm-desktop','build','--release','--locked','--bin','stm-desktop-rpc');
console.log(path.join(releaseFolder('stm-desktop'),'stm-desktop-rpc.exe'));
if(process.argv.includes('--app')){
 await import('./build-web.mjs');
 cargo('app','build','--release','--locked');
 console.log(path.join(releaseFolder('app'),'stm-simulator.exe'));
}
