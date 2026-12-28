// The example projects of the STM32 boards. What each one holds (settings, parts, wires, code), the real parts in its
// circuit, the port to the STM32F103RB, the console, the file pairs and the layout are in Rust (rust/stm-core/src/examples
// and data/examples/*.json; feature 62 stage 8). This file names the board being edited and keeps what was laid out.
import {activeBoard} from './pins.js';
import {getBoard,projectBoard,DEFAULT_BOARD_ID} from './boards.js';
import {rustCall,rustExact,rustTable} from './rust-core.js';

const F1_FAMILY='STM32F103RB',{menu,names,guides}=rustTable('example_table');
export const HAL_EXAMPLES=menu;
export const HAL_GUIDES=Object.freeze(Object.fromEntries(Object.keys(menu).map(id=>[id,guides[id]])));
// HAL_EXAMPLES keeps the historical menu; the interpreter examples (DMA/NVIC/USART/camera/SD/noise/CAN) are added here.
// Examples that rely on simulator-provided middleware (FatFs) and do not build with the bare ST HAL.
export const SIMULATOR_ONLY_EXAMPLES=new Set(['sd_logger']);
export const allHalExamples=()=>({...names});
export const allHalGuides=()=>({...guides});
/** The board whose header pins an example is wired to: an RA board has none of them, so the NUCLEO takes its place. */
export const wiringBoard=(board=activeBoard())=>getBoard(board)?.vendor==='renesas'?DEFAULT_BOARD_ID:board;
const isF1=boardId=>getBoard(boardId)?.mcuFamily===F1_FAMILY;
export const halExample=kind=>rustExact('hal_example',kind,wiringBoard());
/** Of every example, in the order of allHalExamples: {id, native (an ARM program), f1 (the STM32F103RB can run it)}. */
export const halExampleList=()=>rustCall('example_list',[wiringBoard()]);
/** The example of a catalog part. */
export const catalogExample=type=>rustExact('catalog_example',type,wiringBoard());
/** An example for a board, built from the real parts (but parts of type `keep`, the device a saved circuit already
 * holds): written for the NUCLEO-F446RE and ported to the STM32F103RB for a NUCLEO-F103RB. */
export const halExampleFor=(kind,boardId,keep=null)=>rustExact('hal_example_for',kind,isF1(boardId),keep,activeBoard(),wiringBoard());
/** One-line guide of an example on a board. */
export const halGuideFor=(kind,boardId)=>rustExact('hal_guide_for',kind,isF1(boardId),activeBoard(),wiringBoard());
/** A circuit with every basic part replaced by the real part it stands for (but parts of type `keep`). */
export const physicalExample=(project,keep=null)=>Object.assign(project,rustExact('physical_example',project,keep,activeBoard()));
/** Reasons an example cannot run on the STM32F103RB (hardware the F103 medium-density part does not have). */
export const f1Unavailable=project=>rustExact('port_unavailable',project);
export const portExampleToF1=project=>rustExact('port_example',project,activeBoard());
/** One statement per line, helpers and globals in USER CODE sections. */
export const tidyExampleSource=project=>Object.assign(project,rustExact('tidy_example',project));
/** Feature 44: printf / scanf of an example on USART2 (the ST-LINK virtual COM port); a project this cannot be added to
 * stays as it is. */
export const consoleExample=project=>Object.assign(project,rustExact('console_example',project)??{});
/** Feature 51: the example's code divided into a file pair per peripheral; a project that cannot be divided is returned
 * as it is. */
export const coupleExample=project=>rustExact('divided_example',project)??project;

// Laying out a complete example is deterministic, so each one is planned once per session and board.
const arranged=new Map();
export function applyHalExample(project,kind,{console=true}={}){
  const boardId=projectBoard(project).id,key=boardId+':'+kind+(console?'':':plain');
  if(!arranged.has(key)){
    // Wiring and layout read the pin table of the board being edited. From an RA project that table is the FPB's, so the
    // example is laid out with its own board's table in its place (else its wires to the board were lost).
    const was=activeBoard(),board=getBoard(was)?.vendor==='renesas'?boardId:was;
    arranged.set(key,rustExact('opened_example',kind,isF1(boardId),console,board,wiringBoard(board)));
  }
  return {...structuredClone(arranged.get(key)),name:project.name};
}
