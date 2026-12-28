# 코드 지도

기능마다 코드가 어디 있는지와, 그 코드를 만든 커밋을 적은 지도입니다. `node scripts/build-codemap.mjs`가 아래 영역 정의와 git 이력에서 만듭니다(손으로 고치지 않습니다 — 영역의 설명·파일은 그 스크립트의 `AREAS`에서 고칩니다).

## 읽는 법

- 기능이 어디 있는지: 아래에서 영역을 찾아 "파일"을 봅니다.
- 무엇을 어떻게 바꿨는지: "처음"·"최근 변경"의 커밋 번호로 `git show <번호>`를 봅니다(바뀐 줄과, 메시지의 바뀐 파일·이유·검증).
- 한 파일의 모든 변경: `git log --oneline -- <파일>`.
- 버전 순으로 보기: [CODEMAP-HISTORY.md](CODEMAP-HISTORY.md) (버전마다 커밋 목록).
- 기능 번호(예: 64번)는 [FEATURES.md](FEATURES.md)의 번호입니다. 버전별 구조 설명은 [HANDOFF.md](../HANDOFF.md)에 있습니다.

## 영역

### 회로 편집기: 캔버스·부품 배치·배선

- 하는 일: 부품을 놓고 옮기고 돌리는 일, 핀 좌표, 전선 그리기·자동 경로, 브레드보드, 화면 그리기. 좌표·배치·경로 계산은 Rust.
- 파일: `src/app.js`, `src/app-*`, `src/components.js`, `src/render.js`, `src/part-render.js`, `src/part-controls.js`, `src/placement.js`, `src/pins.js`, `src/geometry.js`, `src/circuit-edit.js`, `src/wire-*`, `src/surfaces.js`, `src/surface-move.js`, `src/resize.js`, `src/resize-apply.js`, `src/canvas-*`, `src/breadboards.js`, `src/inspector.js`, `src/common.js`, `src/style.css`, `src/interaction.css`, `rust/stm-core/src/geom.rs`, `rust/stm-core/src/pins.rs`, `rust/stm-core/src/place.rs`, `rust/stm-core/src/edit.rs`, `rust/stm-core/src/cedit.rs`, `rust/stm-core/src/route.rs`, `rust/stm-core/src/ends.rs`
- 시험·문서: tests/unit, tests/e2e (shell·canvas·wire)
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `60c8055` 1.65.0 모듈화(60번): 시작 파일(app.js)이 갖던 공용 객체를 app-ui.js로 · `a2169ee` 1.65.0 모듈화(60번): 코드 화면(ide-ui.js)을 역할별 파일로 · `a7273f1` 1.63.81 Rust 이전(62번) 8단계 ①: 예제 회로의 빵판 배치와 전선 경로를 Rust로 · `c318ff2` 1.63.80 Rust 이전(62번) 7단계 ⑦-1: 부품 카탈로그의 시뮬레이터 모델과 ELF …
- 이력: 커밋 186개, 버전 114개(0.3.2 ~ 1.66.0). 전부 보기: `git log --oneline -- src/app.js src/app- src/components.js`

### 회로 해석: 전기 계산·진단·핀 경고

- 하는 일: 넷 묶기와 전압·전류 계산, 회로 진단 문구, 5 V 비허용 핀 경고(5번), 빠르게 토글하는 핀의 평균 밝기(57번). 계산은 Rust.
- 파일: `src/engine.js`, `src/circuit-diagnostics.js`, `rust/stm-core/src/cdiag.rs`, `src/catalog-topology.js`, `src/pin-tolerance.js`, `src/pin-duty.js`, `src/diagnostics.js`, `rust/stm-core/src/circuit.rs`, `rust/stm-core/src/circuit/*`, `rust/stm-core/src/tolerance.rs`, `rust/stm-core/src/duty.rs`
- 시험·문서: tests/unit (engine·circuit·tolerance), tests/fixtures/moved
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `8a83fae` 1.66.0 최적화(61번) ②: 회로 풀이 — 같은 상태는 다시 보내지도 풀지도 않게 · `3c4c6cd` 1.65.0 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `3202984` 1.63.82 Rust 이전(62번) 8단계 ⑤: 회로 진단과 카메라의 화면·센서 바이트를 Ru… · `bfc17bf` 1.63.21 Rust 마이그레이션 4단계(62번): 자동 배선(wire-router)과 핀 허… · `66823d3` 1.63.20 Rust 마이그레이션 4단계(62번): 회로의 넷 구성과 풀이(engine)를 R…
- 이력: 커밋 33개, 버전 30개(0.3.2 ~ 1.66.0). 전부 보기: `git log --oneline -- src/engine.js src/circuit-diagnostics.js rust/stm-core/src/cdiag.rs`

### 프로젝트 파일: 저장·열기·검증·가져오기

