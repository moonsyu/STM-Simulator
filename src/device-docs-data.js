// What the Docs panel shows of a device. The example, the wiring list, the snippets and the register-level operations are
// made in Rust (rust/stm-core/src/docs, feature 62 stage 8); the panel's own sentences are here.
import {ALL_PARTS} from './part-library.js';
import {PART_DEFS} from './components.js';
import {HAL_GUIDES,halGuideFor,wiringBoard} from './hal-examples.js';
import {getBoard,DEFAULT_BOARD_ID} from './boards.js';
import {activeBoard} from './pins.js';
import {rustExact,rustTable} from './rust-core.js';

const {recipes,help}=rustTable('device_docs_tables');
/** Device type → id of its example. */
export const DEVICE_RECIPES=recipes;
/** What each HAL function does, in a sentence. */
export const API_HELP=help;
const isF1=boardId=>getBoard(boardId)?.mcuFamily==='STM32F103RB';
/** The device's example as a recipe, ported to the board when it is not the NUCLEO-F446RE. */
export const recipeFor=(type,boardId)=>rustExact('device_recipe',type,isF1(boardId),activeBoard(),wiringBoard());
/** The nets an example needs, each as the ids of its header pins and terminals. */
export const expectedNets=sample=>rustExact('device_nets',sample,activeBoard());
// Docs of a device on the project's board: the ported example, its pins and guide, and that family's ST sources.
export function deviceDocs(type,boardId=DEFAULT_BOARD_ID){
 const board=getBoard(boardId)??getBoard(DEFAULT_BOARD_ID),f1=isF1(board.id),{sample,part,wiring,calls}=rustExact('device_docs',type,f1,activeBoard(),wiringBoard());
 const name=type==='board'?board.name:ALL_PARTS.find(p=>p.type===type)?.name||'빵판';
 return {type,name,overview:PART_DEFS[type]?.help||({board:board.mcuFamily+' 보드의 GPIO·ADC·타이머·통신 장치를 학습합니다.',resistor:'전류를 제한하거나 분압을 만드는 수동 소자입니다. 이 예제는 두 저항의 분압을 ADC로 측정합니다.',led:'애노드와 캐소드 방향을 구분하고 직렬 저항으로 전류를 제한합니다.',button:'같은 쪽 두 핀은 내부 연결입니다. 누르면 양쪽 접점이 연결됩니다.',lcd:'HD44780 호환 16×2 문자 LCD입니다. 4비트 인터페이스와 초기화 시퀀스를 사용합니다.',breadboard:'같은 행의 a~e, f~j가 각각 연결되며 중앙 홈을 사이에 두고 분리됩니다. 전원 레일은 별도 연결합니다.'}[type])||name,
  guide:(type==='pir'||type==='ref_pir_3')?'PIR 5V/GND, OUT→PA10 · main에서 입력 변화를 폴링하여 감지 상태를 출력합니다. 짧은 펄스는 놓칠 수 있습니다.':halGuideFor(DEVICE_RECIPES[type],board.id)||HAL_GUIDES[DEVICE_RECIPES[type]],
  sample,part,wiring,functions:calls.map(name=>({name,description:API_HELP[name]||name+' 호출의 인수와 반환값을 아래 코드 및 ST HAL 헤더에서 확인하세요.'})),
  source:`https://github.com/STMicroelectronics/stm32${f1?'f1':'f4'}xx-hal-driver/tree/master/Inc`,
  bareSource:f1?'https://github.com/STMicroelectronics/cmsis-device-f1/blob/master/Include/stm32f103xb.h':'https://github.com/STMicroelectronics/cmsis-device-f4/blob/master/Include/stm32f446xx.h'};
}
/** Register-level operations for a configuration: [{id, name, description, code}]. */
export const registerCards=(config,type,sample)=>rustExact('device_register_cards',config,type,sample);
/** The code of one of them with its helpers expanded in place. */
export const registerText=code=>rustExact('device_register_text',code);
/** A description with the pins and peripherals an applied example has in the project. */
export function deviceDescriptionText(text,binding){
 return text.replace(/\b(?:P[A-H]\d+|TIM\d+|USART\d+|UART\d+|ADC\d+|I2C\d+|SPI\d+)\b/g,name=>binding?.pins[name]||binding?.peripherals[name]||name);
}
/** The code of an example (of one HAL function of it, unless `api` is 'all'), with the pins and handles it has in the
 *  project when it is applied. Nothing is allocated and no circuit changes. */
export const deviceExamplePreview=(project,type,{api='all',binding,part}={})=>rustExact('device_preview',project.mcu,type,api,binding,part?.address,activeBoard(),wiringBoard());
