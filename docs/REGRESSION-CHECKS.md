# 회귀 검증 기준과 점검표 (기능 목록 63번)

59번(Tauri 전환)·60번(모듈화)·61번(최적화)·62번(Rust 로직 이전)에 공통으로 적용한다. 기준 일곱 가지는 [기능 목록](FEATURES.md) 63번 행에 있다. 이 문서는 ① 기준선의 통과 수, ② 기능별 점검표, 단계마다의 결과를 적는다.

## 검사 묶음과 실행 방법

| 묶음 | 명령 | 비고 |
|---|---|---|
| Rust | `npm run test:rust` | fmt --check, clippy -D warnings, cargo test, wasm 빌드 |
| 정적 검사 | `npm run lint` | 오류 0 |
| unit · interp · emu · firmware | `npm run test:unit` 등 (`npm test`는 넷을 한 번에) | ARM GCC·CubeF1/F4·FSP 경로가 있으면 3건이 더 돈다 |
| toolchain | `node scripts/toolchain-shard.mjs 1`~`7` | ARM GCC, STM32CubeF1/F4, FSP 필요 |
| E2E | `node --test --test-concurrency=1 "tests/e2e/*.test.mjs"` | 창은 뒤, 다크 모드, 포커스 없음(하네스 기본값) |
| 패키지 | `npm run build` 뒤 `tests/release/packaged.test.mjs` | 3건 중 1건은 조건부 건너뜀 |

이 PC에서는 `%LOCALAPPDATA%\STM-Simulator-Tools\full.sh rust unit tc e2e pkg`가 위를 차례로 돌려 요약을 쓴다.

## ① 기준선

62번을 시작하기 전의 Electron 판 수치다. 단계마다 게시 전에 같은 묶음을 다시 돌려 통과 수가 이 표와 같거나 많아야 한다(④).

| 묶음 | 1.63.2 (62번 시작 전) | 1.63.3 (게시 전) |
|---|---|---|
| Rust (`npm run test:rust`) | 통과, cargo 시험 35건 | 통과, cargo 시험 40건(클록 5건 추가) |
| 정적 검사 | 오류 0 | 오류 0 |
| unit · interp · emu · firmware | 1380건: 1379 통과, 1 건너뜀 | 1382건(unit 1077 · interp 163 · emu 68 · firmware 74): 1381 통과, 1 건너뜀 |
| toolchain 묶음 1~7 | (1.63.2에서는 돌리지 않음. 1.63.1에서 전부 통과) | 392건(12 · 143 · 148 · 19 · 16 · 30 · 24): 전부 통과 |
| E2E | 137건: 136 통과, 1 건너뜀 | 137건: 136 통과, 1 건너뜀 |
| 패키지 | 3건: 2 통과, 1 건너뜀 | 3건: 2 통과, 1 건너뜀 |

- 1.63.3의 수치는 클록 트리 이전(62번 1단계 첫 모듈)이 들어간 판에서 쟀다 — 이 작업이 순서 변경(63 → 62) 전에 시작됐기 때문이다. toolchain 기준선은 1.63.3의 392건이다. 클록 쪽은 기준선 대신 1.63.2의 JavaScript 구현과 직접 비교했다(아래 단계별 결과).
- 건너뛰는 시험 3건은 조건부다: emu 1건(성능 측정, 환경 변수로 켬), E2E 1건, 패키지 1건(Release 자산이 있을 때만).
- toolchain `ra-course`의 "every FSP example builds and runs with contact bounce"는 실행 시간에 민감하다(에뮬레이터가 정해진 시간 안에 2000 ms를 못 따라가면 실패). 전체 실행 중 다른 작업(crate 내려받기)을 같이 했을 때 1번 실패했고, 조용한 상태에서 묶음 1과 그 파일을 다시 돌려 통과했다. 검사 중에는 PC에 다른 부하를 주지 않는다.

## ② 기능별 점검표

완료된 기능(38번은 보류)마다 그 기능을 확인하는 자동 검사다. 경로는 `tests/` 아래다. 여러 묶음에 걸친 기능은 대표 파일을 적었다.

