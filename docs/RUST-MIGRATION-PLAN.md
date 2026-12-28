# Rust 마이그레이션 계획 (기능 목록 62번)

2026-11-26 사용자 지시 "이거 프로젝트 Base 언어를 Rust로 마이그레이션 하자". 범위와 진행 방식은 사용자가 골랐다.

- **범위**: "로직 전부 Rust" — Electron과 화면(HTML·CSS·DOM을 다루는 코드)은 그대로 두고, 화면이 아닌 로직(시뮬레이션·에뮬레이터·인터프리터·코드 생성·회로 계산 등)을 모두 Rust(`rust/stm-core`, WebAssembly)로 옮긴다. JavaScript에는 화면과, Rust를 부르는 얇은 층만 남긴다.
- **진행 방식**: "모듈별로 옮기며 계속 게시" — 한 묶음씩 옮기고, 기존 시험이 통과하면 버전을 올려 게시한다. 앱은 항상 동작하는 상태로 남는다.

## 규모 (1.63.2 기준)

- `src`의 JavaScript 255개 파일, 약 6.1 MB. 이 중 `part-images.js`(부품 그림 데이터, 2.8 MB)와 화면 코드(약 0.7 MB: `app*.js`, `shell.js`, `*-ui.js`, `inspector.js`, `monitor.js`, `code-editor.js` 등)를 빼면 옮길 로직은 약 2.6 MB다.
- Rust는 9개 모듈(약 4,800줄)에서 시작한다.

## 옮기는 방법

- 옮긴 모듈의 JavaScript 파일은 지우지 않고, 같은 이름의 export로 Rust를 부르는 얇은 파일로 바꾼다. 부르는 쪽(화면, 아직 안 옮긴 모듈, 시험)은 그대로 둔다. 한 묶음의 모듈이 모두 Rust 안에서 서로를 직접 부르게 되면 그 사이의 JavaScript 파일은 화면이 쓰는 것만 남긴다.
- 경계: 설정·검증·코드 생성처럼 가끔 부르는 것은 JSON(`rustCall`), 실행 중 매번 부르는 것(CPU 명령 실행, 회로 풀이, 핀 쓰기)은 WebAssembly의 숫자 export와 공유 메모리로 한다.
- 동작은 바꾸지 않는다. 기존 단위·툴체인·E2E 시험이 그대로 통과해야 하고, 옮긴 모듈마다 cargo 시험을 둔다. 옮기면서 달라지는 점이 있으면 그 버전의 HANDOFF에 적는다.
- 옮기는 중에 들어오는 기능 요청은 지금처럼 Rust로 구현한다(고치는 기능이 아직 JavaScript이면 그 기능부터 옮긴다).

## 순서

의존하는 것이 적은 모듈부터, 화면에 가까운 쪽을 나중에 한다. 상태는 이 표와 기능 목록 59번에 적는다.

