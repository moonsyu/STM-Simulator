// Examples listed next to the HAL examples under their own ids (`lecture:<id>`): the board-to-board communication
// examples, STM32 boards over Bluetooth, Wi-Fi, I²C, SPI or CAN. Their circuits and programs are in Rust
// (rust/stm-core/src/examples, data/examples/boards.json; feature 62 stage 8).
// `code` / `ref` stay for search and the guide line; the list shows the title only.
import {rustExact,rustTable} from './rust-core.js';
import {wiringBoard} from './hal-examples.js';

export const LECTURE_EXAMPLES=rustTable('board_examples');
export const lectureExample=id=>LECTURE_EXAMPLES.find(e=>e.id===id);
/** Example list values of lecture examples (`lecture:<id>`), next to the HAL example ids. */
export const LECTURE_PREFIX='lecture:';
export function lectureGuide(id){
 const e=lectureExample(id);if(!e)return '';return `보드 간 통신 · ${e.ref} · ${e.how}`;
}
const normalize=value=>String(value).normalize('NFKC').toLowerCase().replace(/[\s_·—-]+/g,'');
const BOARD_WORDS={stm32:'stm32 nucleo'};
export function searchLectureExamples(query){const q=normalize(query);return LECTURE_EXAMPLES.filter(e=>!q||normalize([e.code,e.title,e.ref,e.kind,'강의',...e.boards.map(b=>BOARD_WORDS[b])].join(' ')).includes(q));}
/** The lecture example as a new project (the editor opens main.c). */
export const applyLectureExample=id=>({project:rustExact('opened_board_example',id,wiringBoard()),file:'main.c'});
