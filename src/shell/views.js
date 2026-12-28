// The views of the side bar, and the regions of the window with the unit each one shows at first.
export const VIEWS=[
 {id:'explorer',label:'탐색기'},
 {id:'parts',label:'부품'},
 {id:'examples',label:'예제',hint:'회로·코드·핀 설정을 예제 프로젝트로 교체'},
 {id:'board',label:'보드 · 핀 설정'},
 {id:'debug',label:'실행 및 디버그'},
 {id:'docs',label:'장치 Docs',hint:'선택한 장치의 설명과 코드를 현재 프로젝트에 추가'}
];
export const HIDDEN_VIEWS=[{id:'settings',label:'설정'},{id:'keybindings',label:'단축키 설정'}];
// Dock: five regions of the window and the unit each one shows. A unit's header grip is dragged onto another region to swap them.
export const DOCK_REGIONS=['sidebar','group-code','group-circuit','bottom-panel','auxbar'];
export const DOCK_HOME={sidebar:'sidebar','group-code':'code','group-circuit':'circuit','bottom-panel':'panel',auxbar:'aux'};