| 단계 | 묶음 | 대상(주요 파일) | 상태 |
|---|---|---|---|
| 1 | 설정 계산 | `clock-tree`, `adc-config`, `dac-config`, `rtc-config`, `timer-config`, `wdg-config`, `nvic-config`, `gpio-config`, `serial-config`, `bus-config`, `pin-tolerance`, `mcu-family`, `mcu-defaults` | 완료(1.63.4) — `clock-tree`(1.63.3), 나머지(1.63.4). `pin-tolerance`는 `ra-config`·`pins`에 기대므로 3·4단계에서 옮긴다 |
| 2 | C 소스 도구 | `c-format`, `c-symbols`, `c-struct-fields`, `c-source-edit`, `source-files`, `irq-handlers` | 완료(1.63.5) |
| 3 | 코드 생성·가져오기 | `mcu-config`, `hal-generator`, `peripheral-files`, `build-environment`, `ioc-export`, `ioc-circuit`, `firmware-import`, `ra-config`, `ra-generator`, `ra-usb-descriptor`, `ra-lpm`, `ra-data-flash` | 진행 중 — `hal-generator`, `mcu-config`의 표·검사·문제 목록(1.63.6), `peripheral-files`와 `mcu-config`의 나머지(generateHal, .ioc 가져오기, UART 콘솔)(1.63.7), `ioc-export`와 `build-environment`(1.63.8), `ra-config`(1.63.9), `ra-generator`(1.63.10). 3단계에서 옮길 것은 끝났다. `ra-usb-descriptor`(글 자료와 프로젝트에 파일을 더하는 함수)는 4단계(프로젝트)에서 함께 옮긴다. `ra-lpm`(실행 로그 클래스)과 `ra-data-flash`(에뮬레이터 버스와 메모리를 함께 쓰는 클래스)는 실행 중 상태를 가지므로 5단계(에뮬레이터)에서 엔진과 함께 옮긴다. `ioc-circuit`과 `firmware-import`는 프로젝트·회로 모듈(`project`, `boards`, `pins`, 예제 회로)에 기대므로 4단계에서 함께 옮긴다 |
| 4 | 회로 | `engine`(회로 풀이), `pins`, `components`, `breadboards`, `geometry`, `wire-router`, `wire-*`, `circuit-*`, `catalog-*`(그림 제외), `devboards`, `l298n`, `placement`, `project`, `project-overrides` | 진행 중 — `project-overrides`(1.63.11), `boards`·`device-defs`·`catalog-defs`와 자료 표(`device-catalog-data`, `part-datasheets`, `l298n`·`wireless`의 표)(1.63.12), `components`(1.63.13), `geometry`와 `pins`의 표(1.63.14), `placement`·`breadboards`(1.63.15), `devboards`(1.63.16), `project`(1.63.17), `code-reset`·`board-reset`·`firmware-import`·`ioc-circuit`·`ra-usb-descriptor`(1.63.18), `resize`·`surface-move`·`surfaces`(1.63.19), `engine`·`circuit-topology`·`catalog-topology`·`catalog-electrical`·`l298n`의 함수(1.63.20), `wire-router`·`pin-tolerance`(1.63.21), 끝점 조회(`ends.rs`)·`wire-ends`·`circuit-edit`의 상자 선택·꺾임점·붙여넣기(1.63.22). 4단계만의 일은 여기까지다 — `circuit-diagnostics`는 `irq-duplicates`(6단계)와, `catalog-model`·`connectedNet`·`copySelection`은 7단계와 함께 옮긴다. 끝점 조회는 handle 없이 호출마다 회로를 보내는 방식으로 정했다(HANDOFF 1.63.22). 4단계의 나머지는 7·8단계의 자료 모듈(`device-defs`, `catalog-defs` ← `device-catalog-data`·`part-datasheets`·`wireless`, `signals`, `sdcard`, `camera`)에 기대므로, 그 잎 모듈부터 올라가며 옮긴다(단계 번호보다 의존 순서를 따른다) |
| 5 | 에뮬레이터 | `emu/cpu`, `emu/bus`, `emu/machine`, `emu/scs`, `emu/elf`, `emu/stm32f446/*`, `emu/stm32f103/*`, `emu/ra6e1/*` | 완료(1.63.80) — ① CPU 코어·메모리·SCS·NVIC(1.63.23), ② 가운데 `elf`(1.63.24), ③-1 주변장치 모델의 틀과 RCC(F446·F103)·FLASH·PWR·SYSCFG·EXTI·DBGMCU·CRC·IWDG·WWDG(1.63.25), ③-2 타이머(1.63.26), ③-3 DAC·DMA·ADC(1.63.27, 게시는 1.63.28), ③-4 RTC·BKP와 F103의 AFIO·FLASH·DBGMCU·PWR(1.63.28), ③-5 신호 기록(1.63.29), ③-6 USART(1.63.30), ③-7 SPI(1.63.31), ③-8 I2C(1.63.32), ③-9 CAN(1.63.33), ③-10 SD 카드·SDIO(1.63.34), ③-11 DCMI·GPIO 포트·ADC 공통 레지스터(1.63.35), ③-12 칩의 스케줄러와 시간 기준(1.63.36), ③-13 RA6E1의 ELC·AGT·워치독·GPT·ADC12·DTC(1.63.37), ③-14 RA6E1의 DMAC·RTC·SCI·RSPI(1.63.38, 게시는 1.63.39), ③-15 RA6E1의 RIIC·플래시 시퀀서(1.63.39), ③-16 RA6E1의 CAN(1.63.40), ③-17 RA6E1의 USBFS와 그 PC(1.63.50), ③-18 RA6E1 칩의 자체 블록 — 시스템·ICU·포트·레지스터 파일(1.63.55), ③-19 RA6E1의 저전력 모델(1.63.56), ④-1 코어가 주변장치 레지스터를 Rust 버스에서 바로 읽고 쓴다(1.63.57), ④-2 모델의 예약 이벤트·시각·클록을 Rust에서(1.63.58), ④-3 `machine.run`의 조각 루프(1.63.59), ④-4 칩의 인터럽트 선 묶음과 타이머가 묻는 것(1.63.60). 디버거(단계 실행의 판단, 폴트 설명)는 7단계 ⑦에서 옮겼고, 나머지는 7단계의 경계에 따라 JavaScript에 둔다. 2026-12-14에 적은 남은 것: RA6E1의 데이터 플래시는 6단계(인터프리터도 쓴다)와 함께, `machine.js`의 나머지(잠듦·리셋 처리, 단계 실행, 세미호스팅, 폴트 설명)·버스의 JavaScript 쪽 길·세 칩의 본체는 7단계와 함께 — 이벤트·장치·리셋·바깥 연결이 JavaScript 객체(세션의 콜백, 면)에 묶여 있어 지금 옮기면 호출마다 경계를 넘는다. 그 전에 적은 것: ④-4 칩의 인터럽트·DMA 묶음과 RA6E1의 버스. 그 전에 적은 것: ③ RA6E1의 나머지(버스와 데이터 플래시 → 칩 본체; 2026-12-14에 본 것 — RA6E1의 버스는 공용 `Bus`를 잇는 같은 구조라 장치 찾기는 마지막 단계와 함께 옮기고, 먼저 옮길 수 있는 것은 데이터 플래시·옵션 메모리다. 데이터 플래시 저장소 `ra-data-flash.js`는 인터프리터·프로젝트 파일·설정 화면도 쓰므로 경계를 먼저 정한다), 그 뒤 계열별 칩(`soc`)·`machine`의 실행 루프·`Bus`의 장치 찾기 |
| 6 | 인터프리터 | `runtime`, `hal`, `hal-*`(타이머·DMA·RTC·저장장치 등), `fsp-interp`, `fsp-*` | 완료(1.63.77) — ① C 파서 `parser`(1.63.61; `c-types`의 계산은 파서용으로 Rust에도 두었고 실행기와 함께 합친다). ② 전처리기(`hal-source`의 세 함수)와 `irq-duplicates`(1.63.62). ③ `hal-source`의 표·`compileHal`과 `c-inline`(1.63.63). ④ 실행기(`runtime`의 프로그램 실행, `c-expression-type`; 1.63.64 — 값은 Rust에 있고 어댑터에는 같은 모양의 얼굴 객체를 준다). ⑤ C 라이브러리 `hal-stdio`(1.63.65). ⑥ `hal-memory`, ⑦ `hal-nvic`(1.63.66). ⑧ `hal-wdg`와 Rust 쪽 어댑터의 통로(1.63.67). ⑨ `hal-rtc`(1.63.68). ⑩ `hal-timers`(1.63.69). ⑪ `hal-dma`의 전송 엔진(1.63.70; 주변장치 경로는 7단계에 버스와 함께). ⑫ `hal-dac`, ⑬ `hal-usart`(1.63.71; 프레임의 파형과 부품은 7단계에 버스와 함께), ⑭ `hal-can`(1.63.71). ⑮ `hal-dcmi`, ⑯ `sdcard`·`hal-storage`(1.63.72). ⑰ `hal`의 GPIO·클록·ADC·표준 함수, ⑱ `hal`의 UART·I2C·SPI(1.63.73). ⑲ `hal`의 초기화 검사·인터럽트 대기열·표준 입출력 훅·PWM DMA(1.63.74; STM32 HAL 어댑터의 끝), ⑳ FSP 대리 헤더와 프로젝트 컴파일(1.63.75), ㉑㉒ FSP의 데이터 플래시·CAN·USB 드라이버(1.63.76), ㉓ FSP 어댑터의 나머지, ㉔ `c-types` 삭제(1.63.77). 6단계 완료. `runtime.js`에 남은 일정·아두이노 함수와 어댑터의 껍데기(핀·버스)는 세션과 함께 7단계. 처음 계획: 인터프리터의 앞 단계인 `parser`, `c-types`, `c-expression-type`, `hal-source`, `c-inline`, `irq-duplicates`도 여기서 옮긴다(실행 중 연산마다 불리는 코드라 인터프리터와 떨어뜨리면 느려진다) |
| 7 | 세션·부품 모델 | `session`, `firmware-session`, `buses`, `device-buses`, `signals`, `wireless`, `sdcard`, `lcd`, `ds3231`, `sensors`, `camera`(계산), `logic-analyzer`(계산), `variable-graph`, `trace`, `debug-tools` | 완료(1.63.80) — ① 신호 기록기·파형·디코더·잡음 `signals`(`60f116c`), ② I²C·SPI 부품 `device-buses`·`catalog-buses`·`lcd`·`ds3231`(`3c2dd98`), ③ 시간을 두고 회로를 보는 부품 `sensors`·`passive-buzzer`·`device-motion`·`catalog-motion`·`catalog-singlewire`와 `button-bounce`(`e7d1ff2`)(①~③ 1.63.78), ④ `trace`·`variable-graph`(기록)·`debug-tools`(`3d047c0`), ⑤ `buses`(`330670c`), ⑥ `wireless`·`can-bus`·`catalog-peripherals`(`e9730e9`)(④~⑥ 1.63.79), ⑦ `catalog-model`과 ELF 디버거(`c318ff2`), `runtime`의 아두이노 함수·예약 이벤트·핀 인터럽트(`5f9d34b`), `stm32-boards`·`session`·`firmware-session`의 계산과 HAL 상수(`e63544b`)(1.63.80). 7단계에서 정한 경계: 계산은 Rust로 옮기고, Rust 부분끼리 또는 화면과 이어 주는 콜백·객체는 JavaScript에 둔다. JavaScript로 남는 것: `runtime`의 실행 흐름(제너레이터)과 `gpio` 객체, 세션의 반복 실행, `stm32-boards`의 드라이버 연결, `machine.js`의 예약 이벤트 호출·리셋·세미호스팅 출력과 세 칩의 조립(`soc.js`), 화면인 `logic-analyzer`·`buzzer-audio`·그래프의 SVG |
| 8 | 예제·부품 자료 | `*-examples`, `example-*`(배치·배선), `device-*`(Docs·예제), `part-datasheets`, `device-catalog-data`, `update-log-data` | 완료(1.63.82) — ① 빵판 배치·전선 경로·부품 모델(`a7273f1`), ② 예제의 회로·코드와 ③ F103 이식(`20bbaed`)(1.63.81). 예제는 `rust/stm-core/src/data/examples/*.json`의 자료로 적고 `examples/`가 조립한다. `device-catalog-data`·`part-datasheets`의 표는 4단계(1.63.12)에서 옮겼다. `update-log-data`는 화면에 보이는 글이라 JavaScript 자료로 둔다. ④ Docs 도구(`docs/`)와 `ra-assistance`(`0e8c9d4`), ⑤ 남아 있던 계산인 `circuit-diagnostics`와 `camera`(`3202984`)(1.63.82) |
| 9 | 데스크톱 쪽 로직 | `desktop/*.cjs`(빌드·디버그 도구 실행, 작업 공간, 도구 설치, 진단, 업데이트) | 완료(1.64.0) — `rust/stm-desktop`. 기능 목록 59번(Tauri 전환)과 함께 했다([TAURI-PLAN.md](TAURI-PLAN.md)) |