| # | 기능 | 자동 검사 |
|---|---|---|
| 1 | ADC 연속 변환 | `unit/adc-continuous`, `e2e/adc-continuous`, `toolchain/adc-continuous` |
| 2 | FPB-RA6E1 보드 | `unit/ra6e1`, `unit/fpb-ra6e1-board`, `firmware/firmware-ra6e1`, `e2e/ra6e1`, `toolchain/ra-build` |
| 3 | CubeMX와 다른 점 메우기 | `unit/tim-basic`·`tim-advanced`·`tim-oc`·`tim-channels`·`dac-config`·`rtc-config`·`wdg-config`·`bus-config`·`uart-params`·`spi-params`·`i2c-params`·`adc-sampling`, `interp/adc-group`·`dma`·`timer-*`, 같은 이름의 `e2e/*`·`toolchain/*` |
| 4 | printf 실수 출력 | `unit/printf-float`, `interp/printf-formats` |
| 5 | 핀 과전압 경고 | `unit/pin-tolerance`, `e2e/pin-overvoltage` |
| 6 | 인터럽트 핸들러 중복 안내 | `unit/irq-duplicates`, `e2e/irq-duplicate` |
| 7 | 자동완성의 HAL 함수 | `e2e/completion`, `unit/c-symbols` |
| 8 | ELF의 DWARF 4 | `toolchain/dwarf-version`, `emu/elf` |
| 9 | 예제 코드를 USER CODE 구간 안에 | `unit/user-code`, `unit/regenerate`(모든 HAL 예제 다시 생성) |
| 10 | CubeIDE 프로젝트 가져오기 | `e2e/folder-import`, `unit/import-cases`·`import-startup`·`source-paths`, `toolchain/source-folders` |
| 11 | 모든 파일 수정 | `e2e/copy-to-project`, `e2e/project-structure`, `unit/project-overrides`, `toolchain/project-overrides`·`copied-files` |
| 12 | 드래그 앤 드롭 | `unit/file-drop`, `e2e/file-drop` |
| 13 | `.ioc`에서 회로 만들기 | `interp/ioc-circuit`·`ioc-circuit-edge`, `e2e/ioc-circuit`, `unit/ioc-real-files` |
| 14 | 프로젝트 전체 파일 구조 | `unit/project-structure`·`build-environment`·`explorer-tree`, `e2e/project-structure` |
| 15 | 꺼낸 탐색기가 활동 바로 돌아오기 | `e2e/shell`(side bar taken out … comes back) |
| 16 | 장치 Docs를 두 번 눌러도 유지 | `e2e/shell`(every activity pressed three times stays open), `e2e/docs` |
| 17 | 장치 더블클릭으로 속성 열기 | `e2e/shell`(double-click on a part opens its properties, double press of one part only) |
| 18 | RA6E1 강의 Day5 | `interp/course-programs`, `toolchain/ra-course`, `unit/fsp-interp` |
| 19 | RA 새 프로젝트 템플릿 | `e2e/ra-new-project` |
| 20 | RA 프로젝트의 e² studio 파일 구조 | `e2e/project-structure`(FPB-RA6E1 project shows src, ra_gen, …), `unit/build-environment` |
| 21 | RA Developer Assistance | `unit/ra-assistance`, `e2e/ra-assistance` |
| 22 | RASC와 같은 FSP 설정 화면 | `unit/ra-rasc`·`ra-names`, `e2e/ra-rasc` |
| 23 | 버튼 채터링 | `interp/button-bounce`, `toolchain/button-bounce` |
| 24 | RA6E1 도전 과제 | `toolchain/ra-course`, `unit/fsp-interp` |
| 25 | 탭 모두 닫기 | `e2e/tabs` |
| 26 | 다른 탭 닫기 | `e2e/tabs` |
| 27 | 프로젝트 트리 들여쓰기 | `e2e/project-structure`(indent one step per level) |
| 28 | 소스 파일 트리 | `e2e/project-structure`(source file list shows folders as a tree), `unit/explorer-tree` |
| 29 | 보드 회전 | `unit/board-rotation`, `e2e/board-rotation` |
| 30 | FPB-RA6E1 보드 모델 | `unit/fpb-ra6e1-board`, `unit/circuit` |
| 31 | 빌드 실패 뒤 실행 단추 | `e2e/build-failure` |
| 32 | RA SPI | `unit/ra-spi`, `emu/ra6e1-rspi`, `e2e/ra-spi`, `toolchain/ra-spi` |
| 33 | RA I2C 슬레이브 | `unit/ra-iic-slave`, `e2e/ra-iic-slave`, `toolchain/ra-iic-slave` |
| 34 | RA RTC | `unit/ra-rtc`, `e2e/ra-wdt-rtc`, `toolchain/ra-wdt-rtc` |
| 35 | RA 워치독 | `unit/ra-wdt`, `e2e/ra-wdt-rtc`, `toolchain/ra-wdt-rtc` |
| 36 | RA DMA·DTC·ELC | `unit/ra-transfer`, `e2e/ra-transfer`, `toolchain/ra-transfer` |
| 37 | RA 저전력 모드 | `unit/ra-lpm`·`ra-lpm-interp`·`ra6e1-lpm`, `e2e/ra-lpm`, `toolchain/ra-lpm` |
| 39 | RA 데이터 플래시 | `unit/ra-flash`, `e2e/ra-flash`, `toolchain/ra-flash` |
| 40 | RA CAN | `unit/ra-can`, `e2e/ra-can`, `toolchain/ra-can` |
| 41 | RA USB PCDC | `unit/ra-usb`, `e2e/ra-usb`, `toolchain/ra-usb` |
| 42 | RA 내장 해석기 실행 | `unit/fsp-interp`·`fsp-prelude-values`, `e2e/ra-interpreter`, `toolchain/fsp-interp-parity` |
| 43 | 주변장치별 `.c/.h` 생성 | `unit/peripheral-files`·`regenerate-couple`, `e2e/peripheral-files`, `toolchain/peripheral-files` |
| 44 | 예제의 printf·입력을 UART로 | `unit/stdio-uart`, `unit/serial-log`, `interp/stdio-strings`, `e2e/stdio-uart` |
| 45 | 프로젝트 구조의 파일을 바로 고치기 | `e2e/copy-to-project`, `unit/project-overrides` |
| 46 | USER CODE 밖 줄 흐림 없음 | `e2e/copy-to-project`(never faded) |
| 47 | 생성 전 "지워질 줄" 안내 없음 | `e2e/copy-to-project`(`#hal-replace-loss` 없음, 확인 창 내용) |
| 48 | RA RTC 시작 시각 기본값 PC 시각 | `unit/ra-rtc`(default start time) |
| 49 | ESP32·라즈베리파이 삭제 | `unit/project`·`stm32-boards`·`wireless`, `e2e/stm32-boards` |
| 50 | 다시 생성 뒤 로그 없음 | `e2e/copy-to-project`(생성 로그 확인), `unit/regenerate` |
| 51 | "주변장치별 .c/.h" 기본값 | `unit/docs-couple`·`examples-couple`·`rust-core`, `e2e/peripheral-files` |
| 52 | 한 파일 → 주변장치별 전환 오류 | `unit/regenerate-couple` |
| 53 | RA → STM32 보드 전환 오류 | `e2e/board-switch` |
| 54 | 빌드 수준 탭 | `unit/build-level`, `e2e/build-level`, `toolchain/build-level` |
| 55 | 확인 창 문구 삭제 | `e2e/copy-to-project`(확인 창의 자식 요소) |
| 56 | 탐색기의 프로젝트 트리 | `unit/explorer-tree`, `e2e/project-structure`·`copy-to-project` |
| 57 | 빠르게 토글하는 핀의 듀티 표시 | `unit/pin-duty`, `toolchain/pin-duty`, cargo `duty` |
| 58 | 의존성 업데이트 | 전체 묶음(앱 소스 변경 없음), 패키지 검사 |

자동 검사가 없는 기능은 없다. 다만 다음은 자동 검사로 확인하지 못한다 — 해당 단계 게시 전에 사용자 확인을 요청한다(⑥): 실물 보드의 굽기·디버그(OpenOCD·J-Link·gdb), 앱 창을 눈으로 본 모습. 1.64.0~1.66.0은 사용자 지시로 실물 보드 확인 결과 없이 게시했다(2026-12-29).

## ③ 결과 같음 비교

`tests/unit/examples-sweep`·`regenerate`(모든 예제의 생성 코드), `interp/examples`·`f103-examples`·`course-programs`(예제 실행 결과), `toolchain/arm-examples`·`ra-build`·`emu-accuracy`·`fsp-interp-parity`(빌드와 에뮬레이터 결과)가 보드 3종의 예제를 고정된 기대값과 비교한다. 62번의 각 묶음은 여기에 더해, 옮기는 모듈의 출력(생성 코드·프로젝트 파일·계산값)을 옮기기 전 JavaScript 구현의 출력과 전수 비교하는 시험을 같은 커밋에 넣는다(옮기기 전 값을 기록해 두고 비교).

## 단계별 결과

