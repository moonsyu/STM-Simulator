// The connected NUCLEO boards as run targets. Puts on ide: selectBoard, refreshBoards, pickBoard.
import {$} from '../common.js';
import {projectBoard} from '../boards.js';

export function setupBoards(ide){
 const {o,api}=ide;
 // Each connected NUCLEO is its own run target: "NUCLEO-F446RE (COM5)". The pick is the ST-LINK serial OpenOCD uses.
 let boardsAt=0;
 function selectBoard(){const select=$('native-target'),value=select.value;if(value!=='arm')return;const option=[...select.options].find(o=>o.value===value&&o.dataset.serial&&o.dataset.serial===ide.connection.serial)||[...select.options].find(o=>o.value===value);if(option)option.selected=true;}
 function renderBoards(){
  const select=$('native-target'),was=select.value,anchor=[...select.options].find(o=>o.value==='host');
  for(const o of [...select.options])if(o.value==='arm')o.remove();
  const options=ide.boards.length?ide.boards.map(b=>{const jl=b.probe==='jlink',o=new Option(jl?`${b.board} (J-Link ${b.serial})`:`${b.board||'ST-LINK'} (${b.port||b.serial.slice(-8)})`,'arm');o.dataset.serial=b.serial;o.dataset.probe=jl?'jlink':'stlink';o.title=jl?`J-Link OB ${b.serial} · SEGGER J-Link 소프트웨어로 기록·디버그`:`ST-LINK ${b.serial}`;return o;}):[Object.assign(new Option('실물 보드 (연결 안 됨)','arm'),{title:'NUCLEO 보드(ST-LINK)나 FPB-RA6E1(J-Link)을 USB로 연결하면 이름과 포트가 표시됩니다.'})];
  for(const o of options)select.insertBefore(o,anchor);
  if(was==='arm'){select.value=was;selectBoard();}
  adoptNewBoard();
  select.dispatchEvent(new Event('boards'));ide.renderRunTargets();
 }
 // A NUCLEO that was not connected before (or at start-up) becomes the run target, the project's kind of board first,
 // unless something is running. A board of another kind is chosen too and the log says to change the project board
 // (programming checks the board). Choosing another target afterwards sticks until a board is plugged in again.
 let knownSerials=null;
 function adoptNewBoard(){
  const fresh=ide.boards.filter(b=>!knownSerials?.has(b.serial));knownSerials=new Set(ide.boards.map(b=>b.serial));
  if(!fresh.length||$('native-target').disabled||ide.config().target==='arm')return;
  const project=projectBoard(o.getProject()),want=project?.name?.toUpperCase(),board=fresh.find(b=>b.board?.toUpperCase()===want)??fresh[0];
  const option=[...$('native-target').options].find(x=>x.value==='arm'&&x.dataset.serial===board.serial);if(!option)return;
  option.selected=true;ide.change();const other=board.board&&want&&board.board.toUpperCase()!==want;
  o.log(`실물 보드 ${board.board||'ST-LINK'}${board.port?` (${board.port})`:''}가 연결되어 실행 대상을 실물 보드로 바꿨습니다. ${other?`프로젝트 보드는 ${project.name}이므로, 이 보드에 기록하려면 보드/핀 설정에서 보드를 ${board.board}로 바꾸세요. `:''}시뮬레이터는 실행 대상에서 다시 고를 수 있습니다.`);
 }
 async function refreshBoards(force=false){if(!api?.boards||(!force&&Date.now()-boardsAt<3000))return;boardsAt=Date.now();ide.boards=await api.boards().catch(()=>[]);ide.boards??=[];renderBoards();}
 function pickBoard(){const option=$('native-target').selectedOptions[0];if(option?.value!=='arm')return;ide.connection={...ide.connection,serial:option.dataset.serial||''};try{localStorage.setItem('stm32lab.debugConnection',JSON.stringify(ide.connection));}catch{}}
 for(const ev of ['focus','pointerdown'])$('native-target').addEventListener(ev,()=>void refreshBoards());window.addEventListener('focus',()=>void refreshBoards());void refreshBoards(true);
 Object.assign(ide,{selectBoard,refreshBoards,pickBoard});
}