남기는 것(화면): `app*.js`, `shell.js`, `*-ui.js`, `inspector.js`, `monitor.js`, `code-editor.js`, `editor-search.js`, `render.js`·`part-render.js`·`part-art.js`·`catalog-render.js`(캔버스·SVG 그리기), `popout.js`, `file-drop.js`, `keybindings.js`, 테마, `part-images.js`(그림 데이터), Electron 주 프로세스의 창·메뉴·파일 대화상자.

## 4단계부터의 경계(호출 방식)

1~3단계는 "설정이 바뀔 때 한 번" 부르는 코드라 JSON으로 주고받아도 됐다. 4단계부터는 자주 불리는 코드가 섞여 있어 호출 방식을 셋으로 나눈다(2026-11-27 구현 세션이 정함).

| 불리는 빈도 | 예 | 방식 |
|---|---|---|
| 편집할 때 한 번 | 보드 표·검색, 프로젝트 검사(`project`), 배선 위상(`circuit-topology`), 자동 배선(`wire-router`), 부품 놓기(`placement`), 회로 진단, 가져오기(`firmware-import`, `ioc-circuit`) | 지금처럼 JSON(`rustFn`·`rustExact`), 표는 `rustTable` |
| 그릴 때마다(프레임·부품마다) | `geometry`의 행렬·좌표 함수, `wire-path`, `pins`의 좌표 조회 | 숫자만 오가는 WebAssembly export(`duty`처럼). 답이 여러 숫자면 공유 메모리의 `Float64Array`에 써서 읽는다. JSON을 거치지 않는다 |
| 시뮬레이션 단계마다 | 회로 풀이(`engine`의 `solveCircuit`), 이후 5~7단계의 에뮬레이터·인터프리터·부품 모델 | Rust 쪽에 상태를 둔다: 프로젝트를 한 번 올려 핸들을 받고(`circuit_load`), 단계마다 바뀐 값(GPIO, 눌린 버튼, 시간)만 숫자로 넘겨 풀고, 결과는 필요한 것만 읽는다(전압·전류 조회). 단계마다 프로젝트 전체를 JSON으로 보내지 않는다 |

