// Writes docs/CODEMAP.md (where each feature's code is, with the commits that made it) and docs/CODEMAP-HISTORY.md
// (every version in order, with its commits) from the areas below and the git history.
//   node scripts/build-codemap.mjs
// The areas are written by hand: a title, what the code does, and the files (a path, or a path ending in `*`). The
// commits, versions and dates come from git, so the two files are made again after a change rather than edited.
import { execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import path from 'node:path';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const git = (...args) => execFileSync('git', ['-C', root, '-c', 'core.quotepath=false', ...args], { encoding: 'utf8', maxBuffer: 1 << 28 });

// ---------------------------------------------------------------- the areas (in the order they first appeared)
const AREAS = [
  ['회로 편집기: 캔버스·부품 배치·배선', '부품을 놓고 옮기고 돌리는 일, 핀 좌표, 전선 그리기·자동 경로, 브레드보드, 화면 그리기. 좌표·배치·경로 계산은 Rust.',
    ['src/app.js', 'src/app-*', 'src/components.js', 'src/render.js', 'src/part-render.js', 'src/part-controls.js', 'src/placement.js', 'src/pins.js', 'src/geometry.js', 'src/circuit-edit.js', 'src/wire-*', 'src/surfaces.js', 'src/surface-move.js', 'src/resize.js', 'src/resize-apply.js', 'src/canvas-*', 'src/breadboards.js', 'src/inspector.js', 'src/common.js', 'src/style.css', 'src/interaction.css',
      'rust/stm-core/src/geom.rs', 'rust/stm-core/src/pins.rs', 'rust/stm-core/src/place.rs', 'rust/stm-core/src/edit.rs', 'rust/stm-core/src/cedit.rs', 'rust/stm-core/src/route.rs', 'rust/stm-core/src/ends.rs'],
    'tests/unit, tests/e2e (shell·canvas·wire)'],
  ['회로 해석: 전기 계산·진단·핀 경고', '넷 묶기와 전압·전류 계산, 회로 진단 문구, 5 V 비허용 핀 경고(5번), 빠르게 토글하는 핀의 평균 밝기(57번). 계산은 Rust.',
    ['src/engine.js', 'src/circuit-diagnostics.js', 'rust/stm-core/src/cdiag.rs', 'src/catalog-topology.js', 'src/pin-tolerance.js', 'src/pin-duty.js', 'src/diagnostics.js', 'rust/stm-core/src/circuit.rs', 'rust/stm-core/src/circuit/*', 'rust/stm-core/src/tolerance.rs', 'rust/stm-core/src/duty.rs'],
    'tests/unit (engine·circuit·tolerance), tests/fixtures/moved'],
  ['프로젝트 파일: 저장·열기·검증·가져오기', '프로젝트 폴더(68번: 시작 화면·최근 목록·폴더 자동 저장, 69번: 회로 파일 여러 개 가져오기 `adoptFiles`·가져온 폴더 기억 `importFolder` — `project-folder-ui.js`, `app-core.js`의 `saveFolderNow`, 데스크톱 쪽은 `rust/stm-desktop/src/projects.rs`·`workspace.rs`), .stm32lab 프로젝트의 형식과 검증, 소스 파일 목록, 펌웨어·CubeIDE 프로젝트 가져오기(10번), 끌어다 놓기(12번), 파일별 고친 내용(45번). 검증·도구는 Rust.',
    ['src/project.js', 'src/project-overrides.js', 'src/firmware-import.js', 'src/source-files.js', 'src/file-drop.js', 'src/project-folder-ui.js', 'rust/stm-core/src/project.rs', 'rust/stm-core/src/project/*', 'rust/stm-core/src/ptools.rs', 'rust/stm-core/src/overrides.rs'],
    'tests/unit (project·import·overrides)'],
  ['내장 C 해석기', '빌드 없이 C 코드를 읽어 실행하는 해석기: 구문 해석, 실행기, 세션(시간·인터럽트·부품과의 연결), C 형식 도구.',
    ['src/parser.js', 'rust/stm-core/src/cparse.rs', 'rust/stm-core/src/cparse/*', 'rust/stm-core/src/cprep.rs', 'rust/stm-core/src/chal.rs', 'rust/stm-core/src/cinline.rs', 'rust/stm-core/src/interp/mod.rs', 'rust/stm-core/src/interp/tree.rs', 'rust/stm-core/src/interp/exec.rs', 'rust/stm-core/src/interp/abi.rs', 'rust/stm-core/src/interp/stdio.rs', 'rust/stm-core/src/interp/bytes.rs', 'rust/stm-core/src/halnvic.rs', 'rust/stm-core/src/interp/halwdg.rs', 'rust/stm-core/src/interp/halrtc.rs', 'rust/stm-core/src/interp/haltim.rs', 'rust/stm-core/src/interp/haldma.rs', 'rust/stm-core/src/interp/haldac.rs', 'rust/stm-core/src/interp/halusart.rs', 'rust/stm-core/src/interp/halcan.rs', 'rust/stm-core/src/interp/halcore.rs', 'rust/stm-core/src/interp/halirq.rs', 'rust/stm-core/src/interp/halpwm.rs', 'rust/stm-core/src/interp/newlib.rs', 'rust/stm-core/src/interp/halbus.rs', 'rust/stm-core/src/interp/halroutes.rs', 'rust/stm-core/src/interp/board.rs', 'rust/stm-core/src/interp/haldcmi.rs', 'rust/stm-core/src/interp/halsd.rs', 'rust/stm-core/src/sdcard.rs', 'src/runtime.js', 'src/session.js', 'src/program.js', 'src/c-inline.js', 'src/c-types.js', 'src/c-struct-fields.js'],
    'tests/interp'],
  ['내장 해석기의 HAL(STM32)', '해석기가 흉내 내는 HAL 함수: GPIO·UART·타이머·ADC·DAC·DMA·NVIC·RTC·워치독·SD·카메라·CAN(65번: `hal-can.js`, 에뮬레이터의 bxCAN 모델을 같이 쓴다), printf·scanf의 UART 연결(44번).',
    ['src/hal.js', 'src/hal-*', 'src/uart-text.js'],
    'tests/interp, docs/HAL-API.md'],
  ['버스와 부품 모델', 'I2C·SPI·UART·1-Wire·CAN(65·66번: `can-bus.js` — 트랜시버 배선, 가상 노드, 보드 사이의 전달) 버스와 그 위의 부품(LCD·센서·RTC·모터 드라이버·부저·무선 모듈·SD 카드·카메라), 부품 카탈로그 정의. 정의 표는 Rust.',
    ['src/buses.js', 'src/can-bus.js', 'src/device-buses.js', 'src/device-defs.js', 'src/device-motion.js', 'src/device-ui.js', 'src/device-catalog-data.js', 'src/catalog-buses.js', 'src/catalog-defs.js', 'src/catalog-tables.js', 'src/catalog-model.js', 'src/catalog-motion.js', 'src/catalog-peripherals.js', 'src/catalog-singlewire.js', 'src/lcd.js', 'src/sensors.js', 'src/ds3231.js', 'src/l298n*', 'src/passive-buzzer.js', 'src/buzzer-audio.js', 'src/wireless.js', 'src/camera.js', 'rust/stm-core/src/camera.rs', 'src/sdcard.js', 'src/rgb-color.js', 'src/button-bounce.js',
      'rust/stm-core/src/catalog.rs', 'rust/stm-core/src/devdefs.rs', 'rust/stm-core/src/parts.rs', 'rust/stm-core/src/devices.rs', 'rust/stm-core/src/observers.rs', 'rust/stm-core/src/bus.rs', 'rust/stm-core/src/air.rs', 'rust/stm-core/src/air/*', 'rust/stm-core/src/canline.rs', 'rust/stm-core/src/catmodel.rs', 'src/observer.js', 'src/rust-lists.js'],
    'tests/interp, tests/unit, docs/DEVICE-CATALOG.md'],
  ['시리얼 모니터·파형·로직 분석기·변수 그래프', '시리얼 모니터와 버스 기록, 신호선 기록과 로직 분석기 화면, 변수 값 그래프.',
    ['rust/stm-core/src/wave.rs', 'rust/stm-core/src/record.rs', 'rust/stm-core/src/interp/inspect.rs', 'src/monitor.js', 'src/trace.js', 'src/signals.js', 'src/logic-analyzer.js', 'src/variable-graph.js', 'src/variable-graph-ui.js'],
    'tests/unit, tests/e2e'],
  ['Pinout & Configuration: MCU 설정', '핀 기능과 주변장치 설정(UART·타이머·GPIO·NVIC·I2C/SPI·ADC·DAC·RTC·워치독·CAN(65번))의 화면과 검증. 검증은 Rust.',
    ['src/mcu-config.js', 'src/pinout-ui.js', 'src/pinout/*', 'src/mcu-family.js', 'src/mcu-defaults.js', 'src/serial-config.js', 'src/timer-config.js', 'src/timer-ui.js', 'src/gpio-config.js', 'src/nvic-config.js', 'src/bus-config.js', 'src/adc-config.js', 'src/dac-config.js', 'src/dac-ui.js', 'src/rtc-config.js', 'src/rtc-ui.js', 'src/wdg-config.js', 'src/wdg-ui.js', 'src/can-config.js', 'src/can-ui.js',
      'rust/stm-core/src/mcu.rs', 'rust/stm-core/src/mcu/*', 'rust/stm-core/src/mcuconfig.rs', 'rust/stm-core/src/periph.rs', 'rust/stm-core/src/family.rs', 'rust/stm-core/src/canconfig.rs'],
    'tests/unit (mcu-config·*-config), tests/e2e (pinout)'],
  ['클록 설정(Clock 탭)', 'CubeMX Clock Configuration: 원본·PLL·분주, 주파수와 한계, .ioc의 RCC 값. 원하는 값을 적고 "반영"으로 설정 맞추기(64번: `clock.rs` `solve` → `clock-tree.js` `solveClockTree` → `clock-ui.js` `judge`·`solve`).',
    ['src/clock-tree.js', 'src/clock-ui.js', 'rust/stm-core/src/clock.rs'],
    'tests/unit/clock-tree*.test.js, tests/e2e/clock-tree.e2e.test.mjs, docs/CLOCK-TREE-PLAN.md'],
  ['HAL 코드 생성과 다시 생성', '설정에서 main.c와 주변장치별 .c/.h(43·51번) 만들기, 다시 생성할 때 USER CODE 구간 지키기(9·45번), 인터럽트 핸들러와 중복 안내(6번), 코드 초기화. 생성·편집은 Rust.',
    ['src/hal-generator.js', 'src/peripheral-files.js', 'src/c-source-edit.js', 'src/code-reset.js', 'src/irq-handlers.js', 'src/irq-duplicates.js', 'rust/stm-core/src/irqdup.rs',
      'rust/stm-core/src/halgen.rs', 'rust/stm-core/src/halgen/*', 'rust/stm-core/src/regen.rs', 'rust/stm-core/src/csource.rs', 'rust/stm-core/src/csedit.rs', 'rust/stm-core/src/pfiles.rs', 'rust/stm-core/src/couple.rs', 'rust/stm-core/src/docs_regions.rs', 'rust/stm-core/src/docs_regions/*'],
    'tests/unit (hal-generator·regenerate·peripheral-files), tests/toolchain'],
  ['.ioc 가져오기·내보내기', 'CubeMX .ioc에서 설정과 회로 만들기(13번), 설정을 .ioc로 쓰기.',
    ['src/ioc-circuit.js', 'src/ioc-circuit-ui.js', 'src/ioc-export.js', 'rust/stm-core/src/ioc.rs', 'rust/stm-core/src/iocout.rs'],
    'tests/unit (ioc-*), tests/fixtures/ioc'],
  ['예제', '예제 목록과 코드·회로: HAL 기본, 타이머, 부품별, 강의, 무선, 고급(카메라·SD·CAN). 예제의 배치와 전선 경로.',
    ['src/hal-examples.js', 'src/lecture-examples.js', 'src/ra-examples.js', 'src/hal-example-search.js', 'src/example-*', 'rust/stm-core/src/data/examples/*', 'rust/stm-core/src/examples/*', 'rust/stm-core/src/layout/*'],
    'tests/interp (examples), tests/e2e (examples)'],
  ['보드', 'NUCLEO-F446RE·F103RB, FPB-RA6E1(2번), 그 밖의 개발 보드: 핀 배치와 그림, 보드 고르기·바꾸기·회전(29번). 표는 Rust.',
    ['src/boards.js', 'src/board-picker.js', 'src/board-reset.js', 'src/stm32-boards.js', 'src/devboards.js', 'rust/stm-core/src/boards.rs', 'rust/stm-core/src/stmboards.rs', 'rust/stm-core/src/devboards.rs'],
    'tests/unit (boards·devboards), docs/MCU-DEFAULTS.md'],
  ['부품 그림·미리보기·데이터시트', '부품 목록 화면, 부품 그림과 3D 모양, 미리보기, 데이터시트 연결.',
    ['src/part-library.js', 'src/part-preview*', 'src/part-art.js', 'src/part-images.js', 'src/part-datasheets.js', 'src/part-media-ui.js', 'src/model-geometry.js', 'rust/stm-core/src/model.rs', 'src/catalog-render.js', 'src/catalog-view.js'],
    'tests/e2e (parts), docs/DEVICE-VISUAL-REFERENCES.md'],
  ['코드 편집기와 IDE 화면', '편집기(Monaco)·찾기·자동완성(7번)·서식, 탐색기와 탭(14·25~28·56번), 활동 바와 창 틀, 디버그 도구, 단축키, 새 창으로 꺼내기. 서식·기호 찾기·탐색기 트리는 Rust.',
    ['src/code-editor.js', 'src/code-editor/*', 'src/editor-search.js', 'src/ide-ui.js', 'src/ide/*', 'src/ide.css', 'src/shell.js', 'src/shell/*', 'src/shell.css', 'src/native-ide-ui.js', 'src/native/*', 'src/debug-tools.js', 'src/keybindings.js', 'src/c-format.js', 'src/code-format-ui.js', 'src/c-symbols.js', 'src/popout.js', 'src/tab-accessibility.js', 'src/ui-feedback.js', 'index.html',
      'rust/stm-core/src/cformat.rs', 'rust/stm-core/src/csymbols.rs', 'rust/stm-core/src/explorer.rs'],
    'tests/e2e (shell·editor·explorer), docs/IDE.md'],
  ['설정과 테마', '편집 → 설정 창, 색 테마, 빌드 수준(54번).',
    ['src/ide-preferences.js', 'src/ide-settings-ui.js', 'src/preferences.css', 'src/colorscheme.js', 'src/themes/*', 'src/build-level.js', 'rust/stm-core/src/build_level.rs'],
    'tests/unit, tests/e2e (settings)'],
  ['장치 문서와 Developer Assistance', '부품 Docs 화면, API를 끌어다 코드에 넣기(STM32, RA는 21번). 코드 조각·미리보기·프로젝트에 넣기는 Rust.',
    ['src/device-docs-data.js', 'src/device-docs-ui.js', 'src/device-docs.css', 'src/device-assistance.js', 'src/ra-assistance.js', 'rust/stm-core/src/docs/*', 'rust/stm-core/src/data/docs/*', 'rust/stm-core/src/raassist.rs'],
    'tests/unit, tests/e2e (docs), docs/DEVICE-DOCS.md'],
  ['ARM GCC 빌드와 바깥 도구(데스크톱)', '앱의 창(Tauri, `rust/app`)과 데스크톱 로직(`rust/stm-desktop`): ARM GCC로 실제 펌웨어 빌드(바뀌지 않은 SDK 소스는 `objects.rs`가 보관한 것을 다시 씀), clangd, GDB·J-Link, 도구 설치, 작업 폴더, 업데이트 적용. 화면 쪽 빌드 환경 안내.',
    ['rust/app/*', 'rust/stm-desktop/*', 'desktop/*', 'scripts/desktop.cjs', 'src/build-environment.js', 'rust/stm-core/src/buildenv.rs', 'scripts/build-tool-manifest.mjs', 'scripts/setup-native-tools.ps1'],
    'rust/stm-desktop/tests, tests/toolchain, tests/unit (desktop·jlink·tool-installer), tests/release, docs/TAURI-PLAN.md'],
  ['펌웨어 에뮬레이터: Cortex-M 코어와 틀', '빌드한 ELF를 실행하는 에뮬레이터: 버스·CPU(Thumb-2, FPU)·SCS/NVIC·ELF와 DWARF·실행 루프, 펌웨어 세션(회로와의 연결). 코어·주변장치 틀·스케줄러와 시간 기준은 Rust(`emu/`), JavaScript는 껍데기.',
    ['src/emu/bus.js', 'src/emu/cpu.js', 'src/emu/scs.js', 'src/emu/elf.js', 'src/emu/debugger.js', 'src/emu/machine.js', 'src/emu/core.js', 'src/firmware-session.js', 'src/firmware/*',
      'rust/stm-core/src/emu/cpu.rs', 'rust/stm-core/src/emu/exec.rs', 'rust/stm-core/src/emu/fp.rs', 'rust/stm-core/src/emu/scs.rs', 'rust/stm-core/src/emu/elf.rs', 'rust/stm-core/src/emu/debugger.rs', 'rust/stm-core/src/emu/mod.rs', 'rust/stm-core/src/emu/periph.rs', 'rust/stm-core/src/emu/timecore.rs'],
    'tests/emu, tests/firmware, tests/fixtures/moved-emu'],
  ['에뮬레이터: STM32F446 주변장치', 'RCC·시스템 블록·GPIO·타이머·USART·SPI·I2C·CAN·ADC·DAC·DMA·RTC·SDIO·SD 카드·DCMI·신호 기록, 칩 조립(`soc.js`). 모델은 Rust(`emu/stm32/`), `src/emu/stm32f446/*.js`는 껍데기(`rust.js`의 `RustPeripheral`).',
    ['src/emu/stm32f446/*', 'rust/stm-core/src/emu/stm32/*'],
    'tests/emu/stm32-periph-moved.test.js, tests/firmware, tests/toolchain'],
  ['에뮬레이터: STM32F103 주변장치', 'F103의 RCC·GPIO·AFIO·ADC·DMA·RTC와 칩 조립(F446 칩을 물려받는다). 모델은 Rust(`emu/stm32/`의 F1 종류).',
    ['src/emu/stm32f103/*'],
    'tests/emu, tests/firmware/firmware-f103.test.js'],
  ['에뮬레이터: RA6E1 칩 모델', 'SCI·GPT·AGT·ADC·IIC·RSPI·워치독·RTC·저전력·데이터 플래시·DMAC·DTC·ELC·USBFS·CAN과 칩(System·Ports·ICU). ELC·AGT·워치독·GPT·ADC·DTC·DMAC·RTC·SCI·RSPI·IIC·FACI·CAN·USBFS와 칩의 자체 블록(System·Ports·ICU·레지스터 파일, `chip.rs`)은 Rust(`emu/ra6e1/`), JavaScript는 껍데기(`ra6e1/rust.js`의 `RaModel`). 저전력 모델(`lpm.rs`)도 Rust다(로그 문구는 `ra-lpm.js`). 버스·칩 본체(`Ra6e1`)는 아직 JavaScript.',
    ['src/emu/ra6e1/*', 'rust/stm-core/src/emu/ra6e1/*'],
    'tests/emu/ra-moved.test.js, tests/unit/ra-*.test.js, tests/firmware/firmware-ra6e1.test.js'],
  ['RA(FSP) 설정과 코드 생성', 'RA Smart Configurator에 해당하는 화면(22번)과 설정 검증, ra_gen·ra_cfg 코드 만들기, RA 예제, 저전력·데이터 플래시·USB 디스크립터의 표. 검증·생성은 Rust.',
    ['src/ra-config.js', 'src/ra-generator.js', 'src/ra-pinout-ui.js', 'src/ra-pinout/*', 'src/ra-examples.js', 'src/ra-lpm.js', 'src/ra-data-flash.js', 'src/ra-usb-descriptor.js', 'rust/stm-core/src/raconfig.rs', 'rust/stm-core/src/raconfig/*', 'rust/stm-core/src/ragen.rs', 'rust/stm-core/src/ragen/*', 'rust/stm-core/src/ragen_text.rs'],
    'tests/unit/ra*.test.js, docs/RA6E1-PLAN.md'],
  ['RA 내장 해석기(FSP 함수)', 'RA 프로젝트를 빌드 없이 실행(42번): R_IOPORT·R_SCI_UART·R_GPT·R_ADC·R_IIC·R_SPI·R_RTC·R_WDT·R_LPM·R_FLASH_HP·R_DTC/DMAC/ELC·R_USB·R_CAN. 플래시·RTC·CAN은 에뮬레이터의 모델을 같이 쓴다.',
    ['src/fsp-*', 'rust/stm-core/src/interp/fsp/*', 'rust/stm-core/src/fspc.rs', 'rust/stm-core/src/data/fsp/*'],
    'tests/unit/fsp-*.test.js, tests/interp'],
  ['업데이트와 업데이트 내역', '새 버전 확인·설치 화면, 버전별 업데이트 내역.',
    ['src/update-ui.js', 'src/update-log.js', 'src/update-log-ui.js', 'src/update-log-data.js'],
    'tests/unit, docs/UPDATES.md'],
  ['Rust 코어 연결', 'JavaScript가 Rust(WebAssembly)를 부르는 길: `rust-core.js`의 `rustCall`(이름으로 부르는 호출 표는 `lib.rs`), wasm 빌드, JavaScript와 같은 결과를 내기 위한 수·정규식 도구.',
    ['src/rust-core.js', 'rust/stm-core/src/lib.rs', 'rust/stm-core/src/jsre.rs', 'rust/stm-core/src/jsval.rs', 'rust/stm-core/src/jsmath.rs', 'scripts/build-rust.mjs', 'scripts/rust-source-hash.mjs'],
    'npm run test:rust, tests/unit/rust-*.test.js, docs/RUST-MIGRATION-PLAN.md'],
  ['빌드·패키지·CI', '패키지 만들기와 정리, 릴리스 자산, 시험 나눠 돌리기, 자료 만들기 스크립트, GitHub Actions.',
    ['scripts/clean-build.cjs', 'scripts/cargo.mjs', 'scripts/build-desktop.mjs', 'scripts/build-web.mjs', 'scripts/start.mjs', 'scripts/rust-licenses.mjs', 'scripts/ensure-webview2.ps1', 'scripts/prepare-artifact.cjs', 'scripts/prepare-icon.mjs', 'scripts/verify-release.ps1', 'scripts/e2e-shard.mjs', 'scripts/toolchain-shard.mjs', 'scripts/build-editor.mjs', 'scripts/build-colorschemes.mjs', 'scripts/build-device-catalog.mjs', 'scripts/build-device-reference.mjs', 'scripts/build-model-gallery.mjs', 'scripts/build-codemap.mjs', 'scripts/serve.cjs', 'scripts/emu/*', '.github/*', 'package.json', 'eslint.config.js'],
    'tests/release, .github/workflows/build-windows.yml'],
];

// ---------------------------------------------------------------- the history
const raw = git('log', '--reverse', '--date=short', '--format=@@%h|%ad|%s', '--name-only');
const commits = raw.split('@@').slice(1).map(block => {
  const [head, ...rest] = block.split('\n'), [hash, date, ...subject] = head.split('|');
  return { hash, date, subject: subject.join('|').trim(), files: rest.map(s => s.trim()).filter(Boolean) };
});
// The version a commit belongs to: the one package.json has after the next commit that changes it (the work before a
// version bump is that version's work).
let pending = [], last = null;
for (const c of commits) {
  pending.push(c);
  if (!c.files.includes('package.json')) continue;
  let version = null;
  try { version = JSON.parse(git('show', `${c.hash}:package.json`)).version; } catch { /* not a package.json that parses */ }
  if (!version || version === last) continue;
  for (const p of pending) p.version = version;
  pending = []; last = version;
}
// Commits after the last version bump: the version the working tree's package.json has when it is already raised.
const working = JSON.parse(readFileSync(path.join(root, 'package.json'), 'utf8')).version;
for (const p of pending) p.version = working !== last ? working : last + ' 이후';

const matches = (file, pattern) => pattern.endsWith('*') ? file.startsWith(pattern.slice(0, -1)) : file === pattern;
const notes = c => /\[skip ci\]/.test(c.subject) || c.files.every(f => /^(docs\/|HANDOFF\.md|README\.md|AGENTS\.md|CLAUDE\.md)/.test(f));
const short = (s, n) => (s.length > n ? s.slice(0, n - 1) + '…' : s);
const live = new Set(git('ls-files').split('\n').filter(Boolean));

// ---------------------------------------------------------------- docs/CODEMAP.md
const lines = [
  '# 코드 지도', '',
  '기능마다 코드가 어디 있는지와, 그 코드를 만든 커밋을 적은 지도입니다. `node scripts/build-codemap.mjs`가 아래 영역 정의와 git 이력에서 만듭니다(손으로 고치지 않습니다 — 영역의 설명·파일은 그 스크립트의 `AREAS`에서 고칩니다).', '',
  '## 읽는 법', '',
  '- 기능이 어디 있는지: 아래에서 영역을 찾아 "파일"을 봅니다.',
  '- 무엇을 어떻게 바꿨는지: "처음"·"최근 변경"의 커밋 번호로 `git show <번호>`를 봅니다(바뀐 줄과, 메시지의 바뀐 파일·이유·검증).',
  '- 한 파일의 모든 변경: `git log --oneline -- <파일>`.',
  '- 버전 순으로 보기: [CODEMAP-HISTORY.md](CODEMAP-HISTORY.md) (버전마다 커밋 목록).',
  '- 기능 번호(예: 64번)는 [FEATURES.md](FEATURES.md)의 번호입니다. 버전별 구조 설명은 [HANDOFF.md](../HANDOFF.md)에 있습니다.', '',
  '## 영역', '',
];
const claimed = new Set();
for (const [title, what, patterns, tests] of AREAS) {
  const mine = commits.filter(c => c.files.some(f => patterns.some(p => matches(f, p))));
  const files = [...live].filter(f => patterns.some(p => matches(f, p)));
  files.forEach(f => claimed.add(f));
  if (!mine.length) throw new Error('no commit touches the area: ' + title);
  const code = mine.filter(c => !notes(c)), first = code[0] ?? mine[0], recent = code.slice(-6).reverse();
  const versions = [...new Set(code.map(c => c.version))];
  lines.push(`### ${title}`, '',
    `- 하는 일: ${what}`,
    `- 파일: ${patterns.map(p => '`' + p + '`').join(', ')}`,
    `- 시험·문서: ${tests}`,
    `- 처음: \`${first.hash}\` (${first.version}, ${first.date}) ${short(first.subject, 70)}`,
    `- 최근 변경(새 것부터): ${recent.map(c => `\`${c.hash}\` ${c.version} ${short(c.subject, 46)}`).join(' · ')}`,
    `- 이력: 커밋 ${code.length}개, 버전 ${versions.length}개(${versions[0]} ~ ${versions.at(-1)}). 전부 보기: \`git log --oneline -- ${patterns.slice(0, 3).map(p => p.replace(/\*$/, '')).join(' ')}\``, '');
}
const unclaimed = [...live].filter(f => /^(src|rust\/stm-core\/src|desktop|scripts)\//.test(f) && !claimed.has(f) && !/wasm\.js$|\.(png|svg|ico|json|woff2?|ttf|md|txt|vim)$/.test(f));
if (unclaimed.length) lines.push('### 그 밖의 파일', '', `- 위 영역에 넣지 않은 소스 파일: ${unclaimed.map(f => '`' + f + '`').join(', ')}`, '');
writeFileSync(path.join(root, 'docs/CODEMAP.md'), lines.join('\n'));

// ---------------------------------------------------------------- docs/CODEMAP-HISTORY.md
const out = ['# 버전 순 커밋 이력', '',
  '첫 버전부터 지금까지, 버전마다 그 버전을 만든 커밋입니다(`node scripts/build-codemap.mjs`가 git 이력에서 만듭니다). 코드를 바꾼 커밋은 번호·제목·바꾼 곳을, 문서만 바꾼 커밋은 수만 적습니다. 상세는 `git show <번호>`.', ''];
const order = []; const byVersion = new Map();
for (const c of commits) { if (!byVersion.has(c.version)) { byVersion.set(c.version, []); order.push(c.version); } byVersion.get(c.version).push(c); }
const where = c => { const dirs = new Map(); for (const f of c.files) { if (/^(docs\/|HANDOFF\.md|package(-lock)?\.json$)/.test(f) || /wasm\.js$/.test(f)) continue; const d = f.startsWith('src/emu/') || f.startsWith('rust/stm-core/src/emu/') ? f.split('/').slice(0, -1).join('/') : f.startsWith('tests/') ? f.split('/').slice(0, 2).join('/') : f; dirs.set(d, (dirs.get(d) ?? 0) + 1); } const list = [...dirs.keys()]; return list.slice(0, 5).map(d => d.replace(/^src\//, '').replace(/^rust\/stm-core\/src\//, 'rust:')).join(', ') + (list.length > 5 ? ` 외 ${list.length - 5}` : ''); };
for (const version of order) {
  const list = byVersion.get(version), code = list.filter(c => !notes(c)), docs = list.length - code.length;
  out.push(`## ${version} (${list[0].date}${list.at(-1).date !== list[0].date ? ' ~ ' + list.at(-1).date : ''})`, '');
  for (const c of code) out.push(`- \`${c.hash}\` ${short(c.subject, 90)} — ${where(c) || '설정 파일'}`);
  if (docs) out.push(`- 문서만 바꾼 커밋 ${docs}개: ${list.filter(notes).map(c => '`' + c.hash + '`').join(' ')}`);
  out.push('');
}
writeFileSync(path.join(root, 'docs/CODEMAP-HISTORY.md'), out.join('\n'));
console.log(`${commits.length} commits, ${order.length} versions, ${AREAS.length} areas, ${unclaimed.length} files outside the areas`);
