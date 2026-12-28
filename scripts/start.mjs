// npm start: the app as built from this folder (npm run build:app), with the user's own profile and without updates.
import {spawn} from 'node:child_process';
import path from 'node:path';
import {releaseFolder} from './cargo.mjs';

spawn(path.join(releaseFolder('app'),'stm-simulator.exe'),[],{stdio:'inherit',env:{...process.env,STM_SIMULATOR_DEV:'1'}}).on('exit',code=>process.exit(code??1));