- 순서: ① 표와 편집 때 계산(`boards`, `pins`·`components`·`breadboards`·`devboards`의 표와 검사, `project`, `project-overrides`, `placement`, `circuit-topology`, `firmware-import`, `ioc-circuit`, `ra-usb-descriptor`) → ② 그리기용 숫자 함수(`geometry`, `wire-path`, `wire-ends`) → ③ 회로 풀이(`engine`, `l298n`, `catalog-electrical`·`catalog-model`, 상태를 Rust에 둠) → ④ 자동 배선·회로 편집·진단.
- ③은 풀이 결과 객체(`voltage(key)` 같은 함수를 가진 객체)를 쓰는 곳이 많다. JavaScript 층이 같은 모양의 객체를 주되, 그 함수들이 Rust의 핸들에서 값을 읽게 한다.
- 결과 같음 비교(63번 ③)는 ②③에도 같은 방법을 쓴다: 옮기기 전 함수와 같은 입력으로 불러 숫자까지 같은지 본다(부동소수 연산 순서를 그대로 옮긴다).
- 시간 측정: ②③은 옮기기 전후의 호출 시간을 재서 느려지지 않았는지 VERIFICATION에 적는다(61번의 기준선이 된다).

### 숫자를 옮길 때 지킬 것 (1.63.12~1.63.14에서 확인)