- 하는 일: 프로젝트 폴더(68번: 시작 화면·최근 목록·폴더 자동 저장, 69번: 회로 파일 여러 개 가져오기 `adoptFiles`·가져온 폴더 기억 `importFolder` — `project-folder-ui.js`, `app-core.js`의 `saveFolderNow`, 데스크톱 쪽은 `rust/stm-desktop/src/projects.rs`·`workspace.rs`), .stm32lab 프로젝트의 형식과 검증, 소스 파일 목록, 펌웨어·CubeIDE 프로젝트 가져오기(10번), 끌어다 놓기(12번), 파일별 고친 내용(45번). 검증·도구는 Rust.
- 파일: `src/project.js`, `src/project-overrides.js`, `src/firmware-import.js`, `src/source-files.js`, `src/file-drop.js`, `src/project-folder-ui.js`, `rust/stm-core/src/project.rs`, `rust/stm-core/src/project/*`, `rust/stm-core/src/ptools.rs`, `rust/stm-core/src/overrides.rs`
- 시험·문서: tests/unit (project·import·overrides)
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `3c4c6cd` 1.65.0 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `20bbaed` 1.63.81 Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust… · `ac07b05` 1.63.71 폴더 프로젝트: 이미 고른 충돌을 다시 묻던 결함 수정 · `1c46995` 1.63.49 시작 화면과 새 프로젝트 화면을 피그마 시안대로, 시작 화면 창은 작게 (기능 7…
- 이력: 커밋 65개, 버전 59개(0.3.2 ~ 1.66.0). 전부 보기: `git log --oneline -- src/project.js src/project-overrides.js src/firmware-import.js`

### 내장 C 해석기

- 하는 일: 빌드 없이 C 코드를 읽어 실행하는 해석기: 구문 해석, 실행기, 세션(시간·인터럽트·부품과의 연결), C 형식 도구.
- 파일: `src/parser.js`, `rust/stm-core/src/cparse.rs`, `rust/stm-core/src/cparse/*`, `rust/stm-core/src/cprep.rs`, `rust/stm-core/src/chal.rs`, `rust/stm-core/src/cinline.rs`, `rust/stm-core/src/interp/mod.rs`, `rust/stm-core/src/interp/tree.rs`, `rust/stm-core/src/interp/exec.rs`, `rust/stm-core/src/interp/abi.rs`, `rust/stm-core/src/interp/stdio.rs`, `rust/stm-core/src/interp/bytes.rs`, `rust/stm-core/src/halnvic.rs`, `rust/stm-core/src/interp/halwdg.rs`, `rust/stm-core/src/interp/halrtc.rs`, `rust/stm-core/src/interp/haltim.rs`, `rust/stm-core/src/interp/haldma.rs`, `rust/stm-core/src/interp/haldac.rs`, `rust/stm-core/src/interp/halusart.rs`, `rust/stm-core/src/interp/halcan.rs`, `rust/stm-core/src/interp/halcore.rs`, `rust/stm-core/src/interp/halirq.rs`, `rust/stm-core/src/interp/halpwm.rs`, `rust/stm-core/src/interp/newlib.rs`, `rust/stm-core/src/interp/halbus.rs`, `rust/stm-core/src/interp/halroutes.rs`, `rust/stm-core/src/interp/board.rs`, `rust/stm-core/src/interp/haldcmi.rs`, `rust/stm-core/src/interp/halsd.rs`, `rust/stm-core/src/sdcard.rs`, `src/runtime.js`, `src/session.js`, `src/program.js`, `src/c-inline.js`, `src/c-types.js`, `src/c-struct-fields.js`
- 시험·문서: tests/interp
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `3c4c6cd` 1.65.0 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `60c8055` 1.65.0 모듈화(60번): 시작 파일(app.js)이 갖던 공용 객체를 app-ui.js로 · `e63544b` 1.63.80 Rust 이전(62번) 7단계 ⑦-3: 보드 여러 개의 이름·교환, HAL 상수,… · `5f9d34b` 1.63.80 Rust 이전(62번) 7단계 ⑦-2: 내장 해석기의 보드 함수·예약 이벤트·핀 … · `e9730e9` 1.63.79 Rust 이전(62번) 7단계 ⑥: 무선 모듈·CAN 줄·예전 CAN/I2S 예제…
- 이력: 커밋 102개, 버전 71개(0.3.2 ~ 1.65.0). 전부 보기: `git log --oneline -- src/parser.js rust/stm-core/src/cparse.rs rust/stm-core/src/cparse/`

### 내장 해석기의 HAL(STM32)

- 하는 일: 해석기가 흉내 내는 HAL 함수: GPIO·UART·타이머·ADC·DAC·DMA·NVIC·RTC·워치독·SD·카메라·CAN(65번: `hal-can.js`, 에뮬레이터의 bxCAN 모델을 같이 쓴다), printf·scanf의 UART 연결(44번).
- 파일: `src/hal.js`, `src/hal-*`, `src/uart-text.js`
- 시험·문서: tests/interp, docs/HAL-API.md
- 처음: `3fd60d0` (0.5.1, 2026-09-07) feat: add HAL source workflows and fixed UART pin configuration
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `60c8055` 1.65.0 모듈화(60번): 시작 파일(app.js)이 갖던 공용 객체를 app-ui.js로 · `20bbaed` 1.63.81 Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust… · `e63544b` 1.63.80 Rust 이전(62번) 7단계 ⑦-3: 보드 여러 개의 이름·교환, HAL 상수,… · `5f9d34b` 1.63.80 Rust 이전(62번) 7단계 ⑦-2: 내장 해석기의 보드 함수·예약 이벤트·핀 … · `e9730e9` 1.63.79 Rust 이전(62번) 7단계 ⑥: 무선 모듈·CAN 줄·예전 CAN/I2S 예제…
- 이력: 커밋 133개, 버전 88개(0.5.1 ~ 1.66.0). 전부 보기: `git log --oneline -- src/hal.js src/hal- src/uart-text.js`

### 버스와 부품 모델

- 하는 일: I2C·SPI·UART·1-Wire·CAN(65·66번: `can-bus.js` — 트랜시버 배선, 가상 노드, 보드 사이의 전달) 버스와 그 위의 부품(LCD·센서·RTC·모터 드라이버·부저·무선 모듈·SD 카드·카메라), 부품 카탈로그 정의. 정의 표는 Rust.
- 파일: `src/buses.js`, `src/can-bus.js`, `src/device-buses.js`, `src/device-defs.js`, `src/device-motion.js`, `src/device-ui.js`, `src/device-catalog-data.js`, `src/catalog-buses.js`, `src/catalog-defs.js`, `src/catalog-tables.js`, `src/catalog-model.js`, `src/catalog-motion.js`, `src/catalog-peripherals.js`, `src/catalog-singlewire.js`, `src/lcd.js`, `src/sensors.js`, `src/ds3231.js`, `src/l298n*`, `src/passive-buzzer.js`, `src/buzzer-audio.js`, `src/wireless.js`, `src/camera.js`, `rust/stm-core/src/camera.rs`, `src/sdcard.js`, `src/rgb-color.js`, `src/button-bounce.js`, `rust/stm-core/src/catalog.rs`, `rust/stm-core/src/devdefs.rs`, `rust/stm-core/src/parts.rs`, `rust/stm-core/src/devices.rs`, `rust/stm-core/src/observers.rs`, `rust/stm-core/src/bus.rs`, `rust/stm-core/src/air.rs`, `rust/stm-core/src/air/*`, `rust/stm-core/src/canline.rs`, `rust/stm-core/src/catmodel.rs`, `src/observer.js`, `src/rust-lists.js`
- 시험·문서: tests/interp, tests/unit, docs/DEVICE-CATALOG.md
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `3c4c6cd` 1.65.0 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `3202984` 1.63.82 Rust 이전(62번) 8단계 ⑤: 회로 진단과 카메라의 화면·센서 바이트를 Ru… · `20bbaed` 1.63.81 Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust… · `e63544b` 1.63.80 Rust 이전(62번) 7단계 ⑦-3: 보드 여러 개의 이름·교환, HAL 상수,… · `5f9d34b` 1.63.80 Rust 이전(62번) 7단계 ⑦-2: 내장 해석기의 보드 함수·예약 이벤트·핀 …
- 이력: 커밋 65개, 버전 50개(0.3.2 ~ 1.65.0). 전부 보기: `git log --oneline -- src/buses.js src/can-bus.js src/device-buses.js`

### 시리얼 모니터·파형·로직 분석기·변수 그래프

- 하는 일: 시리얼 모니터와 버스 기록, 신호선 기록과 로직 분석기 화면, 변수 값 그래프.
- 파일: `rust/stm-core/src/wave.rs`, `rust/stm-core/src/record.rs`, `rust/stm-core/src/interp/inspect.rs`, `src/monitor.js`, `src/trace.js`, `src/signals.js`, `src/logic-analyzer.js`, `src/variable-graph.js`, `src/variable-graph-ui.js`
- 시험·문서: tests/unit, tests/e2e
- 처음: `f9003de` (0.4.0, 2026-09-06) feat: add LCD, bus devices, sketch runtime and waveform tools
- 최근 변경(새 것부터): `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `330670c` 1.63.79 Rust 이전(62번) 7단계 ⑤: UART·I2C·SPI 선과 256바이트 메모… · `3d047c0` 1.63.79 Rust 이전(62번) 7단계 ④: 파형·변수 그래프 기록기와 디버그 도구의 값 … · `3c2dd98` 1.63.78 Rust 이전(62번) 7단계 ②: I2C·SPI 부품 모델(device-buse… · `60f116c` 1.63.78 Rust 이전(62번) 7단계 ①: 신호 기록기·파형 인코더·디코더·잡음(sign… · `a1a95fa` 1.61.0 기능 목록 40번 수정(U1): 직렬 모니터의 CAN 가상 노드에 형식이 틀린 줄…
- 이력: 커밋 33개, 버전 24개(0.4.0 ~ 1.65.0). 전부 보기: `git log --oneline -- rust/stm-core/src/wave.rs rust/stm-core/src/record.rs rust/stm-core/src/interp/inspect.rs`

### Pinout & Configuration: MCU 설정

- 하는 일: 핀 기능과 주변장치 설정(UART·타이머·GPIO·NVIC·I2C/SPI·ADC·DAC·RTC·워치독·CAN(65번))의 화면과 검증. 검증은 Rust.
- 파일: `src/mcu-config.js`, `src/pinout-ui.js`, `src/pinout/*`, `src/mcu-family.js`, `src/mcu-defaults.js`, `src/serial-config.js`, `src/timer-config.js`, `src/timer-ui.js`, `src/gpio-config.js`, `src/nvic-config.js`, `src/bus-config.js`, `src/adc-config.js`, `src/dac-config.js`, `src/dac-ui.js`, `src/rtc-config.js`, `src/rtc-ui.js`, `src/wdg-config.js`, `src/wdg-ui.js`, `src/can-config.js`, `src/can-ui.js`, `rust/stm-core/src/mcu.rs`, `rust/stm-core/src/mcu/*`, `rust/stm-core/src/mcuconfig.rs`, `rust/stm-core/src/periph.rs`, `rust/stm-core/src/family.rs`, `rust/stm-core/src/canconfig.rs`
- 시험·문서: tests/unit (mcu-config·*-config), tests/e2e (pinout)
- 처음: `3fd60d0` (0.5.1, 2026-09-07) feat: add HAL source workflows and fixed UART pin configuration
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `3c4c6cd` 1.65.0 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `25d5ff7` 1.65.0 모듈화(60번): 핀 설정 화면 둘을 역할별 파일로 · `d7ed4e6` 1.63.43 CAN을 Pinout 주변장치로 추가하고 내장 해석기에서 단일 보드 CAN 통신을… · `f848b19` 1.63.14 Rust 마이그레이션 4단계(62번): 좌표·행렬 계산(geometry)을 Rus…
- 이력: 커밋 75개, 버전 47개(0.5.1 ~ 1.66.0). 전부 보기: `git log --oneline -- src/mcu-config.js src/pinout-ui.js src/pinout/`

### 클록 설정(Clock 탭)

- 하는 일: CubeMX Clock Configuration: 원본·PLL·분주, 주파수와 한계, .ioc의 RCC 값. 원하는 값을 적고 "반영"으로 설정 맞추기(64번: `clock.rs` `solve` → `clock-tree.js` `solveClockTree` → `clock-ui.js` `judge`·`solve`).
- 파일: `src/clock-tree.js`, `src/clock-ui.js`, `rust/stm-core/src/clock.rs`
- 시험·문서: tests/unit/clock-tree*.test.js, tests/e2e/clock-tree.e2e.test.mjs, docs/CLOCK-TREE-PLAN.md
- 처음: `d53e6a7` (1.26.0, 2026-11-06) 기능 목록 3번: CubeMX Clock Configuration(클록 트리) — Pinout Clock 탭에서 HSI/HS…
- 최근 변경(새 것부터): `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `ed9c7b2` 1.65.0 모듈화(60번): 작업대 셸(shell.js)을 역할별 파일로 · `0d865b5` 1.63.42 Clock 탭: "반영" 버튼을 "설정으로 HAL 코드 생성"과 같은 색으로, 오… · `c8607ab` 1.63.41 Clock 탭: 적은 클록 값을 적는 즉시 판단 — 만들 수 없는 값은 빨간 취소… · `9de1a05` 1.63.40 Clock 탭: 원하는 클록 값을 적고 "반영"으로 설정 맞추기 (기능 64) · `fb3760d` 1.63.6 HAL main.c 생성기를 Rust로 옮김(기능 목록 62번 3단계)
- 이력: 커밋 10개, 버전 8개(1.26.0 ~ 1.65.0). 전부 보기: `git log --oneline -- src/clock-tree.js src/clock-ui.js rust/stm-core/src/clock.rs`

### HAL 코드 생성과 다시 생성

- 하는 일: 설정에서 main.c와 주변장치별 .c/.h(43·51번) 만들기, 다시 생성할 때 USER CODE 구간 지키기(9·45번), 인터럽트 핸들러와 중복 안내(6번), 코드 초기화. 생성·편집은 Rust.
- 파일: `src/hal-generator.js`, `src/peripheral-files.js`, `src/c-source-edit.js`, `src/code-reset.js`, `src/irq-handlers.js`, `src/irq-duplicates.js`, `rust/stm-core/src/irqdup.rs`, `rust/stm-core/src/halgen.rs`, `rust/stm-core/src/halgen/*`, `rust/stm-core/src/regen.rs`, `rust/stm-core/src/csource.rs`, `rust/stm-core/src/csedit.rs`, `rust/stm-core/src/pfiles.rs`, `rust/stm-core/src/couple.rs`, `rust/stm-core/src/docs_regions.rs`, `rust/stm-core/src/docs_regions/*`
- 시험·문서: tests/unit (hal-generator·regenerate·peripheral-files), tests/toolchain
- 처음: `4d5fe42` (0.11.0, 2026-09-10) feat: add circuit diagnostics portable HAL main and expanded timers
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `3c4c6cd` 1.65.0 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `0e8c9d4` 1.63.82 Rust 이전(62번) 8단계 ④: Docs 도구와 RA Developer Ass… · `1a4ae43` 1.63.62 Rust 이전(62번) 6단계 ②: 인터프리터의 전처리기와 중복 핸들러 검사 · `c0ede99` 1.63.54 .ioc: 동기식 USART의 클록 설정과 카메라 예제의 DCMI를 CubeMX가…
- 이력: 커밋 57개, 버전 48개(0.11.0 ~ 1.66.0). 전부 보기: `git log --oneline -- src/hal-generator.js src/peripheral-files.js src/c-source-edit.js`

### .ioc 가져오기·내보내기

- 하는 일: CubeMX .ioc에서 설정과 회로 만들기(13번), 설정을 .ioc로 쓰기.
- 파일: `src/ioc-circuit.js`, `src/ioc-circuit-ui.js`, `src/ioc-export.js`, `rust/stm-core/src/ioc.rs`, `rust/stm-core/src/iocout.rs`
- 시험·문서: tests/unit (ioc-*), tests/fixtures/ioc
- 처음: `4e214dd` (1.35.0, 2026-11-10) .ioc를 가져오면 회로 초안 만들기(기능 목록 13번): 핀 기능·라벨로 부품 제안(출력→LED+330 Ω·부저, 입력→버…
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `20bbaed` 1.63.81 Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust… · `c0ede99` 1.63.54 .ioc: 동기식 USART의 클록 설정과 카메라 예제의 DCMI를 CubeMX가… · `a2edc32` 1.63.52 .ioc 내보내기를 STM32CubeMX가 그대로 받아들이는 형식으로 (기능 73) · `b9cb774` 1.63.51 프로젝트 폴더에 CubeMX 설정 파일(.ioc) 쓰기 (기능 71, 게시 전)
- 이력: 커밋 18개, 버전 17개(1.35.0 ~ 1.66.0). 전부 보기: `git log --oneline -- src/ioc-circuit.js src/ioc-circuit-ui.js src/ioc-export.js`

### 예제

- 하는 일: 예제 목록과 코드·회로: HAL 기본, 타이머, 부품별, 강의, 무선, 고급(카메라·SD·CAN). 예제의 배치와 전선 경로.
- 파일: `src/hal-examples.js`, `src/lecture-examples.js`, `src/ra-examples.js`, `src/hal-example-search.js`, `src/example-*`, `rust/stm-core/src/data/examples/*`, `rust/stm-core/src/examples/*`, `rust/stm-core/src/layout/*`
- 시험·문서: tests/interp (examples), tests/e2e (examples)
- 처음: `3fd60d0` (0.5.1, 2026-09-07) feat: add HAL source workflows and fixed UART pin configuration
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `0e8c9d4` 1.63.82 Rust 이전(62번) 8단계 ④: Docs 도구와 RA Developer Ass… · `20bbaed` 1.63.81 Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust… · `a7273f1` 1.63.81 Rust 이전(62번) 8단계 ①: 예제 회로의 빵판 배치와 전선 경로를 Rust로 · `bb14e30` 1.63.49 RA 프로젝트가 열린 상태에서 HAL 예제를 NUCLEO 핀으로 만들도록 고침
- 이력: 커밋 77개, 버전 56개(0.5.1 ~ 1.66.0). 전부 보기: `git log --oneline -- src/hal-examples.js src/lecture-examples.js src/ra-examples.js`

### 보드

- 하는 일: NUCLEO-F446RE·F103RB, FPB-RA6E1(2번), 그 밖의 개발 보드: 핀 배치와 그림, 보드 고르기·바꾸기·회전(29번). 표는 Rust.
- 파일: `src/boards.js`, `src/board-picker.js`, `src/board-reset.js`, `src/stm32-boards.js`, `src/devboards.js`, `rust/stm-core/src/boards.rs`, `rust/stm-core/src/stmboards.rs`, `rust/stm-core/src/devboards.rs`
- 시험·문서: tests/unit (boards·devboards), docs/MCU-DEFAULTS.md
- 처음: `7e33c00` (0.9.0, 2026-09-10) feat: add board selection and breadboards with warmer workspace contr…
- 최근 변경(새 것부터): `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `e63544b` 1.63.80 Rust 이전(62번) 7단계 ⑦-3: 보드 여러 개의 이름·교환, HAL 상수,… · `5f9d34b` 1.63.80 Rust 이전(62번) 7단계 ⑦-2: 내장 해석기의 보드 함수·예약 이벤트·핀 … · `330670c` 1.63.79 Rust 이전(62번) 7단계 ⑤: UART·I2C·SPI 선과 256바이트 메모… · `60f1bfa` 1.63.44 한 회로의 STM32 보드끼리 CAN 통신 (기능 66): F446RE ⇄ F10… · `32fc991` 1.63.22 Rust 마이그레이션 4단계(62번): 끝점 조회, 배선 끝(wire-ends),…
- 이력: 커밋 35개, 버전 29개(0.9.0 ~ 1.65.0). 전부 보기: `git log --oneline -- src/boards.js src/board-picker.js src/board-reset.js`

### 부품 그림·미리보기·데이터시트

- 하는 일: 부품 목록 화면, 부품 그림과 3D 모양, 미리보기, 데이터시트 연결.
- 파일: `src/part-library.js`, `src/part-preview*`, `src/part-art.js`, `src/part-images.js`, `src/part-datasheets.js`, `src/part-media-ui.js`, `src/model-geometry.js`, `rust/stm-core/src/model.rs`, `src/catalog-render.js`, `src/catalog-view.js`
- 시험·문서: tests/e2e (parts), docs/DEVICE-VISUAL-REFERENCES.md
- 처음: `1da001d` (0.8.0, 2026-09-07) feat: apply examples instantly and add searchable scrolling parts
- 최근 변경(새 것부터): `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `a7273f1` 1.63.81 Rust 이전(62번) 8단계 ①: 예제 회로의 빵판 배치와 전선 경로를 Rust로 · `b7ad366` 1.63.12 Rust 마이그레이션 4단계(62번): 부품 카탈로그 자료와 파생 표를 Rust로 · `06792a2` 1.59.0 기능 목록 49번: ESP32·라즈베리파이 보드 모델과 실행기, 앱 흐름 삭제 · `1273798` 1.53.1 부품 검색에 다른 보드(ESP32·라즈베리파이·STM32) 표시: 목록 끝 '다른… · `87e2617` 1.28.0 DS3231 ZS-042 모듈: 왼쪽 6핀 직각 헤더를 기판 밖 두 칸(5 mm)…
- 이력: 커밋 43개, 버전 34개(0.8.0 ~ 1.65.0). 전부 보기: `git log --oneline -- src/part-library.js src/part-preview src/part-art.js`

### 코드 편집기와 IDE 화면

- 하는 일: 편집기(Monaco)·찾기·자동완성(7번)·서식, 탐색기와 탭(14·25~28·56번), 활동 바와 창 틀, 디버그 도구, 단축키, 새 창으로 꺼내기. 서식·기호 찾기·탐색기 트리는 Rust.
- 파일: `src/code-editor.js`, `src/code-editor/*`, `src/editor-search.js`, `src/ide-ui.js`, `src/ide/*`, `src/ide.css`, `src/shell.js`, `src/shell/*`, `src/shell.css`, `src/native-ide-ui.js`, `src/native/*`, `src/debug-tools.js`, `src/keybindings.js`, `src/c-format.js`, `src/code-format-ui.js`, `src/c-symbols.js`, `src/popout.js`, `src/tab-accessibility.js`, `src/ui-feedback.js`, `index.html`, `rust/stm-core/src/cformat.rs`, `rust/stm-core/src/csymbols.rs`, `rust/stm-core/src/explorer.rs`
- 시험·문서: tests/e2e (shell·editor·explorer), docs/IDE.md
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `18090e5` 1.65.0 모듈화(60번): 코드 편집기(code-editor.js)를 역할별 파일로 · `95923bb` 1.65.0 모듈화(60번): 실제 보드 화면(native-ide-ui.js)을 역할별 파일로 · `a2169ee` 1.65.0 모듈화(60번): 코드 화면(ide-ui.js)을 역할별 파일로 · `ed9c7b2` 1.65.0 모듈화(60번): 작업대 셸(shell.js)을 역할별 파일로 · `29782e3` 1.64.0 Tauri 전환(59번) ②: 앱의 창을 Tauri(WebView2)로(rust/… · `3d047c0` 1.63.79 Rust 이전(62번) 7단계 ④: 파형·변수 그래프 기록기와 디버그 도구의 값 …
- 이력: 커밋 184개, 버전 106개(0.3.2 ~ 1.65.0). 전부 보기: `git log --oneline -- src/code-editor.js src/code-editor/ src/editor-search.js`

### 설정과 테마

- 하는 일: 편집 → 설정 창, 색 테마, 빌드 수준(54번).
- 파일: `src/ide-preferences.js`, `src/ide-settings-ui.js`, `src/preferences.css`, `src/colorscheme.js`, `src/themes/*`, `src/build-level.js`, `rust/stm-core/src/build_level.rs`
- 시험·문서: tests/unit, tests/e2e (settings)
- 처음: `5a4157b` (0.17.0, 2026-10-14) feat: resize all circuit devices and add Jellybean IDE settings
- 최근 변경(새 것부터): `0d865b5` 1.63.42 Clock 탭: "반영" 버튼을 "설정으로 HAL 코드 생성"과 같은 색으로, 오… · `c8607ab` 1.63.41 Clock 탭: 적은 클록 값을 적는 즉시 판단 — 만들 수 없는 값은 빨간 취소… · `9de1a05` 1.63.40 Clock 탭: 원하는 클록 값을 적고 "반영"으로 설정 맞추기 (기능 64) · `ac6c81f` 1.62.1 기능 목록 54번: 편집 → 설정에 "빌드 수준" 탭 — CubeIDE Optim… · `d53e6a7` 1.26.0 기능 목록 3번: CubeMX Clock Configuration(클록 트리) —… · `729d517` 1.18.0 Pinout System Core › SYS: Debug Serial Wire, …
- 이력: 커밋 29개, 버전 27개(0.17.0 ~ 1.63.42). 전부 보기: `git log --oneline -- src/ide-preferences.js src/ide-settings-ui.js src/preferences.css`

### 장치 문서와 Developer Assistance

- 하는 일: 부품 Docs 화면, API를 끌어다 코드에 넣기(STM32, RA는 21번). 코드 조각·미리보기·프로젝트에 넣기는 Rust.
- 파일: `src/device-docs-data.js`, `src/device-docs-ui.js`, `src/device-docs.css`, `src/device-assistance.js`, `src/ra-assistance.js`, `rust/stm-core/src/docs/*`, `rust/stm-core/src/data/docs/*`, `rust/stm-core/src/raassist.rs`
- 시험·문서: tests/unit, tests/e2e (docs), docs/DEVICE-DOCS.md
- 처음: `af27b88` (0.18.0, 2026-10-14) Add device Docs, HAL wiring assistance and importable colorschemes
- 최근 변경(새 것부터): `ed87c3a` 1.66.0 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `0e8c9d4` 1.63.82 Rust 이전(62번) 8단계 ④: Docs 도구와 RA Developer Ass… · `b4b5796` 1.62.0 기능 목록 51번: 새 STM32 프로젝트와 예제를 주변장치별 .c/.h로 시작 … · `df61533` 1.61.0 기능 목록 40번: 설정 창 New Stack → Connectivity의 CAN… · `48364c4` 1.60.0 기능 목록 41번 수정(10): 예제와 Developer Assistance가 R…
- 이력: 커밋 51개, 버전 40개(0.18.0 ~ 1.66.0). 전부 보기: `git log --oneline -- src/device-docs-data.js src/device-docs-ui.js src/device-docs.css`

### ARM GCC 빌드와 바깥 도구(데스크톱)

- 하는 일: 앱의 창(Tauri, `rust/app`)과 데스크톱 로직(`rust/stm-desktop`): ARM GCC로 실제 펌웨어 빌드(바뀌지 않은 SDK 소스는 `objects.rs`가 보관한 것을 다시 씀), clangd, GDB·J-Link, 도구 설치, 작업 폴더, 업데이트 적용. 화면 쪽 빌드 환경 안내.
- 파일: `rust/app/*`, `rust/stm-desktop/*`, `desktop/*`, `scripts/desktop.cjs`, `src/build-environment.js`, `rust/stm-core/src/buildenv.rs`, `scripts/build-tool-manifest.mjs`, `scripts/setup-native-tools.ps1`
- 시험·문서: rust/stm-desktop/tests, tests/toolchain, tests/unit (desktop·jlink·tool-installer), tests/release, docs/TAURI-PLAN.md
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `aa81bd4` 1.66.0 최적화(61번) ④: 펌웨어 빌드에서 바뀌지 않은 SDK 소스는 다시 컴파일하지 … · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `80ada00` 1.64.0 Tauri 전환(59번) ③: Electron을 빼고 빌드·패키지·CI를 Taur… · `29782e3` 1.64.0 Tauri 전환(59번) ②: 앱의 창을 Tauri(WebView2)로(rust/… · `58f1d48` 1.64.0 clangd를 켠 직후 HAL·FSP 이름이 자동 완성에 나오지 않던 문제 수정 · `cda56d3` 1.64.0 Tauri 전환(59번) ①: 데스크톱 로직을 Rust로(rust/stm-desk…
- 이력: 커밋 107개, 버전 74개(0.3.2 ~ 1.66.0). 전부 보기: `git log --oneline -- rust/app/ rust/stm-desktop/ desktop/`

### 펌웨어 에뮬레이터: Cortex-M 코어와 틀

- 하는 일: 빌드한 ELF를 실행하는 에뮬레이터: 버스·CPU(Thumb-2, FPU)·SCS/NVIC·ELF와 DWARF·실행 루프, 펌웨어 세션(회로와의 연결). 코어·주변장치 틀·스케줄러와 시간 기준은 Rust(`emu/`), JavaScript는 껍데기.
- 파일: `src/emu/bus.js`, `src/emu/cpu.js`, `src/emu/scs.js`, `src/emu/elf.js`, `src/emu/debugger.js`, `src/emu/machine.js`, `src/emu/core.js`, `src/firmware-session.js`, `src/firmware/*`, `rust/stm-core/src/emu/cpu.rs`, `rust/stm-core/src/emu/exec.rs`, `rust/stm-core/src/emu/fp.rs`, `rust/stm-core/src/emu/scs.rs`, `rust/stm-core/src/emu/elf.rs`, `rust/stm-core/src/emu/debugger.rs`, `rust/stm-core/src/emu/mod.rs`, `rust/stm-core/src/emu/periph.rs`, `rust/stm-core/src/emu/timecore.rs`
- 시험·문서: tests/emu, tests/firmware, tests/fixtures/moved-emu
- 처음: `63fc2bc` (0.26.0, 2026-10-20) WIP: emulator, peripheral models and interpreter extensions in progre…
- 최근 변경(새 것부터): `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `3009256` 1.65.0 모듈화(60번): 펌웨어 세션(firmware-session.js)을 역할별 파일로 · `e63544b` 1.63.80 Rust 이전(62번) 7단계 ⑦-3: 보드 여러 개의 이름·교환, HAL 상수,… · `5f9d34b` 1.63.80 Rust 이전(62번) 7단계 ⑦-2: 내장 해석기의 보드 함수·예약 이벤트·핀 … · `c318ff2` 1.63.80 Rust 이전(62번) 7단계 ⑦-1: 부품 카탈로그의 시뮬레이터 모델과 ELF … · `330670c` 1.63.79 Rust 이전(62번) 7단계 ⑤: UART·I2C·SPI 선과 256바이트 메모…
- 이력: 커밋 72개, 버전 54개(0.26.0 ~ 1.65.0). 전부 보기: `git log --oneline -- src/emu/bus.js src/emu/cpu.js src/emu/scs.js`

### 에뮬레이터: STM32F446 주변장치

- 하는 일: RCC·시스템 블록·GPIO·타이머·USART·SPI·I2C·CAN·ADC·DAC·DMA·RTC·SDIO·SD 카드·DCMI·신호 기록, 칩 조립(`soc.js`). 모델은 Rust(`emu/stm32/`), `src/emu/stm32f446/*.js`는 껍데기(`rust.js`의 `RustPeripheral`).
- 파일: `src/emu/stm32f446/*`, `rust/stm-core/src/emu/stm32/*`
- 시험·문서: tests/emu/stm32-periph-moved.test.js, tests/firmware, tests/toolchain
- 처음: `63fc2bc` (0.26.0, 2026-10-20) WIP: emulator, peripheral models and interpreter extensions in progre…
- 최근 변경(새 것부터): `3202984` 1.63.82 Rust 이전(62번) 8단계 ⑤: 회로 진단과 카메라의 화면·센서 바이트를 Ru… · `419b905` 1.63.71 CAN 모델 결함 수정: 송신 메일박스 3개, 송신 순서, 중단, 절전 · `abdf646` 1.63.60 Rust 이전(62번) 5단계 ④-4: 칩의 인터럽트 선 묶음과 타이머가 묻는 것… · `e856df5` 1.63.59 Rust 이전(62번) 5단계 ④-3: machine.run의 조각 루프를 Rus… · `2e4dea8` 1.63.58 Rust 이전(62번) 5단계 ④-2: 모델의 예약 이벤트·시각·클록을 Rust … · `1694cdb` 1.63.57 Rust 이전(62번) 5단계 ④-1: 코어가 주변장치 레지스터를 Rust 안에서…
- 이력: 커밋 48개, 버전 41개(0.26.0 ~ 1.63.82). 전부 보기: `git log --oneline -- src/emu/stm32f446/ rust/stm-core/src/emu/stm32/`

### 에뮬레이터: STM32F103 주변장치

- 하는 일: F103의 RCC·GPIO·AFIO·ADC·DMA·RTC와 칩 조립(F446 칩을 물려받는다). 모델은 Rust(`emu/stm32/`의 F1 종류).
- 파일: `src/emu/stm32f103/*`
- 시험·문서: tests/emu, tests/firmware/firmware-f103.test.js
- 처음: `ba6ccc5` (0.33.0, 2026-10-21) 펌웨어 에뮬레이터: STM32F103RB SoC
- 최근 변경(새 것부터): `e856df5` 1.63.59 Rust 이전(62번) 5단계 ④-3: machine.run의 조각 루프를 Rus… · `1694cdb` 1.63.57 Rust 이전(62번) 5단계 ④-1: 코어가 주변장치 레지스터를 Rust 안에서… · `a79dae4` 1.63.43 CAN 버스를 에뮬레이터에도 연결하고 CAN 예제 세 개를 추가 (기능 65, 2… · `bb42e4e` 1.63.36 칩의 스케줄러와 시간 기준을 Rust로 옮김 (기능 62, 5단계 ③) · `f3054eb` 1.63.35 GPIO 포트와 ADC 공통 레지스터 모델을 Rust로 옮김 (기능 62, 5단계… · `29c7e04` 1.63.28 Rust 마이그레이션 5단계 ③-4: RTC와 F103 시스템 블록을 Rust로 …
- 이력: 커밋 13개, 버전 13개(0.33.0 ~ 1.63.59). 전부 보기: `git log --oneline -- src/emu/stm32f103/`

### 에뮬레이터: RA6E1 칩 모델

- 하는 일: SCI·GPT·AGT·ADC·IIC·RSPI·워치독·RTC·저전력·데이터 플래시·DMAC·DTC·ELC·USBFS·CAN과 칩(System·Ports·ICU). ELC·AGT·워치독·GPT·ADC·DTC·DMAC·RTC·SCI·RSPI·IIC·FACI·CAN·USBFS와 칩의 자체 블록(System·Ports·ICU·레지스터 파일, `chip.rs`)은 Rust(`emu/ra6e1/`), JavaScript는 껍데기(`ra6e1/rust.js`의 `RaModel`). 저전력 모델(`lpm.rs`)도 Rust다(로그 문구는 `ra-lpm.js`). 버스·칩 본체(`Ra6e1`)는 아직 JavaScript.
- 파일: `src/emu/ra6e1/*`, `rust/stm-core/src/emu/ra6e1/*`
- 시험·문서: tests/emu/ra-moved.test.js, tests/unit/ra-*.test.js, tests/firmware/firmware-ra6e1.test.js
- 처음: `ccb2a20` (1.20.0, 2026-11-06) RA6E1 펌웨어 에뮬레이터: 메모리 맵·CGC·PORT/PFS·ICU/IELSR·FCACHE·RTC
- 최근 변경(새 것부터): `e9730e9` 1.63.79 Rust 이전(62번) 7단계 ⑥: 무선 모듈·CAN 줄·예전 CAN/I2S 예제… · `5149ab0` 1.63.76 데이터 플래시: 기다릴 수 없는 콜백에서 부른 R_FLASH_HP 호출이 앱을 멈… · `abdf646` 1.63.60 Rust 이전(62번) 5단계 ④-4: 칩의 인터럽트 선 묶음과 타이머가 묻는 것… · `e856df5` 1.63.59 Rust 이전(62번) 5단계 ④-3: machine.run의 조각 루프를 Rus… · `2e4dea8` 1.63.58 Rust 이전(62번) 5단계 ④-2: 모델의 예약 이벤트·시각·클록을 Rust … · `1694cdb` 1.63.57 Rust 이전(62번) 5단계 ④-1: 코어가 주변장치 레지스터를 Rust 안에서…
- 이력: 커밋 63개, 버전 27개(1.20.0 ~ 1.63.79). 전부 보기: `git log --oneline -- src/emu/ra6e1/ rust/stm-core/src/emu/ra6e1/`

### RA(FSP) 설정과 코드 생성

- 하는 일: RA Smart Configurator에 해당하는 화면(22번)과 설정 검증, ra_gen·ra_cfg 코드 만들기, RA 예제, 저전력·데이터 플래시·USB 디스크립터의 표. 검증·생성은 Rust.
- 파일: `src/ra-config.js`, `src/ra-generator.js`, `src/ra-pinout-ui.js`, `src/ra-pinout/*`, `src/ra-examples.js`, `src/ra-lpm.js`, `src/ra-data-flash.js`, `src/ra-usb-descriptor.js`, `rust/stm-core/src/raconfig.rs`, `rust/stm-core/src/raconfig/*`, `rust/stm-core/src/ragen.rs`, `rust/stm-core/src/ragen/*`, `rust/stm-core/src/ragen_text.rs`
- 시험·문서: tests/unit/ra*.test.js, docs/RA6E1-PLAN.md
- 처음: `911cb71` (1.20.0, 2026-11-06) Renesas FSP: RA6E1 프로필·RASC 방식 생성 파일·ARM GCC 빌드·도구 설치
- 최근 변경(새 것부터): `3c4c6cd` 1.65.0 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `25d5ff7` 1.65.0 모듈화(60번): 핀 설정 화면 둘을 역할별 파일로 · `cda56d3` 1.64.0 Tauri 전환(59번) ①: 데스크톱 로직을 Rust로(rust/stm-desk… · `20bbaed` 1.63.81 Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust… · `bc33633` 1.63.77 Rust 이전 6단계 ㉓: FSP 어댑터의 나머지(핀·ICU·UART·타이머·AD…
- 이력: 커밋 71개, 버전 27개(1.20.0 ~ 1.65.0). 전부 보기: `git log --oneline -- src/ra-config.js src/ra-generator.js src/ra-pinout-ui.js`

### RA 내장 해석기(FSP 함수)

- 하는 일: RA 프로젝트를 빌드 없이 실행(42번): R_IOPORT·R_SCI_UART·R_GPT·R_ADC·R_IIC·R_SPI·R_RTC·R_WDT·R_LPM·R_FLASH_HP·R_DTC/DMAC/ELC·R_USB·R_CAN. 플래시·RTC·CAN은 에뮬레이터의 모델을 같이 쓴다.
- 파일: `src/fsp-*`, `rust/stm-core/src/interp/fsp/*`, `rust/stm-core/src/fspc.rs`, `rust/stm-core/src/data/fsp/*`
- 시험·문서: tests/unit/fsp-*.test.js, tests/interp
- 처음: `0751325` (1.52.0, 2026-11-13) 42번: FPB-RA6E1(FSP) 프로젝트를 내장 해석기로 실행 — fsp-interp.js(FspAdapter, comp…
- 최근 변경(새 것부터): `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `5f9d34b` 1.63.80 Rust 이전(62번) 7단계 ⑦-2: 내장 해석기의 보드 함수·예약 이벤트·핀 … · `330670c` 1.63.79 Rust 이전(62번) 7단계 ⑤: UART·I2C·SPI 선과 256바이트 메모… · `bc33633` 1.63.77 Rust 이전 6단계 ㉓: FSP 어댑터의 나머지(핀·ICU·UART·타이머·AD… · `8ac31f6` 1.63.76 FSP 전송: 변수 하나를 지나간 DTC 전송이 거절되지 않던 오류 수정, 나머지… · `69c107c` 1.63.76 Rust 이전 6단계 ㉒: FSP의 USB(PCDC) 드라이버를 Rust로 이전
- 이력: 커밋 67개, 버전 16개(1.52.0 ~ 1.65.0). 전부 보기: `git log --oneline -- src/fsp- rust/stm-core/src/interp/fsp/ rust/stm-core/src/fspc.rs`

### 업데이트와 업데이트 내역

- 하는 일: 새 버전 확인·설치 화면, 버전별 업데이트 내역.
- 파일: `src/update-ui.js`, `src/update-log.js`, `src/update-log-ui.js`, `src/update-log-data.js`
- 시험·문서: tests/unit, docs/UPDATES.md
- 처음: `7af1107` (0.16.0, 2026-10-14) feat: add verified portable automatic updates
- 최근 변경(새 것부터): `fab3a2d` 1.65.0 1.65.0: 문서·버전 — 코드 모듈화(60번) · `7e704be` 1.64.0 1.64.0: 문서·버전 — 앱 틀을 Electron에서 Tauri로(59번), … · `c572726` 1.63.82 1.63.82: 문서·버전 — Rust 이전 8단계 ④·⑤(Docs 도구·RA A… · `bec5da9` 1.63.81 1.63.81: 문서·버전 — Rust 이전 8단계 ①~③(예제 배치·예제·F10… · `8a1c6ba` 1.63.80 1.63.80: 문서·버전 — Rust 이전 7단계 ⑦(부품 모델·보드·세션), … · `e06929a` 1.63.79 1.63.79: 문서·버전 — Rust 이전 7단계 ④~⑥(기록기·버스·무선 모듈)
- 이력: 커밋 165개, 버전 163개(0.16.0 ~ 1.65.0). 전부 보기: `git log --oneline -- src/update-ui.js src/update-log.js src/update-log-ui.js`

### Rust 코어 연결

- 하는 일: JavaScript가 Rust(WebAssembly)를 부르는 길: `rust-core.js`의 `rustCall`(이름으로 부르는 호출 표는 `lib.rs`), wasm 빌드, JavaScript와 같은 결과를 내기 위한 수·정규식 도구.
- 파일: `src/rust-core.js`, `rust/stm-core/src/lib.rs`, `rust/stm-core/src/jsre.rs`, `rust/stm-core/src/jsval.rs`, `rust/stm-core/src/jsmath.rs`, `scripts/build-rust.mjs`, `scripts/rust-source-hash.mjs`
- 시험·문서: npm run test:rust, tests/unit/rust-*.test.js, docs/RUST-MIGRATION-PLAN.md
- 처음: `883c794` (1.61.0, 2026-11-25) 기능 목록 53번: FPB-RA6E1에서 다른 보드로 바꾸지 못하던 오류 — MCU 계열의 GPIO 핀 목록을 Rust(ru…
- 최근 변경(새 것부터): `5a9aab3` 1.66.0 최적화(61번) ①: 앱이 켜질 때 Rust 모듈을 푸는 시간 408 → 9 ms · `9952352` 1.65.0 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 · `cda56d3` 1.64.0 Tauri 전환(59번) ①: 데스크톱 로직을 Rust로(rust/stm-desk… · `3202984` 1.63.82 Rust 이전(62번) 8단계 ⑤: 회로 진단과 카메라의 화면·센서 바이트를 Ru… · `0e8c9d4` 1.63.82 Rust 이전(62번) 8단계 ④: Docs 도구와 RA Developer Ass… · `20bbaed` 1.63.81 Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust…
- 이력: 커밋 72개, 버전 54개(1.61.0 ~ 1.66.0). 전부 보기: `git log --oneline -- src/rust-core.js rust/stm-core/src/lib.rs rust/stm-core/src/jsre.rs`

### 빌드·패키지·CI

- 하는 일: 패키지 만들기와 정리, 릴리스 자산, 시험 나눠 돌리기, 자료 만들기 스크립트, GitHub Actions.
- 파일: `scripts/clean-build.cjs`, `scripts/cargo.mjs`, `scripts/build-desktop.mjs`, `scripts/build-web.mjs`, `scripts/start.mjs`, `scripts/rust-licenses.mjs`, `scripts/ensure-webview2.ps1`, `scripts/prepare-artifact.cjs`, `scripts/prepare-icon.mjs`, `scripts/verify-release.ps1`, `scripts/e2e-shard.mjs`, `scripts/toolchain-shard.mjs`, `scripts/build-editor.mjs`, `scripts/build-colorschemes.mjs`, `scripts/build-device-catalog.mjs`, `scripts/build-device-reference.mjs`, `scripts/build-model-gallery.mjs`, `scripts/build-codemap.mjs`, `scripts/serve.cjs`, `scripts/emu/*`, `.github/*`, `package.json`, `eslint.config.js`
- 시험·문서: tests/release, .github/workflows/build-windows.yml
- 처음: `cf06c4e` (0.3.2, 2026-09-06) Publish STM Emulator with Windows build and rights review
- 최근 변경(새 것부터): `fab3a2d` 1.65.0 1.65.0: 문서·버전 — 코드 모듈화(60번) · `7e704be` 1.64.0 1.64.0: 문서·버전 — 앱 틀을 Electron에서 Tauri로(59번), … · `80ada00` 1.64.0 Tauri 전환(59번) ③: Electron을 빼고 빌드·패키지·CI를 Taur… · `cda56d3` 1.64.0 Tauri 전환(59번) ①: 데스크톱 로직을 Rust로(rust/stm-desk… · `c572726` 1.63.82 1.63.82: 문서·버전 — Rust 이전 8단계 ④·⑤(Docs 도구·RA A… · `0e8c9d4` 1.63.82 Rust 이전(62번) 8단계 ④: Docs 도구와 RA Developer Ass…
- 이력: 커밋 369개, 버전 250개(0.3.2 ~ 1.65.0). 전부 보기: `git log --oneline -- scripts/clean-build.cjs scripts/cargo.mjs scripts/build-desktop.mjs`
