// The project file a compiler or debugger message is about.
import {sourceFiles} from '../source-files.js';

export function basename(value){return value.replaceAll('\\','/').split('/').at(-1);}
// The compiler and GDB report a bare file name; the project may keep that file in a folder (Core/Src/app.c).
export function projectFileName(project,name){const names=sourceFiles(project).map(f=>f.name);if(names.includes(name))return name;const hits=names.filter(n=>n.split('/').at(-1)===name);return hits.length===1?hits[0]:name;}