- 초월 함수(`pow`, `exp`, `sin`, `cos`, `tan`, `atan`, `atan2`, `hypot` …)는 `jsmath.rs`의 것을 쓴다. WebAssembly에서는 호스트의 `Math` 함수다. Rust 표준 라이브러리의 것은 V8과 마지막 자리가 다를 때가 있다.
- 사칙연산은 JavaScript와 같은 순서로 쓴다(IEEE 754라 같은 순서면 같은 답). `Math.round`(반은 위로), `Math.min`·`Math.max`(NaN이면 NaN), `%`(부호는 나뉘는 수), `toFixed`는 Rust의 것과 규칙이 달라 따로 쓴 함수를 쓴다(`raconfig::js_round`·`to_fixed3`, `geom`의 `least`·`most`).
- JSON으로 받는 소수는 `serde_json`의 `float_roundtrip`이 켜져 있어야 JavaScript의 값과 정확히 같다(1.63.14에서 켬).
- 숫자를 글로 찍을 때는 `mcu::js_number`(JavaScript의 `Number::toString` 규칙).
- NaN·Infinity·undefined는 JSON에 실리지 않는다. 구별해야 하는 호출은 `rustExact`를 쓴다.
- 그릴 때·풀 때마다 불리는 함수는 `rustNumber`(숫자 export)로 내거나, 부품 객체별로 답을 기억한다(`components.js`의 `shape`). Rust 호출의 고정 비용은 약 3 µs, WebAssembly 안에서 serde 객체를 많이 만들면 느리다(숫자 목록으로 보낸다).

### 남은 4단계 모듈의 설계 메모 (2026-11-27)