| 버전 | 단계 | 결과 같음 비교(③) | 게시 전 검사(④) |
|---|---|---|---|
| 1.63.3 | 62번 1단계: `clock-tree` → Rust `clock.rs` | 1.63.2의 `clock-tree.js`와 같은 입력 1,227,184건(F446 PLLM×PLLN×PLLP 전 범위와 분주 조합 385,337개 트리의 주파수·경고 문구, F103 전 공간, HCLK 0~200 MHz의 플래시 지연·오버드라이브, 타이머 클록 1~180 MHz, 화면 프리셋, 두 보드 예제 247개의 설정, 필드별 잘못된 값, .ioc 키 조합 36,960개): 값·키 순서·오류 문구 차이 0건. 검증하지 않은 트리 1건에서 NaN이 null로 온다(HANDOFF 1.63.3). 이 가운데 755건을 `tests/fixtures/clock-tree-1.63.2.json`으로 기록해 `tests/unit/clock-tree-recorded.test.js`가 비교한다. FPB-RA6E1의 클록은 `ra-config.js`에 있어 이번에 바뀌지 않았다 | 위 표의 1.63.3 열 |
| 1.63.4 | 62번 1단계 나머지: 타이머·UART·I2C/SPI·GPIO·기본값 → `periph.rs`, 계열 프로필·NVIC·ADC·DAC·워치독·RTC → `mcu.rs` | 옮기기 전(1.63.3)의 JavaScript와 같은 호출 47,417건(39,428 + 7,989): 차이 0건(지원하지 않는 계열의 오류 문구 33건 제외). 그 일부(2,338 + 1,010건)를 `tests/fixtures/moved/`에 기록해 `moved-to-rust.test.js`가 비교 | eslint 오류 0, Rust 검사 통과(cargo 시험 47건), unit 1079 · interp 163 · emu 68(1 건너뜀) · firmware 74 = 1384건 중 1383 통과, toolchain 묶음 1~7 392건(전체 실행에서 `ra-course` 1건 실패 → 묶음 1을 다시 돌려 통과), E2E 137건(전체 실행에서 135 통과·1 실패·1 건너뜀, 실패한 `shell`의 예제 미리보기 1건은 그 파일을 두 번 다시 돌려 통과), 패키지 검사 3건 중 2 통과·1 건너뜀. 두 실패는 시간에 기대는 시험이다(에뮬레이터 tick의 실시간 예산 `WALL_BUDGET_MS`, 30초 대기). 이번에 바꾼 코드는 두 경로에 없다. |
| 1.63.5 | 62번 2단계: C 정렬 → `cformat.rs`, 심볼·구조체 필드 → `csymbols.rs`, 소스 편집·소스 파일·IRQ 핸들러 → `csedit.rs` | 옮기기 전(1.63.4)의 JavaScript와 같은 호출 17,994건(13,824 + 4,170): 차이 0건(TypeError 문구 11건 제외). 그 일부(952 + 1,059건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 58건), unit 1081 · interp 163 · emu 68(1 건너뜀) · firmware 74 = 1386건 중 1385 통과, toolchain 묶음 1~7 392건 전부 통과, E2E 137건 중 135 통과·1 실패·1 건너뜀, 패키지 검사 3건 중 2 통과·1 건너뜀. E2E 실패 1건은 `copy`의 Ctrl+C 복사 시험으로, 클립보드를 읽으면 빈 글이 온다. 옮기기 전 코드(주 체크아웃 `ddc9eb7`)에서 같은 시험을 돌려도 똑같이 실패하므로 이 PC의 지금 클립보드 상태 때문이고 이번 변경과 무관하다(1.63.4 검사에서는 통과). CI의 E2E가 통과해야 Release가 게시된다. |
| 1.63.6 | 62번 3단계: HAL 생성기 → `halgen.rs`, Pinout 설정의 표·검사·문제 목록 → `mcuconfig.rs` | 옮기기 전(1.63.5)의 JavaScript와 같은 호출 409,062건(4,388 + 404,674): 차이 0건(오류 문구만 다른 6,564건 제외). 생성한 main.c 2,689개가 글자 단위로 같음. 그 일부(635 + 567건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 62건), unit 1083 · interp 163 · emu 68(1 건너뜀) · firmware 74 = 1388건 중 1387 통과, toolchain 묶음 1~7 392건 전부 통과, E2E 137건 중 135 통과·1 실패·1 건너뜀, 패키지 검사 3건 중 2 통과·1 건너뜀. E2E 실패 1건은 1.63.5 때와 같은 `copy`의 Ctrl+C 복사 시험이다(이 PC의 클립보드를 읽으면 빈 글이 옴 — 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). |
| 1.63.7 | 62번 3단계: 주변장치별 파일·generateHal → `pfiles.rs`, .ioc 가져오기·UART 콘솔 → `ioc.rs` | 옮기기 전(1.63.6)의 JavaScript와 같은 호출 36,033건(5,516 + 30,517): 차이 0건. 그 일부(158 + 270건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 67건), unit 1085 · interp 163 · emu 68(1 건너뜀) · firmware 74 = 1390건 중 1389 통과, toolchain 묶음 1~7 392건 전부 통과, E2E 137건 중 135 통과·1 실패·1 건너뜀, 패키지 검사 3건 중 2 통과·1 건너뜀. E2E 실패 1건은 앞의 두 버전과 같은 `copy`의 Ctrl+C 복사 시험이다(이 PC의 클립보드를 읽으면 빈 글이 옴 — 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). |
| 1.63.8 | 62번 3단계: .ioc 내보내기 → `iocout.rs`, 빌드 환경 → `buildenv.rs` | 옮기기 전(1.63.7)의 JavaScript와 같은 호출 27,829건(17,234 + 10,595): 차이 0건. 그 일부(539 + 129건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 70건). unit 1087 · interp 163 · emu 68 · firmware 74 = 1392건 중 1391 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과. E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.9 | 62번 3단계: RA 설정 → `raconfig.rs` | 옮기기 전(1.63.8)의 JavaScript와 같은 호출 199,031건: 차이 0건. 그 일부(1,195건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 73건). unit 1088 · interp 163 · emu 68 · firmware 74 = 1393건 중 1392 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과. E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.10 | 62번 3단계: RA 생성기 → `ragen.rs`(글은 `ragen_text.rs`) | 옮기기 전(1.63.9)의 JavaScript와 같은 호출 15,963건: 차이 0건. 그 일부(544건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 74건). unit 1089 · interp 163 · emu 68 · firmware 74 = 1394건 중 1393 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과(생성 파일로 FSP 예제를 빌드·실행하는 ra-course·ra-usb 포함). E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.11 | 62번 4단계: 고친 생성 파일의 재생성 처리 → `overrides.rs` | 옮기기 전(1.63.10)의 JavaScript와 같은 호출 24,703건: 차이 0건. 그 일부(80건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 75건). unit 1090 · interp 163 · emu 68 · firmware 74 = 1395건 중 1394 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과. E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.12 | 62번 4단계: 보드 표 → `boards.rs`, 장치 정의 → `devdefs.rs`, 부품 카탈로그 → `catalog.rs`(자료는 `data/*.json`), 초월 함수는 호스트 Math(`jsmath.rs`) | 옮기기 전(1.63.11)의 JavaScript와 같은 호출 14,673건(11,760 + 2,913): 차이 0건. 그 일부(549 + 739건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 78건). unit 1092 · interp 163 · emu 68 · firmware 74 = 1397건 중 1396 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과. E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.13 | 62번 4단계: 부품 정의·단자 위치 → `parts.rs`(부품별 기억은 `components.js`) | 옮기기 전(1.63.12)의 JavaScript와 같은 호출 35,036건: 차이 0건. 그 일부(879건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 79건). unit 1095 · interp 163 · emu 68 · firmware 74 = 1400건 중 1399 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과. E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.14 | 62번 4단계: 좌표·행렬 계산 → `geom.rs`(숫자 export), 핀·구멍 표 → `pins.rs`, 소수 읽기(`float_roundtrip`)·찍기(`js_number`)를 정확히 | 옮기기 전(1.63.13)의 JavaScript와 같은 호출 10,833건(9,087 + 1,746): 차이 0건. 그 일부(308 + 150건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 82건). unit 1097 · interp 163 · emu 68 · firmware 74 = 1402건 중 1401 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과. E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.15 | 62번 4단계: 꽂을 자리 찾기·브레드보드 이동 → `place.rs`, 자체 hypot(`hypot_fast`) | 옮기기 전(1.63.14)의 JavaScript와 같은 호출 1,089건: 차이 0건. 그 일부(57건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 83건). unit 1099 · interp 163 · emu 68 · firmware 74 = 1404건 중 1403 통과·1 건너뜀. toolchain 묶음 1~7 392건 전부 통과. E2E 137건 중 135 통과·1 건너뜀·1 실패(copy의 Ctrl+C 시험 — 이 PC의 클립보드를 읽으면 빈 글이 와서 옮기기 전 코드에서도 똑같이 실패, CI에서는 통과). 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.16 | 62번 4단계: 추가 보드 부품의 핀·넷·자리 → `devboards.rs` | 옮기기 전(1.63.15)의 JavaScript와 같은 호출 1,632건: 차이 0건. 그 일부(271건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, Rust 검사 통과(cargo 시험 84건). unit 1100 · interp 163 · emu 68 · firmware 74 = 1405건 중 1404 통과·1 건너뜀. toolchain 묶음 1~7 392건 중 390 통과·2 실패 — FPB-RA6E1 에뮬레이터가 정해진 실제 시간 안에 나아간 양을 보는 시험 2건(ra-course의 4비트 카운터, pin-duty의 LED1 깜빡임)으로, 검사 시점의 이 PC에서 에뮬레이터가 초당 약 5천2백만 사이클(필요 약 6천만)로 돌아 시간이 모자랐다. 직전 게시판(1.63.15)과 마이그레이션 이전 코드(1.63.2)도 같은 때 똑같이 실패해 이 변경과 무관함을 확인했다(CI에서는 통과해야 게시된다). E2E 137건 중 136 통과·1 건너뜀·실패 0. 패키지 검사 3건 중 2 통과·1 건너뜀. |
| 1.63.17 | 62번 4단계: 프로젝트 검사와 빈 프로젝트 → `project.rs` | 옮기기 전(1.63.16)의 JavaScript와 같은 호출 75,841건: 차이 0건. 그 일부(127건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, cargo 시험 88건 통과. unit 1101 · interp 163 · emu 68(1 건너뜀) · firmware 74 모두 통과. toolchain 묶음 1~7의 392건 모두 통과. E2E 137건 중 136 통과·1 건너뜀. 패키지 검사 3건 중 2 통과·1 건너뜀. 실패 0 |
| 1.63.18 | 62번 4단계: 코드·보드 초기화, CubeIDE 가져오기, Pinout 회로, USB 디스크립터 → `ptools.rs` | 옮기기 전(1.63.17)의 JavaScript와 같은 호출 5,069건: 차이 0건. 그 일부(60건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, cargo 시험 91건 통과. unit 1102 · interp 163 · emu 68(1 건너뜀) · firmware 74 모두 통과. toolchain 묶음 1~7의 392건 모두 통과. E2E 137건 중 136 통과·1 건너뜀. 패키지 검사 3건 중 2 통과·1 건너뜀. 실패 0 |
| 1.63.19 | 62번 4단계: 크기 조절, 보드 이동·회전, 표면 제거 → `edit.rs` | 옮기기 전(1.63.18)의 JavaScript와 같은 호출 78,720건(호출 뒤의 프로젝트 포함): 차이 0건. 그 일부(129건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0. cargo 시험 93건 통과 — 전체 검사 중의 첫 실행은 시험 실행 파일이 시작하자마자 죽었고(STATUS_ACCESS_VIOLATION, 디버그 빌드의 증분 링크 산출물이 깨진 것으로 봄), 다시 링크해 93건 통과와 WebAssembly가 커밋과 같음을 확인. unit 1103 · interp 163 · emu 68(1 건너뜀) · firmware 74 모두 통과. toolchain 묶음 1~7의 392건 모두 통과. E2E 137건 중 136 통과·1 건너뜀. 패키지 검사 3건 중 2 통과·1 건너뜀. 실패 0 |
| 1.63.24 | 62번 5단계 ②: ELF 읽기 → `emu/elf.rs` | 옮기기 전(1.63.23)의 JavaScript와 ELF 73개로 520,375건(결과 객체, 찾기 514,807건, 자르거나 바꾼 파일): 차이 0건 | eslint 오류 0, cargo 시험 112건 통과. unit·interp·emu·firmware 1410건 중 1409 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.25 | 62번 5단계 ③-1: 주변장치 모델의 틀, RCC(F446·F103)·FLASH·PWR·SYSCFG·EXTI·DBGMCU·CRC·IWDG·WWDG → `emu/periph.rs`, `emu/stm32/` | 옮기기 전(1.63.24) 모델과 같은 무작위 조작(레지스터 접근, 시간 진행, EXTI 입력, 워치독·PLL 시나리오) 1,884,000단계: 차이 0건. 기록 재현 시험 8건(2,081단계) | eslint 오류 0, cargo 시험 120건 통과. unit·interp·emu·firmware 1419건 중 1418 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.26 | 62번 5단계 ③-2: 타이머(TIM1~TIM14) → `emu/stm32/timer.rs` | 옮기기 전(1.63.25) 타이머와 같은 무작위 조작(레지스터 접근, 시간 진행, 핀 수준 변화, 클록·정지 비트 변경) 918,000단계: 차이 0건. 기록 재현 시험 12건(3,960단계) 추가 | eslint 오류 0, cargo 시험 123건 통과. unit·interp·emu·firmware 1430건 중 1429 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.27 | 62번 5단계 ③-3: DAC, DMA(F446·F103), ADC(F446·F103) → `emu/stm32/dac.rs`·`dma.rs`·`adc.rs` | 옮기기 전(1.63.26) 모델과 같은 무작위 조작(레지스터 접근, 시간 진행, 트리거, DMA 요청, 아날로그 입력 변경) 1,518,000단계: 차이 0건. 기록 재현 시험 12건(3,960단계) 추가 | eslint 오류 0, cargo 시험 125건 통과. unit·interp·emu·firmware 1442건 중 1441 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.28 | 62번 5단계 ③-4: RTC(F446·F103)·BKP, F103의 AFIO·FLASH·DBGMCU·PWR → `emu/stm32/rtc.rs`·`f1sys.rs`. 1.63.27의 CI 실패(ADC 껍데기에 `sampleCycles`·`conversionUs` 없음) 수정 | 옮기기 전(1.63.27) 모델과 같은 무작위 조작(레지스터 접근, 시각·알람·웨이크업 시나리오, 최대 약 1.3일 진행) 918,000단계: 차이 0건. 기록 재현 시험 12건(3,968단계)과 껍데기 멤버 시험 1건 추가 | eslint 오류 0, cargo 시험 128건 통과. unit·interp·emu·firmware 1455건 중 1454 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.29 | 62번 5단계 ③-5: 신호 기록(선·잡음·UART/I2C/SPI 해석·UART 수신 탐색) → `emu/stm32/signals.rs` | 옮기기 전(1.63.28) 모듈과 같은 무작위 조작(넣기, 프레임·구동, 잡음, 조회, 자르기, 해석, 수신기, 시간 진행) 900,000단계: 차이 0건. 기록 재현 시험 9건(2,400단계) 추가 | eslint 오류 0, cargo 시험 131건 통과. unit·interp·emu·firmware 1464건 중 1463 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.30 | 62번 5단계 ③-6: USART(F446·F103) → `emu/stm32/usart.rs`(핀·선에 그리기·바깥 연결은 JavaScript 껍데기) | 옮기기 전(1.63.29) 모델과 같은 무작위 조작(레지스터 접근, 송신, 바깥에서 오는 프레임, 잡음, 시간 진행) 918,000단계: 차이 0건. 기록 재현 시험 12건(3,960단계) 추가 | eslint 오류 0, cargo 시험 133건 통과. unit·interp·emu·firmware 1476건 중 1475 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.31 | 62번 5단계 ③-7: SPI(F446·F103, I2S 송신 포함) → `emu/stm32/spi.rs`(핀·장치 교환·선에 그리기는 JavaScript 껍데기) | 옮기기 전(1.63.30) 모델과 같은 무작위 조작(레지스터 접근, 송수신, 슬레이브 교환, 시간 진행) 918,000단계: 차이 0건. 기록 재현 시험 12건(4,150단계, I2S 묶음 시나리오 포함) 추가 | eslint 오류 0, cargo 시험 135건 통과. unit·interp·emu·firmware 1488건 중 1487 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.32 | 62번 5단계 ③-8: I2C(F446·F103, 마스터·슬레이브) → `emu/stm32/i2c.rs`(핀·버스 장치·선에 그리기·기록은 JavaScript 껍데기) | 옮기기 전(1.63.31) 모델과 같은 무작위 조작(레지스터 접근, 마스터 순서, 슬레이브로 받는 일, 장치의 NACK·클록 늘이기, 시간 진행) 918,000단계: 차이 0건. 기록 재현 시험 12건(3,961단계) 추가 | eslint 오류 0, cargo 시험 137건 통과. unit·interp·emu·firmware 1500건 중 1499 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.33 | 62번 5단계 ③-9: CAN(F446의 CAN1·2, F103의 CAN1) → `emu/stm32/can.rs` | 옮기기 전(1.63.32) 모델과 같은 무작위 조작(모드 전환, 필터, 송신 요청·중단, FIFO 해제, 버스에서 받기, 시간 진행) 918,000단계: 차이 0건. 기록 재현 시험 12건(3,965단계) 추가 | eslint 오류 0, cargo 시험 139건 통과. unit·interp·emu·firmware 1512건 중 1511 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.34 | 62번 5단계 ③-10: SD 카드·SDIO → `emu/stm32/sdcard.rs`·`sdio.rs`(블록은 JavaScript에 남김) | 옮기기 전(1.63.33) 모델과 같은 무작위 조작(명령, FIFO 읽기·쓰기, DMA, SPI 모드, 블록 장치, 시간 진행) 486,000단계: 차이 0건. 기록 재현 시험 8건(3,551단계) 추가 | eslint 오류 0, cargo 시험 141건 통과. unit·interp·emu·firmware 1520건 중 1519 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.35 | 62번 5단계 ③-11: DCMI → `emu/stm32/dcmi.rs`, GPIO 포트(F446·F103) → `gpio.rs`, ADC 공통 레지스터 → `adc.rs` | 옮기기 전(1.63.34) 모델과 같은 무작위 조작: DCMI 462,000단계, GPIO 458,000단계, ADC 공통 150,000단계 모두 차이 0건. 기록 재현 시험 20건(7,171단계) 추가 | eslint 오류 0, cargo 시험 147건 통과. unit·interp·emu·firmware 1540건 중 1539 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.36 | 62번 5단계 ③-12: 칩의 스케줄러와 시간 기준(F446·F103·RA6E1) → `emu/timecore.rs` | 옮기기 전(1.63.35) 스케줄러와 같은 무작위 조작 570,000단계, 옛 스케줄러를 쓰는 칩과 396,000단계: 차이 0건. 기록 재현 시험 6건(3,000단계)과 시간 기준 시험 추가 | eslint 오류 0, cargo 시험 150건 통과. unit·interp·emu·firmware 1548건 중 1547 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.37 | 62번 5단계 ③-13: RA6E1의 ELC·AGT·워치독·GPT·ADC12·DTC → `emu/ra6e1/` | 옮기기 전(1.63.36) 모델과 같은 무작위 조작 1,386,000단계(묶음 셋, 각 462,000): 차이 0건. 기록 재현 시험 24건(10,270단계) 추가. 가짜 SoC를 쓰는 기존 RA 단위 시험 그대로 통과 | eslint 오류 0, cargo 시험 163건 통과. unit·interp·emu·firmware 1565건 중 1564 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.38 | 62번 5단계 ③-14: RA6E1의 DMAC·RTC·SCI·RSPI → `emu/ra6e1/` | 옮기기 전(1.63.37) 모델과 같은 무작위 조작 924,000단계(묶음 둘, 각 462,000): 차이 0건. 기록 재현 시험 16건(7,056단계) 추가 | eslint 오류 0, cargo 시험 174건 통과. unit·interp·emu·firmware 1589건 중 1588 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.39 | 62번 5단계 ③-15: RA6E1의 RIIC·플래시 시퀀서 → `emu/ra6e1/`. 1.63.38의 RTC 기록 시험이 시간대를 타던 것 수정(1.63.38은 게시되지 않음) | 옮기기 전(1.63.38) 모델과 같은 무작위 조작 948,000단계(모델 둘, 각 474,000): 차이 0건. 기록 재현 시험 16건(7,044단계) 추가, RA 기록 시험을 세 시간대에서 확인 | eslint 오류 0, cargo 시험 180건 통과. unit·interp·emu·firmware 1605건 중 1604 통과·1 건너뜀(이 PC의 시간대와 TZ=UTC 둘 다). E2E 137건 중 135 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.40 | 64번: Clock 탭에서 원하는 클록 값으로 설정 맞추기(Rust `clock.rs` `solve`). 62번 5단계 ③-16: RA6E1 CAN → `emu/ra6e1/can.rs` | 설정 찾기: Rust 시험 2건, 단위 시험 1건, 화면 시험 1건 추가(기존 Clock 화면 시험도 통과). CAN: 옮기기 전 모델과 474,000단계 차이 0건, 기록 재현 시험 8건 추가 | eslint 오류 0, cargo 시험 185건 통과. unit·interp·emu·firmware 1614건 중 1613 통과·1 건너뜀. E2E 138건 중 136 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.41 | 64번 2차: 적은 클록 값을 적는 즉시 판단(Rust `clock.rs` `solve`의 `missed`, `clock-ui.js` `judge`). 코드 지도(`scripts/build-codemap.mjs`) | Rust 시험 1건 추가, 단위·화면 시험에 표시·사유·"반영" 확인 추가. 전체 검사 통과 | eslint 오류 0, cargo 시험 186건 통과. unit·interp·emu·firmware 1614건 중 1613 통과·1 건너뜀. E2E 138건 중 136 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 CI가 본다 |
| 1.63.42 | 64번 3차: "반영" 버튼을 run-button 색으로, 오른쪽 끝에, 옆의 안내 문구 삭제 | 화면 시험에 색·자리·문구 확인 추가 | eslint 오류 0, cargo 시험 186건 통과. unit·interp·emu·firmware 1614건 중 1613 통과·1 건너뜀. E2E 138건 중 136 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 CI가 본다 |
| 1.63.43 | 65번: STM32 CAN — Pinout CAN1/CAN2(Rust `canconfig.rs`), 해석기 `hal-can.js`, 버스 `can-bus.js`(트랜시버·가상 노드), 에뮬레이터 훅, 예제 3개 | Rust 5건, 해석기 5건, 에뮬레이터 3건, 화면 2건 추가. 기록 재현 10개 항목 갱신(changed 표시). 기존 예제 전수 시험 통과 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1625건 중 1624 통과·1 건너뜀. E2E 140건 중 138 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 CI가 본다 |
| 1.63.44 | 66번: 한 회로의 STM32 보드끼리 CAN(`can-bus.js` peers, `stm32-boards.js` linkCanBoards), 예제 STM32·STM32 CAN 통신 | 단위 4건, 화면 1건, toolchain 1건(CI) 추가. 보드 간 예제 시험(수·배선) 갱신 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1629건 중 1628 통과·1 건너뜀. E2E 141건 중 139 통과·2 건너뜀(ARM GCC 없음). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 CI가 본다 |
| 1.63.45 | 67번: 의존성 업데이트(Electron 45.6.1, DOMPurify 3.5.1, Monaco 0.58.0, ESLint 10.16.0, Playwright 1.65.2 …), overrides 보강(tar 8.1.5 등), GitHub Actions 최신 | 기능 변경 없음. 전체 검사와 패키지 검사로 확인 | eslint 오류 0(ESLint 10.16.0), cargo 시험 191건 통과. unit·interp·emu·firmware 1629건 중 1628 통과·1 건너뜀. E2E 141건 중 139 통과·2 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.46 | 68번: 시작 화면·기본 폴더·폴더 자동 저장·밖에서 바뀐 파일 처리(`desktop/projects.cjs`, `project-folder-ui.js`, `app-core.js`) | 단위 4건, 화면 2건 추가. 기존 화면 시험은 시작 화면이 꺼진 시험 프로필에서 그대로 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1633건 중 1632 통과·1 건너뜀. E2E 143건 중 141 통과·2 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.47 | 1.63.46의 내용 게시. toolchain의 보드 간 CAN 시험을 컴파일러에 따라 달라지는 응답 횟수에 매이지 않게 고침 | 앱 코드 변경 없음. 고친 시험을 이 PC의 ARM GCC로 통과 | 1.63.46의 검사 + 빌드·패키지 검사 재실행 |
| 1.63.48 | 69번: 회로 파일 여러 개 가져오기, 파일 창이 마지막으로 가져온 폴더에서 열림(`desktop/projects.cjs`, `main.cjs`, `project-folder-ui.js`) | 단위 시험 덧붙임, 화면 1건 추가(파일 창은 시험이 답함). 하나만 가져오는 길(앱 안 "회로 불러오기", 끌어다 놓기)은 그대로 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1633건 중 1632 통과·1 건너뜀. E2E 144건 중 142 통과·2 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.49 | 70번: 시작 화면·새 프로젝트 화면의 배치(카드는 기존 선택 칸에서 그림), 시작 화면 창 크기. RA 프로젝트에서 HAL 예제를 NUCLEO 핀 표로 만들게 고침(`hal-examples.js`) | 화면 1건 추가·1건에 덧붙임. 예제 268개를 세 가지 편집 보드로 만들어 결과가 같음. 새 프로젝트 창을 쓰는 기존 화면 시험은 그대로 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1633건 중 1632 통과·1 건너뜀. E2E 145건 중 143 통과·2 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.50 | 62번 5단계 ③-17: RA6E1의 USBFS 모델과 PC를 Rust로(`emu/ra6e1/usbfs.rs`, `usbfs.js`는 껍데기) | 옮기기 전 모델의 기록 8개(10,026단계) 재생이 같음. 실제 펌웨어·단위·toolchain(10건, 두 엔진) 통과 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1641건 중 1640 통과·1 건너뜀. E2E 145건 중 143 통과·2 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.51 | 71·72번: 프로젝트 폴더에 .ioc, CMakeLists.txt, stm-simulator/를 씀(`workspace.cjs`, `iocout.rs`, `buildenv.rs`). 프로젝트 파일의 읽기·쓰기와 밖에서 바뀐 파일 확인은 그대로(새 파일은 그 대상이 아님) | 단위 시험 덧붙임, CMake 빌드 시험 추가(로컬에서 CLion의 CMake로 5개 프로젝트). 폴더 파일 목록을 보는 기존 시험 둘의 기대값을 고침 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1641건 중 1640 통과·1 건너뜀. E2E 145건 중 143 통과·2 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.52 | 73번: .ioc 내보내기의 형식(핀 Mode, 공유 신호, 가상 핀, CubeMX 핀 이름, 매개변수 목록, 클록, 발진기 핀 — `iocout.rs`). 가져오기는 그대로 | 앱의 왕복 시험은 새 형식으로 통과(HSE일 때 발진기 핀이 Reserved로 돌아오는 것만 기대값 변경), 기록 140건 갱신. CubeMX로 F103RB 18가지 코드 생성 확인 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1641건 중 1640 통과·1 건너뜀. E2E 145건 중 142 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.53 | 32비트 타이머의 마스크 값을 부호 없는 값으로(`emu/stm32/timer.rs`), 시작 화면 창 1280×960 | 16비트 타이머와 최상위 비트가 서지 않은 값은 그대로: 타이머 기록 재생 통과. 새 시험 3건(고치기 전에는 끝나지 않음) | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1644건 중 1643 통과·1 건너뜀. E2E 145건 중 142 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.54 | 타이머의 CNT > ARR(`emu/stm32/timer.rs`), 동기식 USART의 `IPParameters` 순서·DCMI 핀 모드(`iocout.rs`), DCMI 핀 초기화(`halgen.rs`, `hal.js`), 카메라 예제의 핀 | CNT ≤ ARR인 타이머는 그대로(나머지 기록 재생 통과, 달라진 8개는 처음 달라지는 단계가 CNT·ARR 쓰기). DCMI가 없는 Pinout의 생성 코드와 `.ioc`는 그대로(.ioc 왕복 시험 통과). 예제 실행·배선 시험 통과 | eslint 오류 0, cargo 시험 191건 통과. unit·interp·emu·firmware 1651건 중 1650 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.55 | 62번 5단계 ③-18: RA6E1의 System·Icu·Ports·RegisterFile을 Rust로(`emu/ra6e1/chip.rs`, `soc.js`의 클래스는 면) | 옮기기 전 모델의 기록 16개(8,323단계) 재생 일치. RA 펌웨어 시험·저전력·리셋 시험 통과. 속도 같음(38~40초) | eslint 오류 0, cargo 시험 194건 통과. unit·interp·emu·firmware 1668건 중 1667 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.56 | 62번 5단계 ③-19: RA6E1의 저전력 모델을 Rust로(`emu/ra6e1/lpm.rs`, `lpm.js`는 면), 시스템 블록이 저전력 모델에 묻는 범위 | 옮기기 전 모델의 기록 18개(9,403단계)와 칩 블록의 기록 16개 재생 일치. 저전력·리셋 단위 시험, RA 펌웨어 시험 통과. 속도 같음 | eslint 오류 0, cargo 시험 197건 통과. unit·interp·emu·firmware 1687건 중 1686 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.57 | 62번 5단계 ④-1: 코어의 주변장치 접근을 Rust 버스가 직접 처리(`emu/mod.rs`), 호출 중인 모델을 Rust가 넘김(`periph.rs`, `rust.js`) | 펌웨어 55개를 두 길로 돌려 상태 전부가 같음. 옮긴 모델의 기록 재생 전부 통과. 없는 주변장치의 버스 폴트·클록 게이팅 같음 | eslint 오류 0, cargo 시험 197건 통과. unit·interp·emu·firmware 1691건 중 1690 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.58 | 62번 5단계 ④-2: 모델의 예약 이벤트를 시간 코어가 직접 호출(`timecore.rs`), 시각·클록·정지 상태를 버스가 답함(`periph.rs`, `mod.rs`) | 펌웨어 55개의 두 길 비교 일치(이벤트 순서·시각 포함). 옮긴 모델의 기록 재생 전부 통과 | eslint 오류 0, cargo 시험 197건 통과. unit·interp·emu·firmware 1691건 중 1690 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.59 | 62번 5단계 ④-3: `machine.run`의 조각 루프를 Rust에서(`cpu.rs`의 `run_slices`), SCS의 진행 위치를 Rust가 듦 | 펌웨어 55개의 두 길 비교 일치. 기계 이벤트·SysTick이 있는 루프 비교 시험. 기록 재생 전부 통과 | eslint 오류 0, cargo 시험 197건 통과. unit·interp·emu·firmware 1692건 중 1691 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.60 | 62번 5단계 ④-4: 인터럽트 선 묶음을 Rust 버스가 관리(`mod.rs`), 타이머의 트리거 사용 여부·PWM 옵션을 버스가 답함 | 기록 재생 전부 통과(선·키의 순서 포함). 펌웨어 55개의 두 길 비교 일치 | eslint 오류 0, cargo 시험 197건 통과. unit·interp·emu·firmware 1692건 중 1691 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.61 | 62번 6단계 ①: C 파서를 Rust로(`cparse.rs`, `parser.js`는 부르는 층) | 예제 소스 전부에서 트리가 같음. 거절하는 소스와 무작위로 망가뜨린 소스에서 문구·위치가 같음. 인터프리터 시험 전부 통과 | eslint 오류 0, cargo 시험 202건 통과. unit·interp·emu·firmware 1695건 중 1694 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.62 | 62번 6단계 ②: 전처리기(`cprep.rs`)와 중복 핸들러 검사(`irqdup.rs`)를 Rust로 | 예제 프로젝트 전부에서 전처리 결과와 줄 지도가 같음. 거절·무작위 소스에서 문구·위치가 같음. 중복 핸들러 결과가 같음 | eslint 오류 0, cargo 시험 208건 통과. unit·interp·emu·firmware 1700건 중 1699 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.63 | 62번 6단계 ③: `compileHal`·HAL 구조체 표(`chal.rs`)와 `c-inline`(`cinline.rs`)을 Rust로 | 예제 전부에서 프로그램이 같음. 거절·무작위 소스에서 문구·위치가 같음. 부품 설명 화면이 펼치는 글이 같음 | eslint 오류 0, cargo 시험 212건 통과. unit·interp·emu·firmware 1705건 중 1704 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.64 | 62번 6단계 ④: 인터프리터의 실행기를 Rust로(`interp/`, `runtime.js`는 일정과 어댑터용 객체) | 예제 284개의 실행 기록(틱마다 단계 수·시간·핀·출력)이 옮기기 전과 같음. 스케치·디버거가 두 실행기에서 같음. 기존 인터프리터 시험 전부 통과 | eslint 오류 0, cargo 시험 215건 통과. unit·interp·emu·firmware 1708건 중 1707 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.65 | 62번 6단계 ⑤: 실행 중인 프로그램의 C 라이브러리(printf·문자열 함수·바이트 변환)를 Rust로(`interp/stdio.rs`) | 함수 221건의 결과와 변수 내용, printf 형식 5,000개, %f·%e 자릿수가 옮기기 전과 같음 | eslint 오류 0, cargo 시험 216건 통과. unit·interp·emu·firmware 1711건 중 1710 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.66 | 62번 6단계 ⑥·⑦: 버퍼의 바이트 보기(`interp/bytes.rs`)와 HAL NVIC 모델(`halnvic.rs`)을 Rust로 | 버퍼 읽기·쓰기 900건, NVIC 조작 7,200단계가 옮기기 전과 같음. 예제 실행 기록 그대로 | eslint 오류 0, cargo 시험 217건 통과. unit·interp·emu·firmware 1715건 중 1714 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.67 | 62번 6단계 ⑧: 워치독 어댑터를 Rust로(`interp/halwdg.rs`), Rust 쪽 어댑터의 이벤트·인터럽트 작업 통로. 파일 저장 뒤 폴더 자동 저장이 상태 문구를 덮어쓰던 경합 수정 | 워치독 프로그램 58개의 실행 기록이 옮기기 전과 같음. 저장 E2E 3건 통과 | eslint 오류 0, cargo 시험 217건 통과. unit·interp·emu·firmware 1717건 중 1716 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.68 | 62번 6단계 ⑨: RTC 어댑터를 Rust로(`interp/halrtc.rs`) | RTC 프로그램 73개의 실행 기록과 상수 표가 옮기기 전과 같음 | eslint 오류 0, cargo 시험 218건 통과. unit·interp·emu·firmware 1719건 중 1718 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.69 | 62번 6단계 ⑩: 타이머 어댑터를 Rust로(`interp/haltim.rs`) | 타이머 프로그램 86개의 실행 기록(출력, 5 ms마다의 핀·단계 수)이 옮기기 전과 같음. DMA·DAC·ADC 트리거 시험과 예제 기록 그대로 | eslint 오류 0, cargo 시험 218건 통과. unit·interp·emu·firmware 1720건 중 1719 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.70 | 62번 6단계 ⑪: DMA 전송 엔진을 Rust로(`interp/haldma.rs`) | DMA 프로그램 53개의 실행 기록(출력, 1 ms마다의 핀·단계 수)이 옮기기 전과 같음. UART·ADC·SPI·I2C·PWM·DAC·DCMI·SDIO의 DMA 시험 그대로 | eslint 오류 0, cargo 시험 219건 통과. unit·interp·emu·firmware 1775건 중 1774 통과·1 건너뜀. E2E 146건 중 143 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.71 | 62번 6단계 ⑫~⑭: DAC, 동기 USART, CAN 어댑터를 Rust로 / CAN 모델의 메일박스·절전, 폴더 충돌 창 결함 수정 | DAC 프로그램 53개(1 ms마다의 핀 전압)와 USART 프로그램 46개(CK·TX·RX 파형 포함), CAN 프로그램 47개의 실행 기록이 옮기기 전과 같음. CAN 세 프레임 연속 송신, 중단, 절전 콜백. 충돌 창이 한 번만 물음 | eslint 오류 0, cargo 시험 221건 통과. unit·interp·emu·firmware 1932건 중 1931 통과·1 건너뜀. E2E 147건 중 144 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.72 | 62번 6단계 ⑮⑯: 카메라 인터페이스와 SD 카드(FAT32, FatFs, HAL_SD)를 Rust로 | DCMI 프로그램 21개, SD 프로그램 38개의 실행 기록과 무작위 파일 작업 420번의 이미지가 옮기기 전과 같음 | eslint 오류 0, cargo 시험 224건 통과. unit·interp·emu·firmware 1996건 중 1995 통과·1 건너뜀. E2E 147건 중 144 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.73 | 62번 6단계 ⑰⑱: HAL 본체의 GPIO·클록·ADC·표준 함수와 UART·I2C·SPI를 Rust로 | HAL 프로그램 89개의 실행 기록(핀, 시각, 버스 보고)이 옮기기 전과 같음. DMA·보드 연결·예제 기록 그대로 | eslint 오류 0, cargo 시험 224건 통과. unit·interp·emu·firmware 2086건 중 2085 통과·1 건너뜀. E2E 147건 중 144 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.74 | 62번 6단계 ⑲: HAL의 인터럽트 대기열·NVIC·초기화 검사·표준 입출력 훅·PWM DMA를 Rust로 | HAL 프로그램 96개의 실행 기록(파형 포함)이 옮기기 전과 같음. RA의 _write·_read 훅 그대로 | eslint 오류 0, cargo 시험 224건 통과. unit·interp·emu·firmware 2093건 중 2092 통과·1 건너뜀. E2E 147건 중 144 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.75 | 62번 6단계 ⑳: FSP 대리 헤더와 프로젝트 컴파일을 Rust로 | RA 예제의 프로그램과 무작위 설정의 헤더 글이 옮기기 전과 같음. 오류 메시지와 위치 그대로 | eslint 오류 0, cargo 시험 226건 통과. unit·interp·emu·firmware 2097건 중 2096 통과·1 건너뜀. E2E 147건 중 144 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.76 | 62번 6단계 ㉑㉒: FSP의 데이터 플래시·CAN·USB 드라이버를 Rust로. 기다릴 수 없는 콜백의 플래시 호출이 앱을 멈추던 오류와 DTC의 지나간 포인터 오류 수정 | FSP 프로그램 540개의 실행 기록이 옮기기 전과 같음(UTC와 Asia/Seoul에서). 슬레이브 콜백에서 지우고 쓰기가 끝남 | eslint 오류 0, cargo 시험 226건 통과. unit·interp·emu·firmware 2639건 중 2638 통과·1 건너뜀. E2E 147건 중 144 통과·3 건너뜀. 패키지 검사 4건 중 3 통과·1 건너뜀 |
| 1.63.77 | 62번 6단계 ㉓㉔: FSP 어댑터의 나머지(핀·인터럽트·UART·타이머·ADC·IIC·SPI·RTC·워치독·저전력·전송)를 Rust로, c-types.js 삭제 | FSP 프로그램 559개의 실행 기록이 로그 한 줄 외에 옮기기 전과 같음. 리셋을 넘는 원인 플래그와 핀 유지 | 단위 2658개(2657 통과, 1 건너뜀), E2E 147개(144 통과, 3 건너뜀), 빌드 성공, 패키지 시험 4개(3 통과, 1 건너뜀) |
| 1.63.78 | 62번 7단계 ①~③: 신호 기록기·파형·디코더·잡음, I²C·SPI 부품, 시간을 두고 회로를 보는 부품과 버튼 튐을 Rust로 | 예제 288개를 1.63.77과 나란히 14,688단계 비교: 차이 0건. 묶음별 비교 837,933단계: 차이 0건 | eslint 오류 0, cargo 시험 238건 통과. unit·interp·emu·firmware 2665건 중 2664 통과·1 건너뜀. toolchain 403건 중 400 통과(2건은 단독 재실행에서 통과)·3 건너뜀. E2E 147건 중 146 통과·1 건너뜀. 패키지·업데이트 도우미 4건 통과 |
| 1.63.79 | 62번 7단계 ④~⑥: 기록기·디버그 값 읽기, 버스, 무선 모듈, CAN·I2S 예제의 HAL을 Rust로 | 예제 288개를 1.63.78과 나란히 14,688단계 비교: 차이 0건. 묶음별 비교: 차이 0건 | eslint 오류 0, cargo 시험 251건 통과. unit·interp·emu·firmware 2,682건 중 2,681 통과·1 건너뜀. toolchain 403건 중 400건 통과(1건은 단독으로 다시 돌려 통과), 3건은 CubeMX·CMake가 없어 건너뜀. 다시 돌린 것은 부하에 민감한 `board-links`이고, 세 묶음을 동시에 돌리던 중 실패했다. E2E 147건(146 통과, 1 건너뜀), 패키지·업데이트 도우미 4건 통과. |
| 1.63.80 | 62번 7단계 ⑦: 부품 모델·디버거·보드 함수·보드 여러 개의 계산을 Rust로(7단계 완료) | 예제 288개를 1.63.78과 나란히 14,688단계 비교: 차이 0건. 묶음별 비교: 차이 0건 | eslint 오류 0, cargo 시험 255건 통과. 단위 1,149·해석기 1,134·에뮬레이터 329(건너뜀 1)·펌웨어 94건 통과, 실패 0. 툴체인 400건 통과(건너뜀 3), 실패 0. E2E 146건 통과(건너뜀 1), 실패 0. |
| 1.63.81 | 62번 8단계 ①~③: 예제 배치·예제·F103 이식을 Rust로 | 배치 3,100건, 예제 4,197건을 1.63.78과 비교: 차이 0건 | eslint 오류 0, cargo 시험 258건 통과. 단위 1,152건, 해석기 1,134건, 에뮬레이터 329건(건너뜀 1), 펌웨어 94건 통과. 실제 툴체인 7조각 400건 통과, 건너뜀 3(`board-links`의 I²C 1건은 다른 작업과 겹쳐 실패했다가 단독으로 다시 돌려 3건 모두 통과). E2E 146건 통과, 건너뜀 1. |
| 1.63.82 | 62번 8단계 ④·⑤: Docs 도구·RA Developer Assistance·회로 진단·카메라를 Rust로(8단계 완료) | Docs 16,477건, RA 3,038건, 회로 진단·카메라를 옮기기 전과 비교: 옛 코드가 내부 오류를 내던 62건 말고 차이 0건 | eslint 오류 0, cargo 시험 268건 통과. 단위 1,161건, 해석기 1,134건, 에뮬레이터 329건(건너뜀 1), 펌웨어 94건 통과. 실제 툴체인 7조각 400건 통과, 건너뜀 3, 실패 0. 다른 작업과 겹치면 느려지는 `board-links`는 단독으로도 다시 돌려 3건 모두 통과. E2E 146건 통과, 건너뜀 1. |
| 1.64.0 | 59번 Tauri 전환, 62번 9단계(데스크톱 로직을 Rust로) | E2E의 기대값을 바꾸지 않고 모두 통과. 1.63.82에서 업데이트해 설정 5개·회로·코드가 같음 | eslint·clippy 오류 0, cargo 시험 305건 통과. 단위·해석기·에뮬레이터·펌웨어 2,691건 통과, 건너뜀 1(옮긴 26건은 cargo 시험에 있어 합치면 1.63.82보다 11건 많음). 실제 툴체인 7조각 400건 통과, 건너뜀 3. 이 중 `board-links`의 I²C 1건은 다른 시험과 겹쳤을 때 실패했고, 단독으로 다시 돌려 3건 모두 통과. E2E 146건 통과, 건너뜀 1, 실패 0. 패키지 검사 5건 통과 |
| 1.65.0 | 60번 코드 모듈화 | 화면·동작·생성 코드가 1.64.0과 같음(E2E·생성 코드 기준 자료의 기대값을 바꾸지 않고 통과) | eslint·clippy 오류 0, cargo 시험 305건 통과. 단위·interp·emu·firmware 2,691건 통과(1건 건너뜀). 툴체인 400건 통과(3건 건너뜀). E2E 146건 통과(1건 건너뜀), 실패 0. 1.64.0과 같은 수다. |
| 1.66.0 | 61번 기능 최적화 | 화면·동작·시뮬레이션 결과·펌웨어가 1.65.0과 같음(기대값을 바꾸지 않고 통과), 다시 빌드한 펌웨어가 처음 빌드와 같음 | eslint·clippy 오류 0, cargo 시험 310건 통과. 단위 2,692건 통과·1건 건너뜀(1.65.0보다 1건 많음). 도구 체인 401건 통과·3건 건너뜀(1건 많음). E2E 146건 통과·1건 건너뜀, 실패 0. |
| 1.63.23 | 62번 5단계 ①: CPU 코어·메모리·SCS·NVIC → `emu/` | 옮기기 전(1.63.22)의 JavaScript 코어와 무작위 명령 약 596만 단계를 한 단계씩 비교: 차이 0건. perf.elf의 명령 수·사이클 수 같음, 42.2 → 52.0 MIPS | eslint 오류 0, cargo 시험 109건 통과. unit·interp·emu·firmware 1410건 중 1409 통과·1 건너뜀(emu 68 · firmware 74 포함). E2E 137건 중 135 통과·2 건너뜀(ARM GCC가 없는 PC라 에뮬레이터 빌드 2건). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음(에뮬레이터로 실제 빌드한 펌웨어를 돌리는 392건)은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.22 | 62번 4단계: 끝점 조회·배선 끝 → `ends.rs`, 회로 편집(상자 선택·꺾임점·붙여넣기) → `cedit.rs` | 옮기기 전(1.63.21)의 JavaScript와 같은 호출 129,724건(배선 끝 109,568 + 회로 편집 20,156): 차이 0건. 그 일부(38 + 32건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, cargo 시험 107건 통과. unit·interp·emu·firmware 1410건 중 1409 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC가 없는 PC라 에뮬레이터 빌드 2건). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 도구가 없어 건너뛰며 CI가 본다 |
| 1.63.21 | 62번 4단계: 자동 배선 → `route.rs`, 핀 허용 전압 → `tolerance.rs` | 옮기기 전(1.63.20)의 JavaScript와 같은 호출 7,640건(자동 배선 1,353 + 핀 허용 전압 6,287): 차이 0건. 그 일부(36 + 909건)를 `tests/fixtures/moved/`에 기록 | eslint 오류 0, cargo 시험 102건 통과. unit·interp·emu·firmware 1408건 중 1407 통과·1 건너뜀. E2E 137건 중 135 통과·2 건너뜀(ARM GCC가 없는 PC라 에뮬레이터 빌드 2건). 패키지 검사 4건 중 3 통과·1 건너뜀. toolchain 묶음은 이 PC에 ARM GCC·STM32Cube·FSP가 없어 건너뛰며 CI가 본다 |
| 1.63.20 | 62번 4단계: 회로의 넷 구성과 풀이 → `circuit.rs` | 옮기기 전(1.63.19)의 JavaScript와 같은 회로·핀·버튼·시간 41,830건(전압·전류·넷): 차이 0건. 풀이 89건을 `tests/fixtures/circuit/`에 기록 | eslint 오류 0, cargo 시험 95건 통과. unit 1104 · interp 163 · emu 68(1 건너뜀) · firmware 74 모두 통과. toolchain 묶음 1~7(392건)은 전체 검사에서 390 통과·2 실패 — 실패는 FPB-RA6E1 에뮬레이터의 실제 시간 진행을 보는 시험 2건(ra-course 4비트 카운터, pin-duty LED1 깜빡임; 1.63.16 때와 같은 시험)이고, 묶음 5·6을 다시 돌려 46건 모두 통과했다. 두 시험 파일을 새 코드와 직전 판(1.63.19)으로 번갈아 3회씩 돌리면 새 코드는 3회 모두 통과, 직전 판은 1회 실패해 변경과 무관하게 이 PC에서 흔들리는 시험이다(소요 시간은 새 코드가 약 5% 김). E2E 137건 중 136 통과·1 건너뜀. 패키지 검사 3건 중 2 통과·1 건너뜀 |