- `pins.js`: 헤더 핀·브레드보드 구멍 표와 보드별 차이는 Rust가 만든다. `PINS`·`GPIO_PINS`(제자리에서 바뀌는 배열), `PIN_BY_ID`·`HOLE_BY_ID`(Map), `BOARD`(보드에 맞춰 크기가 바뀜), `setActiveBoard`는 여러 화면 모듈이 객체 그대로 잡고 있어 JavaScript 층이 껍데기를 유지한다. 브레드보드 부품의 구멍 좌표(400·830개)는 부품 상태별로 Rust에 한 번 물어 숫자 목록으로 받는다.
- `endpointInfo`·`holeInfo`·`endpoints`처럼 "프로젝트의 부품 목록 + id"로 찾는 함수와 회로 풀이(`engine`)는 호출마다 프로젝트를 JSON으로 넘길 수 없다. Rust 쪽에 회로(부품·전선·표면)를 올려 두고 핸들로 묻는 구조가 필요하다. JavaScript의 프로젝트 객체는 화면 곳곳에서 제자리에서 고쳐지므로, "언제 다시 올릴지"를 정하는 것이 핵심이다: 편집 동작이 끝나는 지점(app-core의 변경 알림)에서 한 번 올리고, 그 사이의 조회는 올려 둔 것을 쓴다. 이 구조는 `project.js`(검사) → `pins`의 조회 → `circuit-topology` → `engine` 순으로 같은 핸들 위에 쌓는다.
- `l298n`의 함수, `button-bounce`, `wireless`의 클래스는 회로 풀이·세션과 한 몸이라 그때 함께 옮긴다.

## 5단계(에뮬레이터)의 경계 (2026-12-07 구현 세션이 정함)

규모: `src/emu` 44개 파일 약 0.58 MB. `cpu.js`(2,210줄: Thumb/Thumb-2, DSP, FPv4-SP, 예외 모델), `bus.js`(383줄), `scs.js`(646줄: NVIC·SysTick·SCB), `machine.js`(601줄)가 중심이고, 나머지는 계열별 주변장치 모델이다. 주변장치 모델은 `cpu`·`bus`·`machine`의 필드를 직접 읽고 쓴다.

- **묶는 단위**: CPU, 메모리(Flash·SRAM·ROM), SCS(NVIC·SysTick·SCB)는 한 번에 옮긴다. 명령마다 메모리를 읽고 예외 진입 때 NVIC 우선순위를 보므로, 이 셋 사이에 WebAssembly 경계가 있으면 느려진다.
- **상태는 Rust에**: 레지스터·플래그·FP 레지스터·사이클 수와 메모리는 WebAssembly 메모리에 둔다. JavaScript의 `Cpu`·`Bus`는 같은 이름의 필드를 가진 껍데기로 남기고, 필드는 그 메모리를 보는 TypedArray(`cpu.r`, `bus.flash`, `bus.sram` …)나 숫자 export를 부르는 getter/setter로 바꾼다 — 주변장치 모델·디버거·세션은 그대로 둔다. WebAssembly 메모리가 자라면 TypedArray가 끊기므로, 에뮬레이터의 메모리는 기계를 만들 때 한 번 잡고 보기는 getter가 그때그때 만든다.
- **실행**: `cpu.run(endCycles)`는 Rust의 한 번 호출이다. 멈춘 이유(STOP)와 사이클 수를 숫자로 답한다.
- **주변장치 접근**: Flash·SRAM·ROM 밖의 주소는 Rust가 가져온 함수(`emu.read(addr, size)`, `emu.write(addr, value, size)`)로 JavaScript의 `Bus`에 묻는다. `Bus`의 장치 찾기(pages·large)와 `onDeviceAccess`는 주변장치를 옮길 때까지 JavaScript에 남는다. 버스 오류(`BusFaultSignal`)는 예외 대신 상태 값으로 돌려준다.
- **CPU가 부르는 것**: `onBkpt`, `machine`의 세미호스팅·정지 요청처럼 JavaScript로 나가는 호출도 가져온 함수로 한다. 중단점 집합은 Rust 쪽에 둔다.
- **순서**: ① CPU·메모리·SCS → ② `machine`·`elf` → ③ 계열별 주변장치(F446 → F103 → RA6E1), 장치 하나씩 Rust로 옮기며 그 장치의 주소 범위는 Rust 안에서 처리한다. ①이 끝나기 전에는 게시하지 않는다(중간 상태는 느리다).
- **확인**: `tests/emu`(ELF 고정 결과, CPU 단위, SCS, machine), `tests/firmware`, toolchain 묶음(CI)이 그대로 통과해야 한다. `cpu-perf.test.js`로 옮기기 전후 속도를 적는다. 3단계에서 미뤄 둔 `ra-lpm`·`ra-data-flash`는 ③에서 함께 옮긴다.

### 5단계 ③의 남은 묶음: 신호 기록과 통신 장치 (2026-12-07, 1.63.28 뒤에 본 것)

- 남은 F446·F103 모델: `signals.js`(신호선 `Line`, 잡음, UART·I2C·SPI 해석, `UartReceiver`), `usart.js`, `i2c.js`, `spi.js`, `can.js`, `sdio.js`·`sdcard.js`·`fat.js`, `dcmi.js`, `gpio.js`(F446·F103), `AdcCommon`, 그리고 칩(`soc.js`)·`machine.js`·`Bus`의 장치 찾기.
- 통신 장치는 신호 기록에 얽혀 있다: USART의 송신은 `signals.uartFrame`으로 선에 파형을 쓰고, 수신은 `UartReceiver`가 선들의 파형을 읽어 해석한다. 선(`Line`) 객체는 세션(`firmware-session.js`)이 이름으로 만들고(`vcp`, `uart:부품`, `peer:…`), `lineSources(pin)`으로 다른 선들을 골라 돌려주며, 로직 분석기 화면이 `edges`를 읽는다. 선의 동일성(`lines.includes(line)`)으로 비교한다.
- 그래서 이 묶음의 순서: ① 신호 기록을 먼저 옮긴다 — 선의 자료(가장자리 목록)와 계산(넣기, 수준 찾기, 구동·잡음, UART 프레임, 해석 세 가지, `sampleUartFrame`)을 Rust에 두고, JavaScript의 `Line`·`Signals`는 이름·동일성·덧붙은 필드(`protocol`, `rx`, `uart`)를 쥔 껍데기로 남긴다(`edges`는 읽을 때 만들어 주고, 대입은 자르기로 받는다). `UartReceiver`는 `sources()`·`config()`·`onFrame`이 세션의 클로저라 선 번호 목록을 넘겨받는 식으로 옮긴다. ② 그 위에서 USART → SPI → I2C(주변 장치 객체 `i2cBus`·`spiTransfer`는 `_face`로 묻는다) → CAN → SDIO(카드·FAT 포함) → DCMI. ③ GPIO와 `AdcCommon`, 칩, 실행 루프.
- 껍데기에 남겨야 하는 멤버(세션·다른 보드 연결·시험이 읽는다): USART의 `baud()`·`txEnabled()`·`rxEnabled()`·`rxPins()`·`txPins()`·`frameBits()`·`parity()`·`stopBits()`·`stats`, I2C의 `slaveListens()`·`pins()`, SPI의 `slaveSelected()`·`pins()`, 그리고 `tests/toolchain`이 읽는 것(묶음마다 먼저 찾는다 — 1.63.27의 실패).

### 5단계 ③(주변장치와 machine)을 시작하기 전에 본 것 (2026-12-07)

> 2026-12-07 고침(1.63.25): 아래 ①(장치 등록·찾기부터)의 순서를 바꿨다. 장치가 JavaScript인 동안 등록·찾기와 장치별 시각을 Rust로 옮기면 접근과 시간 조각마다 경계를 한 번 더 넘을 뿐이라, **장치 모델을 먼저** 하나씩 Rust 객체로 옮기고(JavaScript 클래스는 껍데기, 칩에 묻는 것은 가져온 함수 `emu.soc` 하나), 한 계열의 장치가 다 옮겨지면 칩(`soc`: 시간축·스케줄러·인터럽트 묶음·핀 경로)과 `machine`의 조각 루프·`Bus`의 장치 찾기를 옮긴다. 묶음 순서: RCC·시스템 블록(1.63.25) → GPIO·AFIO·F103의 FLASH/PWR/DBGMCU·RTC → 타이머 → DMA·ADC·DAC → USART·SPI·I2C·CAN·SDIO·DCMI → F446·F103의 칩 → RA6E1.

- 지금의 실행: `machine.run`이 64사이클(`sliceCycles`)마다 `cpu.run`(Rust 한 번 호출)을 부르고, 돌아오면 `syncAll`로 모든 장치의 `tick(지난 사이클)`을 부른 뒤 예약된 이벤트(`schedule`의 JavaScript 함수)를 실행한다. 장치 레지스터 접근은 Rust → 가져온 함수 → `bus.slowRead`·`slowWrite` → `onDeviceAccess`(그 장치만 지금까지 진행) → 장치의 `read`·`write`다.
- 그래서 남은 경계 비용은 두 가지다: 조각마다의 Rust 호출과 `syncAll`, 장치 접근마다의 왕복. 장치를 하나씩 Rust로 옮겨도 `syncAll`과 이벤트가 JavaScript에 있는 동안에는 조각 루프가 JavaScript에 남는다.
- 순서(정한 것): ① 장치 등록과 찾기(`Bus`의 pages·large, 비트밴드, 시스템 메모리 읽기)와 장치별 "마지막으로 진행한 사이클"을 Rust로 — 장치는 "Rust 장치"이거나 "JavaScript 장치(가져온 함수로 부름)"다. ② 시간만으로 도는 장치부터 Rust 장치로(RCC·SYSCFG·PWR 같은 레지스터 보관형 → 타이머 → DMA·ADC·DAC → 통신 장치). 바깥(핀, 신호, UART 글자)과 닿는 곳은 장치마다 가져온 함수 하나로 모은다. ③ 장치가 다 옮겨진 계열부터 조각 루프와 이벤트를 Rust로 옮긴다(이벤트는 "사이클 + 장치 + 번호"로 바꾼다 — 지금은 JavaScript 함수다).
- 장치 모델은 계열별로 44개 파일, 약 0.45 MB다(F446 16개, F103 6개, RA6E1 17개와 공용). 장치마다 옮기기 전 모델과 같은 레지스터 접근·시간 진행을 무작위로 주고 상태와 바깥 호출을 비교한다(CPU 코어와 같은 방법).

## 확인할 것

- 실행 중 경로(5~7단계)는 옮긴 뒤 속도를 잰다 — WebAssembly 경계를 넘는 횟수가 많으면 오히려 느려지므로, 한 프레임의 일을 한 번의 호출로 묶는다.
- `src/rust/stm-core.wasm.js`의 WebAssembly 크기: 1.63.3 약 0.43 MB → 1.63.4 약 0.72 MB(표를 `json!`으로 만드는 코드와 preserve_order가 늘린다). → 1.63.5 약 0.92 MB(정규식 엔진 regex-lite 포함) → 1.63.6 약 1.14 MB → 1.63.7 약 1.27 MB → 1.63.8 약 1.42 MB → 1.63.9 약 1.62 MB → 1.63.10 약 1.82 MB → 1.63.11 약 1.84 MB → 1.63.12 약 2.02 MB(자료 표 JSON 약 130 KB 포함) → 1.63.13 약 2.05 MB → 1.63.14 약 2.12 MB → 1.63.15 약 2.16 MB → 1.63.16 약 2.18 MB → 1.63.17 약 2.31 MB → 1.63.18 약 2.41 MB → 1.63.19 약 2.44 MB → 1.63.20 약 2.58 MB → 1.63.21 약 2.64 MB → 1.63.22 약 2.72 MB → 1.63.23 약 2.83 MB → 1.63.24 약 2.89 MB → 1.63.25 약 2.91 MB → 1.63.26 약 2.93 MB → 1.63.27 약 2.96 MB → 1.63.28 약 2.97 MB → 1.63.29 약 2.98 MB → 1.63.30 약 2.99 MB → 1.63.31 약 2.99 MB → 1.63.32 약 3.00 MB → 1.63.33 약 3.00 MB → 1.63.34 약 3.03 MB → 1.63.35 약 3.03 MB → 1.63.36 약 3.04 MB → 1.63.37 약 3.06 MB → 1.63.38 약 3.07 MB → 1.63.39 약 3.09 MB → 1.63.40 약 3.11 MB(64번의 설정 찾기 포함). 61번(최적화)에서 줄일 곳으로 적어 둔다.
