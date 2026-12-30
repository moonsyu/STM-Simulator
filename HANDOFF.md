# STM Simulator — 개발 인계

현재 버전: **1.66.1**. 정리일: **2026-11-10**. NUCLEO-F446RE·NUCLEO-F103RB 또는 Renesas FPB-RA6E1(1.20.0, FSP·에뮬레이터 전용)과 빵판을 연결하고 HAL C 소스를 해석 실행하거나, ARM GCC로 빌드한 ELF를 Cortex-M 에뮬레이터(STM32F446·STM32F103 모델)에서 실행하는 Windows 학습용 IDE다. 사용자에게는 한국어 존댓말로 응답한다. 공개 릴리스와 로컬 구현 버전을 구분한다.

## 1.66.1 직렬 모니터에 로그가 쌓이게

- **원인**: 포트마다 받은 글을 최근 512자만 남기고 버렸다(USB 4,096바이트, 다른 보드 8,000자, 무선 상대 4,000자).
- **보관**: 한도는 Rust `stmboards.rs`의 `SERIAL_KEPT`(100,000자)와 `SERIAL_SPARE`(10,000자)다. 둘을 더한 길이를 넘으면 `keep_serial`이 오래된 줄부터 버려 100,000자 아래로 줄인다. JavaScript는 `uart-text.js`의 `keepSerial`로 부른다. 글자마다 불리므로 길이가 넘을 때만 Rust로 간다.
- **화면**: `monitor.js`의 `renderSerial`이 실행 중에는 0.1초마다, 글이 바뀌었을 때만 그린다. 맨 아래를 보고 있으면 새 줄을 따라가고, 위로 올렸으면 그 자리에 머문다.
- **한도를 정한 근거**: 글 전체를 그리는 데 100,000자는 12 ms, 350,000자는 35 ms가 걸린다.

## 1.66.0 기능 최적화(61번)

- 먼저 재고 느린 곳부터 고쳤다. 기능·화면·결과는 같다. 전후 수치는 `docs/VERIFICATION.md` 1.66.0에 있다.
- **앱 시작**: `rust-core.js`가 모듈을 푸는 방법을 바꿨고, 예제 목록은 `example_list`(Rust) 한 번으로 만든다. MCU 표(`mcu::profile`, `routes_of`)와 예제의 빈 프로젝트는 한 번만 만들어 빌려 쓴다.
- **회로 풀이**: `engine.js`가 회로마다 최근 답 32개를, Rust(`circuit/kept.rs`)가 읽은 상태 32개를 갖는다. `circuit_solve`의 인자는 `[handle, 상태 번호, 새 상태 또는 null, 시간, 보드]`다. 시간 간격은 축전기가 있을 때만 보낸다.
- **펌웨어 빌드**: `rust/stm-desktop/src/objects.rs`가 컴파일한 SDK 소스를 임시 폴더 `stm-simulator-objects`에 보관한다(최대 400 MB). 컴파일러·옵션·소스·읽은 헤더가 모두 같을 때만 다시 쓴다. 사용자 소스는 언제나 컴파일한다.
- **그대로 둔 것**: wasm 최적화 단계 `opt-level = "s"`(3으로 올리면 5~25% 빨라지지만 1.0 MB 커진다), 편집기 반응(글자 하나에 26 ms), 코드 생성(20번에 4 ms), 메모리(대부분 WebView2의 몫).
- **다음**: 이어진 순서(62 → 59 → 60 → 61)의 마지막 작업이다.

## 1.65.0 코드 모듈화(60번)

- 화면 JS의 큰 파일 일곱 개와 Rust의 큰 파일 아홉 개를 역할별로 나눴다. 규칙과 파일 표는 아래 **모듈 구조(60번)** 절에 있다.
- **jsval.rs**: 여러 파일에 복사돼 있던 자바스크립트 값 처리 함수(참·거짓, 숫자 읽기·쓰기·반올림)를 하나로 합쳤다.
- **halgen**: 1,180줄짜리 함수 하나였던 `generate_main`을 `Main`(설정을 한 번 읽어 둔 것)과 main.c 함수별 메서드로 나눴다. 생성되는 글자는 같다.
- **app-ui.js**: `app.js`가 갖던 공용 객체를 옮겨 `app-*.js`가 `app.js`를 거꾸로 부르지 않는다.
- **다음**: 61번(최적화).

## 1.64.0 앱 틀을 Electron에서 Tauri로(59번), Rust 이전 9단계

- **rust/stm-desktop**: 데스크톱 로직(빌드, OpenOCD·J-Link·GDB·clangd, 프로젝트 폴더, 도구 설치, 진단, 업데이트). `desktop/*.cjs`는 지웠다. 화면이 부르는 요청은 `commands.rs`에 모여 있고, 창이 필요한 일은 `Shell` trait으로 부탁한다.
- **rust/app**: 창(Tauri 2, WebView2). `main.rs`(창·크기·닫기), `win.rs`(파일 창·글자 메뉴·WebView2 설정), `page.js`(화면이 쓰는 `window.desktop`·`nativeIde`·`appUpdates`·`localDiagnostics`), `test_channels.rs`(시험용 프로필에서만).
- **scripts/desktop.cjs**: 시험과 스크립트가 데스크톱 로직을 부르는 길. `stm-desktop-rpc`(한 줄 JSON)를 띄운다. 먼저 `npm run build:desktop`이 필요하다.
- **빌드**: `npm run build`(편집기 + `build:app`) → `npm run build:artifact`. 화면 파일은 `scripts/build-web.mjs`가 `work/web`에 모으고 실행 파일 안에 들어간다. Electron·electron-builder는 의존성에서 뺐다.
- **설정 이어받기**: 처음 켤 때 Electron의 `Local Storage`를 한 번 읽어 옮긴다(`legacy_storage.rs`). 옛 자료는 지우지 않는다.
- **CI**: package 작업이 앱과 `stm-desktop-rpc`를 먼저 빌드해 다른 작업에 넘긴다.
- **고친 오류**: clangd는 헤더를 읽고 색인을 채우기 전에 물으면 파일 안의 이름만으로 답하고 그것이 전부라고 한다. 켠 뒤 첫 완성 요청은 색인에 HAL(FSP) 이름이 보일 때까지 기다린다(`clangd.rs`).
- **문서**: 구조와 정한 것은 `docs/TAURI-PLAN.md`.
- **다음**: 60번(모듈화) → 61번(최적화).

## 1.63.82 Rust 이전(62번) 8단계 ④·⑤: Docs 도구·RA Developer Assistance·회로 진단·카메라, 8단계 완료

- **docs/**(`rust/stm-core/src/docs/`): Docs 화면의 코드 조각(`snippets`)·예제 조립(`recipe`)·회로(`circuit`)·프로젝트에 넣기(`apply`)·옛 형식 옮기기(`legacy`). `src/device-assistance.js`와 `device-docs-data.js`가 부른다. 레지스터 함수와 API 설명은 `src/data/docs/`에 있다.
- **raassist.rs**: RA Developer Assistance의 항목과 코드(`src/ra-assistance.js`).
- **cdiag.rs**: 회로 문제 진단의 규칙과 문구. `src/circuit-diagnostics.js`는 푼 회로의 넷과 전압만 넘긴다.
- **camera.rs**: OV2640의 화면·버스 바이트, BMP 읽기, 카메라 부품이 없는 ELF가 쓰는 카메라의 한 줄. `src/camera.js`와 `emu/stm32f446/dcmi.js`가 부른다.
- **지운 파일**: `src/device-code-insertion.js`·`device-register-setup.js`·`device-inline-example.js`·`device-gpio-remap.js`·`device-baremetal.js`·`device-example-preview.js`·`circuit-topology.js`.
- **JavaScript에 남긴 것**: 화면(HTML·CSS·DOM), Rust 부분끼리나 화면과 이어 주는 콜백·객체, 데이터 플래시 저장소(버스의 메모리), 저전력 로그 문구, 예제 목록 거르기, 테마·단축키·파일 끌어 놓기, 업데이트 기록의 글.
- **고친 오류**: NUCLEO-F103RB 프로젝트에서 PWM 부품의 Docs 미리보기가 내부 오류로 나오지 않았다. 옮겨진 핀 이름으로 보인다.
- **다음**: 62번의 9단계(`desktop/*.cjs`)는 59번(Tauri 전환)에서 함께 한다. 이어서 60 → 61번.

## 1.63.81 Rust 이전(62번) 8단계 ①~③: 예제 배치·예제·F103 이식

- **layout/**: 예제 회로를 빵판에 놓는 계획, 일반 배치, 직접 배선, 전선 경로(`plan`·`arrange`·`wires`). `src/example-breadboard.js`가 부른다. **model.rs**: 부품 몸통 크기와 그림 모델(`src/model-geometry.js`).
- **examples/ · src/data/examples/*.json**: 예제마다 설정·부품·배선·코드 조각만 적은 자료와, 그것을 프로젝트로 만드는 코드(`recipe`·`physical`·`port`·`prepare`). 예제를 더할 때는 자료 파일에 넣는다. 여러 예제가 같이 쓰는 C 함수는 `shared.json`에 있다.
- **지운 파일**: `example-layout`·`example-wire-route`·`example-port`·`hal-circuits`와 `src`의 예제 파일들(`basic-hal-`·`timer-`·`device-`·`catalog-*`·`wireless-` 등). 화면은 `hal-examples.js`·`lecture-examples.js`·`ra-examples.js`만 부른다.
- **고친 오류**: RA 보드 프로젝트가 열린 채 보드 간 통신 예제를 고르면 내부 오류가 났다. HAL 예제와 같이 NUCLEO의 핀 표로 만든다.
- **다음**: 8단계 ④ Docs 도구와 RA Developer Assistance. 이어서 59 → 60 → 61번.

## 1.63.80 Rust 이전(62번) 7단계 ⑦: 부품 모델·보드·세션, 7단계 완료

- **catmodel.rs**: 카탈로그 부품이 핀과 회로에서 하는 일(표시·모터·센서·메모리). `src/catalog-model.js`가 부른다.
- **emu/debugger.rs**: ELF 디버거의 중단점·한 단계 실행·호출 스택·변수 값. `src/emu/debugger.js`는 화면이 부르는 얇은 층이다.
- **interp/board.rs**: 내장 해석기의 아두이노 함수, 예약 이벤트, 핀 인터럽트. `src/runtime.js`에는 실행 흐름(제너레이터)과 `gpio` 객체가 남았다.
- **stmboards.rs · data/hal_constants.json**: 보드 여러 개의 이름 바꾸기와 맞바꾸기, 이어진 핀, HAL 상수 표, UART 글 표시, 패리티 프레임. `src/stm32-boards.js`·`session.js`·`firmware-session.js`·`uart-text.js`·`hal.js`가 부른다.
- **정한 경계**: 계산하는 것은 Rust로 옮기고, Rust 부분끼리 또는 화면과 이어 주는 콜백·객체는 JavaScript에 둔다. 그래서 `runtime.js`의 실행 흐름, 세션의 반복 실행, `stm32-boards.js`의 드라이버 연결, 화면(`logic-analyzer`, `buzzer-audio`, 그래프 SVG)은 JavaScript로 남는다.
- **다음**: 8단계(예제 배치 → F103 이식 → 예제 조립 → Docs 도구). 이어서 59 → 60 → 61번.

## 1.63.79 Rust 이전(62번) 7단계 ④~⑥: 기록기·버스·무선 모듈

- **record.rs · interp/inspect.rs**: 파형·변수 그래프의 기록과 디버그 도구의 값 읽기. `src/trace.js`·`variable-graph.js`·`debug-tools.js`가 부른다.
- **bus.rs**: UART·I²C·SPI 선의 바이트와 시간, 256바이트 메모리. `src/buses.js`는 배선(핀과 부품이 이어졌는지)만 본다. `halbus.rs`는 그 상태를 주소로 바로 쓴다.
- **air.rs · air/internet.rs**: HC-05·HC-06·ESP-01, 스마트폰, 공유기의 PC·MQTT 브로커·웹 서버. `src/wireless.js`는 핀 전압을 넘기고, 일어난 일(보낸 바이트·추적 줄)을 받아 보드에 전한다. 모듈의 속성은 getter라 밖에서 값을 바꿀 수 없다.
- **canline.rs · interp/halroutes.rs**: 가상 CAN 노드의 줄과 프레임 변환, Reserved 핀을 쓰는 예전 CAN 예제와 I2S 앰프 예제의 HAL(연산 156·157).
- **동작이 달라진 곳**: 무선 모듈이 AP를 닫은 상대에 접속해 있거나, 값 없이 `AT+CWJAP`를 보내거나, 공유기 망에서 192.168.4.1로 UDP를 보내면 실행이 멈추던 것이 AT 오류 답으로 끝난다.
- **다음**: ⑦ `catalog-model` → 세션(`session`·`firmware-session`·`stm32-boards`)과 `runtime`의 일정·아두이노 함수 → `machine.js`의 나머지. 이어서 8단계.

## 1.63.78 Rust 이전(62번) 7단계 ①~③: 신호 기록기와 부품 모델

- **wave.rs**: 신호 기록기, UART·I²C·SPI 파형 인코더, 디코더, 잡음. `src/signals.js`는 같은 export로 부르는 층이다.
- **devices.rs**: I²C·SPI 부품 15가지와 LCD(HD44780), DS3231. `device-buses.js`·`catalog-buses.js`·`lcd.js`·`ds3231.js`가 부른다. 레지스터·RAM·포인터 같은 내부 상태는 이제 Rust에만 있고, `result.parts`에는 화면이 읽는 값만 온다(예: `lcd.cgram`은 있고 `device.lcd.cgram`은 없다).
- **observers.rs**: 시간을 두고 회로를 보는 부품(초음파, 수동 부저, 서보·DC·스테퍼 모터, 인코더, 숫자 표시기, TM1637, DS18B20·DHT)과 버튼 튐. `src/observer.js`가 Rust의 상태를 주소로 가진 객체이고 `src/rust-lists.js`가 숫자 목록을 넘긴다.
- **다음**: `trace`·`variable-graph`(기록)·`debug-tools` → `buses`와 HAL 어댑터의 버스·부품 부분 → `wireless`·`can-bus`·`catalog-peripherals` → `catalog-model` → 세션과 일정 → `machine.js`의 나머지.

## 1.63.77 Rust 이전(62번) 6단계 ㉓㉔: FSP 어댑터의 나머지와 c-types(6단계 완료)

- **interp/fsp**(`rust/stm-core/src/interp/fsp/`, 실행기 연산 215~231): `irq`(우선순위 대기열), `lpm`(저전력 모드), `ports`(R_IOPORT·R_BSP_Pin·R_ICU), `uart`, `timer`, `adc`, `iic`, `spi`, `wdt`, `rtc`, `transfer`(ELC·DTC·DMAC)가 더해졌다. 어떤 드라이버가 답하는지는 `Fsp::start`, 런타임에 없는 C 라이브러리 함수는 `Fsp::call`이 정한다.
- **호출 경로**: RA 프로젝트의 호출은 `exec.rs`에서 바로 드라이버로 간다(JavaScript의 `api.invoke`를 거치지 않는다). JavaScript에서 부를 때는 `FspAdapter.invoke`(연산 231).
- **시스템 리셋**: 프로그램 안에서 `Request::Reset`을 내면 `runtime.js`가 `{kind:'reset'}`으로 받는다(NVIC_SystemReset, 워치독의 창 밖 갱신, Deep Software Standby 해제).
- **리셋을 넘는 것**: 원인 플래그와 저전력 레지스터, 잡아 둔 핀의 표시는 Rust의 `Fsp::inherit`, RTC·데이터 플래시·핀 값은 `FspAdapter.inheritReset`.
- **fsp-interp.js에 남은 것**(19 KB): 핀, 회로의 UART·I²C·SPI 선, RTC 모델, 실행 로그, R_SYSTEM·R_ADC0 레지스터의 셀.
- **c-types.js**는 없어졌다. C의 형 변환은 `cparse.rs` 하나다.
- **다음**: 7단계(시뮬레이션의 실행: 부품 모델, 버스, 신호, 무선, 세션, 일정).

## 1.63.76 Rust 이전(62번) 6단계 ㉑㉒: FSP의 데이터 플래시·CAN·USB 드라이버

- **interp/fsp**(`rust/stm-core/src/interp/fsp/`, 실행기 연산 215~217): `mod`(제어 구조체 이름, 구조체 읽고 쓰기, 콜백, 인터럽트 작업), `flash`(R_FLASH_HP_*), `can`(R_CAN_*), `usb`(R_USB_*).
- **JavaScript에 남은 것**: `fsp-flash.js`·`fsp-can.js`·`fsp-usb.js`는 에뮬레이터 모델을 들고 있고 `flashHost`·`canHost`·`usbHost`로 레지스터를 열어 준다. 인터럽트 대기열과 저전력 모드는 아직 `fsp-interp.js`에 있다(`fsp.queue`·`fsp.drop`·`fsp.waiting`·`fsp.order`).
- **이벤트 번호**: 217번 연산에 0x30·0x31은 플래시, 0~2는 CAN(오류·수신·송신), 3은 USB.
- **멈춤 오류 수정**: 기다릴 수 없는 콜백에서 R_FLASH_HP를 부르면 앱이 멈췄다. 모델의 `finish()`(호출 7)로 명령을 바로 끝낸다.
- **DTC의 지나간 포인터**: 변수 하나를 가리키는 포인터도 지나간 만큼을 index로 가진다(`runtime.js`가 읽을 때 함께 돌려준다).
- **실행 기록**: `tests/interp/fsp-trace.mjs`(시간대를 Asia/Seoul로 고정). 기존 시험의 세션을 모은 `fsp-programs.json`과 새로 쓴 `fsp-programs.mjs`·`fsp-programs-core.mjs`를 함께 돌린다.
- **6단계의 다음**: FSP의 전송(ELC·DTC·DMAC)과 나머지 드라이버(핀, ICU, UART, 타이머, ADC, IIC, SPI, RTC, LPM, WDT), `c-types`.

## 1.63.75 Rust 이전(62번) 6단계 ⑳: FSP 대리 헤더와 프로젝트 컴파일

- **fspc**(`rust/stm-core/src/fspc.rs`): 내장 해석기가 ra_gen 대신 읽는 헤더 글(`fsp_prelude`)과 `compileFsp`(`fsp_compile`). 설정과 관계없는 형 선언은 `rust/stm-core/src/data/fsp/*.h`에 있고 `include_str!`로 들어간다.
- **소스 해시**: `scripts/rust-source-hash.mjs`가 `.h`도 센다. `data/fsp`의 파일을 고치면 `npm run build:rust`가 필요하다. 줄바꿈은 `.gitattributes`로 LF에 고정했다.
- **chal::compile_prepared**: 전처리한 글을 프로그램으로 만들고 오류에 원래 파일과 줄을 붙인다. HAL과 FSP가 함께 쓴다.
- **6단계의 다음**: `FspAdapter`의 실행 부분(`fsp-interp`, `fsp-transfer`, `fsp-can`, `fsp-flash`, `fsp-usb`), `c-types`.

## 1.63.74 Rust 이전(62번) 6단계 ⑲: HAL의 인터럽트 대기열과 초기화(STM32 HAL 어댑터의 끝)

- **halirq**(`rust/stm-core/src/interp/halirq.rs`, 실행기 연산 200~211): 기다리는 작업의 대기열, 다음에 처리할 선 고르기, EXTI, NVIC 함수, HAL_Delay. Rust 어댑터는 `Machine::native_job(irq, key, run)`으로 바로 넣고, 쓸 선은 `Machine::watch`로 알린다. 선점 여부(`Machine::preempts`)도 JavaScript를 거치지 않는다.
- **실행기와의 경계**: `hal.js`의 `poll`이 203으로 다음 선을 묻고, 204로 만든 실행을 `runtime.enterIsr`에 넣는다. 활성 핸들러 목록은 `Nvic.active`(JavaScript 배열)를 `updateTick`이 Rust로 맞춘다. 실행 문맥과 예약은 7단계에서 `runtime.js`와 함께 옮긴다.
- **halcore**: 핸들 목록(`handle`·`require`)과 UART·I2C·SPI·ADC·TIM의 Init 검사가 여기로 왔다.
- **newlib**(`interp/newlib.rs`, 연산 212~214): `_write`·`_read` 훅. FSP 어댑터도 쓴다.
- **halpwm**(`interp/halpwm.rs`, 연산 208): PWM DMA와 WS2812의 비트. LED에 넣는 것은 `hal.js`의 `leds`.
- **hal.js에 남은 것**: 버스·핀·부품에 닿는 함수(`bind`가 등록), 실행 순서(`poll`·`dispatch`), 예전 예제용 CAN·I2S(`catalog-peripherals.js`), 상수 표.
- **6단계의 다음**: FSP 어댑터(`fsp-interp`, `fsp-transfer`, `fsp-can`, `fsp-flash`, `fsp-usb`), `c-types`.

## 1.63.73 Rust 이전(62번) 6단계 ⑰⑱: HAL 본체(GPIO·클록·ADC, UART·I2C·SPI)

- **halcore**(`rust/stm-core/src/interp/halcore.rs`, 실행기 연산 170~174): GPIO 초기화와 Pinout의 비교, F103의 AFIO·리맵·JTAG 확인, 클록 조회, ADC(폴링·인터럽트·타이머 트리거·DMA), 표준 함수(printf·puts·putchar·rand·atoi 등). MCU 설정은 묶일 때 JSON으로 한 번 넘긴다.
- **halbus**(`interp/halbus.rs`, 연산 180~190): HAL_UART·HAL_I2C·HAL_SPI의 전송과 슬레이브. 선과 부품에는 `bus.*` 함수로만 닿는다. 이 함수들이 7단계에서 버스를 옮길 때 바뀔 경계다.
- **hal.js에 남은 것**: 주변장치 초기화 검사(UART·I2C·SPI), 인터럽트 대기열과 실행 순서(`queue`·`dispatch`·`poll`), EXTI 대기 비트, NVIC 함수, HAL_Delay, `_write`·`_read` 훅, 예전 예제용 CAN·I2S(`catalog-peripherals.js`).
- **hal-dma.js에 남은 것**: 타이머 PWM의 DMA(WS2812 부품 해독).
- **6단계의 다음**: `hal.js`의 나머지, FSP 어댑터, `c-types`.

## 1.63.72 Rust 이전(62번) 6단계 ⑮⑯: 카메라 인터페이스, SD 카드

- **DCMI**(`rust/stm-core/src/interp/haldcmi.rs`, 실행기 연산 150~153): 핸들, 캡처의 시각, 인터럽트와 콜백. JavaScript(`src/hal-dcmi.js`)는 카메라다: 회로의 부품, 사용자 이미지, 센서가 본 프레임의 바이트(`dcmi.frame`·`dcmi.copy`), 미리보기.
- **SD 카드**(`rust/stm-core/src/sdcard.rs`): 섹터 저장소와 FAT32. 열린 카드는 Rust가 번호로 들고 있고 `SparseDisk`(`src/sdcard.js`)는 그 번호를 가진 얼굴이다. 섹터는 `stm_sd_read`·`stm_sd_write`와 공용 버퍼(`stm_sd_buffer`)로 오간다. SPI 모드 카드(`catalog-buses.js`)와 펌웨어 에뮬레이터의 SD 카드가 같은 얼굴을 쓴다.
- **FatFs·HAL_SD**(`interp/halsd.rs`, 연산 160~165): 파일·폴더 상태는 프로그램의 FIL·DIR 구조체로 찾는다. 오류는 결과 코드(`Stop::Fat`: 출력하고 돌려줌)와 프로그램을 멈추는 것(`Stop::Program`)으로 나뉜다. JavaScript(`src/hal-storage.js`)는 배선(`sd.card`·`sd.wired`), 프로젝트에 저장(`sd.flush`), 사용자가 넣는 파일을 맡는다.
- **6단계의 다음**: `hal.js` 본체, FSP 어댑터, `c-types`.

## 1.63.71 Rust 이전(62번) 6단계 ⑫~⑭: DAC, 동기 USART, CAN 어댑터 / CAN 모델·폴더 충돌 결함 수정

- **DAC**(`rust/stm-core/src/interp/haldac.rs`, 실행기 연산 120~123): `hal-dac.js` 전부 — 채널 설정, 값 정렬, 소프트웨어·타이머 TRGO 트리거, 잡음·삼각파, DMA 표 재생, 상수 표(`hal_dac_constants`). JavaScript는 핀 찾기(`dac.pinFor`), 핀 전압 쓰기(`dac.output`·`dac.release`), MspInit 콜백(`dac.callback`)만 준다.
- **동기 USART**(`interp/halusart.rs`, 연산 130~133): 핸들과 초기화 검사, 기다리는 전송, 인터럽트 전송, DMA 전송, 중단. 한 프레임이 선에서 하는 일(CK·TX 파형, 시프트 레지스터 부품, RX)은 버스와 부품 모델을 쓰므로 `src/hal-usart.js`에 남아 `usart.exchange`로 불린다. 7단계에서 버스와 함께 옮긴다.
- **Rust 어댑터끼리의 DMA**: `haldma.rs`의 `Source`(항목·끝·콜백 이름·인터럽트가 처리될 때 할 일)를 구현하고 `start_native`로 시작한다. JavaScript를 거치지 않는다. JavaScript 쪽 전송(번호로 부르는 `dma.*`)은 UART·ADC·SPI·I2C·PWM이 아직 쓴다.
- **새 어댑터를 만들 때**: 실행기에 상태를 두면 초기화 버튼(NRST) 뒤 새 어댑터가 묶일 때 상태를 새로 만드는 연산이 있어야 한다(USART는 133).
- **CAN**(`interp/halcan.rs`, 연산 140~143): HAL_CAN 드라이버 전부. 컨트롤러 모델(`emu/stm32/can.rs`)은 전부터 Rust이고, 모델의 클록·이벤트·인터럽트 선과 회로의 버스는 `src/hal-can.js`에 남아 레지스터를 `can.read`·`can.write`로 내준다.
- **CAN 모델 수정**(해석기와 STM32 에뮬레이터 공통): TSR의 CODE·LOW, 메일박스 3개를 순서대로 하나씩 송신, 채운 메일박스의 쓰기 막음, 중단(ABRQ), 정상 모드 전 요청 유지, 절전 진입·깨어남 표시(SLAKI·WKUI·AWUM).
- **폴더 충돌 수정**(`src/project-folder-ui.js`): 확인 두 개가 겹치면 이미 고른 충돌 창이 다시 열려 폴더 저장이 멈췄다. 고른 횟수(`settled`)로 늦은 확인을 버린다.
- **6단계의 다음**: `hal-dcmi`, `hal-storage`, 그 뒤 `hal.js` 본체와 FSP 어댑터.

## 1.63.70 Rust 이전(62번) 6단계 ⑪: DMA 전송 엔진

- **옮긴 것**(`rust/stm-core/src/interp/haldma.rs`, 실행기 연산 100~110): 스트림 상태, 핸들 검사(초기화·연결·요청과 채널 조합·방향), 데이터 폭, 전송 엔진(시작·예약·진행·정지·일시정지·재개, 순환, 절반·완료 인터럽트), `HAL_DMA_PollForTransfer`, 메모리→메모리 전송, `HAL_DMA_*`·`__HAL_DMA_*`, 요청 표(`hal_dma_requests`).
- **JavaScript에 남은 것**(`src/hal-dma.js`): UART·ADC·SPI·I2C·타이머 PWM의 DMA 경로와 WS2812 해독. 버스와 부품 모델을 직접 쓰므로 그것들을 옮기는 7단계에 함께 옮긴다.
- **둘을 잇는 방법**: JavaScript가 전송마다 번호를 주고 시작한다. 엔진은 항목마다 `dma.item`, 절반·완료 인터럽트에 `dma.interrupt`, 끝에 `dma.done`을 그 번호로 부른다. 메모리→메모리 전송은 Rust 안에서 끝난다. 그 밖에 `dma.notice`(쓰는 인터럽트 선 알림), `dma.queue`.
- **다른 어댑터에 주는 객체**: `link.st`는 전과 같은 이름(busy·circular·index·count·remaining·gen·base·handle·irq)으로 읽히고 busy·index·count·remaining·gen은 쓸 수 있다. `hal-dac.js`·`hal-usart.js`·`hal-dcmi.js`·`hal-storage.js`가 그대로 쓴다.
- **6단계의 다음**: `hal-dac`, `hal-usart`, `hal-dcmi`, `hal-can`, `hal-storage`, 그 뒤 `hal.js` 본체와 FSP 어댑터.

## 1.63.69 Rust 이전(62번) 6단계 ⑩: 타이머 어댑터

- **옮긴 것**(`rust/stm-core/src/interp/haltim.rs`, 실행기 연산 90~98): `hal-timers.js`의 `HalTimers` 전부 — 상태와 채널, 초기화 검사, 위상으로 두는 카운터(업·다운·센터), 업데이트 이벤트·반복 카운터·One Pulse, PWM과 상보 출력, 출력 비교, 입력 캡처, 엔코더, 플래그 폴링, 실행 중 값 바꾸기.
- **핀**: 출력은 실행기의 핀 함수(`runtime.call`의 pinMode·digitalWrite·analogWrite·analogWriteFrequency)를 부른다. 핀 읽기(`read`)와 1 Hz 미만 PWM 주파수(`pwmFrequency`)는 `runtime._hostFns`에 더했다.
- **hal.js에 묻는 것**(`hal-timers.js`의 `bind`가 등록): `tim.handle`·`tim.require`(핸들 확인; 타이머 이름을 돌려준다), `tim.config`(Pinout의 프리스케일러·주기), `tim.pinFor`·`tim.hasPin`, `tim.clock`(프리스케일러 앞의 타이머 클록), `tim.trgoNames`, `tim.queue`.
- **다른 어댑터에 주는 객체**: `timerModel.states.get(id)`(active·trgo·repetition을 읽는 객체; 초기화 전에는 undefined), `get(ptr, r)`, `channel(s, key)`(kind·active·it·pulse·pin; active·it·pulse는 쓸 수 있다), `period(s)`·`hz(s)`·`freeze(s)`·`syncActive(s)`·`pwm(s, ch, r)`. hal.js의 ADC 트리거, `hal-dac.js`, `hal-dma.js`가 그대로 쓴다.
- **옮기기 전에 남기는 기록에서 배운 것**: 직접 쓴 프로그램은 `HAL_NVIC_EnableIRQ`를 불러야 인터럽트 콜백이 돈다(생성된 MspInit이 하는 일). 처음 남긴 RTC 기록은 콜백이 한 번도 돌지 않은 것이었고, 선을 켜고 옮기기 전 어댑터를 잠시 되돌려 다시 남겼다(`dc0c1a8`). 기록을 남긴 뒤에는 횟수(알람·업데이트·비교 인터럽트)가 0이 아닌지 눈으로 본다.
- **6단계의 다음**: `hal-dma`(타이머·DAC·UART·ADC·SPI가 이 위에 있다), `hal-dac`, `hal-usart`, `hal-dcmi`, `hal-can`, `hal-storage`, 그 뒤 `hal.js` 본체와 FSP 어댑터.

## 1.63.68 Rust 이전(62번) 6단계 ⑨: RTC 어댑터

- **옮긴 것**(`rust/stm-core/src/interp/halrtc.rs`, 실행기 연산 85~87, 요청 `hal_rtc_tables`): `hal-rtc.js`의 달력(2000-01-01부터의 초, 프리스케일러에 따른 빠르기), 시각·날짜의 설정과 읽기(BIN·BCD, 12시간제), 알람 A·B와 F4 마스크, F4 WakeUp 타이머, F1 초 인터럽트, 백업 레지스터, 상수 표.
- **날짜 계산**: JavaScript의 `Date.UTC`·`getUTCDate` 대신 날짜 ↔ 일수 변환(그레고리력)을 직접 한다. 없는 날짜(4월 31일)는 다음 달로 넘어가는 것까지 같게 해서 "…월에는 …일이 없습니다" 판정이 같다.
- **상태 객체**: `HAL_RTC_Init`이 달력 상태를 새로 만들고, 예약된 검사(초마다의 알람 검사, WakeUp)는 자기가 만들어질 때의 상태를 붙들고 있다. 알람 목록과 WakeUp 타이머는 새 상태와 공유한다 — JavaScript의 클로저가 하던 그대로다(재초기화 뒤 예전 검사가 계속 도는 것도 같다).
- **`hal-rtc.js`**: 상수 표를 받고 RTC 이름의 호출을 Rust에 넘긴다. `invoke`는 Rust가 알려 준 인터럽트 선을 `hal.drain`으로 돌린다. hal.js에 묻는 것은 `rtc.notice`·`rtc.callback`·`rtc.queue`.
- **6단계의 다음**: `hal-timers`, `hal-dma`, `hal-usart`, `hal-dac`, `hal-dcmi`, `hal-can`, `hal-storage`, 그 뒤 `hal.js` 본체와 FSP 어댑터.

## 1.63.67 Rust 이전(62번) 6단계 ⑧: 워치독 어댑터, Rust 쪽 어댑터의 통로 / 저장 상태 경합 수정

- **Rust 쪽에서 도는 어댑터**(첫 번째: 워치독 `rust/stm-core/src/interp/halwdg.rs`): 어댑터가 프로그램 옆에서 돌며 핸들 구조체를 직접 읽는다. 다른 어댑터를 옮길 때 같은 통로를 쓴다.
  - 예약 이벤트: `Machine::native_event(at_ms, 함수)` → 번호를 붙여 JavaScript의 `runtime.event`에 넣는다(`_hostFns.event`). 시각이 되면 JavaScript가 연산 81로 그 번호를 돌려주고 Rust가 함수를 실행한다. 순서(같은 시각의 예약 순서)는 JavaScript의 예약 목록이 정하므로 전과 같다.
  - 인터럽트 작업: `Machine::native_job(대기열 함수, irq, key, 프로그램)` → 번호가 `hal.queue`에 들어가고, 서비스될 때 `runtime._job(번호)`가 연산 82로 Rust 프로그램을 시작해 제너레이터로 돈다(사용자 콜백을 부르고, 기다리고, 선점될 수 있다).
  - JavaScript의 함수를 이름으로 부르기: `abi::host_fn(m, 이름, 인자)`(가져오기 11) → `runtime._hostFns[이름]`. 실행기 자신의 것은 `event`·`warn`·`restart`, 어댑터의 층이 자기 것을 더한다(워치독: `wdg.resetCause`·`wdg.notice`·`wdg.callback`·`wdg.queue`·`wdg.flag`·`wdg.clearFlags` — hal.js가 아직 가진 상태).
  - 리셋: `reset_state`가 기다리던 Rust 이벤트·작업을 버린다(JavaScript의 예약 목록도 비워진다). 워치독 상태는 어댑터마다 새로 만든다(연산 80; 리셋 뒤 새 어댑터가 처음 불릴 때). 반복 리셋을 세는 기록만 실행기에 남는다.
- **`hal-wdg.js`**: 상수 표를 받고, 워치독 이름의 호출을 Rust에 넘기는 층. `invoke`가 "reset"을 받으면 `{kind:'reset'}`을 내놓는 제너레이터를, "drain"을 받으면 `hal.drain`을 돌려준다.
- **저장 상태 경합 수정**(`app-core.js`·`app-files.js`): 타이핑이 예약한 폴더 저장이 Ctrl+S 뒤에 실행되어 "파일 저장됨"을 "폴더에 저장됨"으로 바꾸던 것. 파일 저장이 폴더에 쓰면 예약된 폴더 저장을 취소하고, 쓰는 중이던 폴더 저장은 끝나도 문구를 바꾸지 않는다. 1.63.66의 CI가 이것으로 한 번 실패했다(재실행으로 게시).
- **6단계의 다음**: 같은 통로로 `hal-rtc`, `hal-timers`, `hal-dma`, `hal-usart`, `hal-dac`, `hal-dcmi`, `hal-can`, `hal-storage`를 옮기고, 그 뒤 `hal.js` 본체(대기열·선점·GPIO·통신)와 FSP 어댑터.

## 1.63.66 Rust 이전(62번) 6단계 ⑥·⑦: 버퍼의 바이트 보기, NVIC 모델

- **버퍼의 바이트 보기**(`rust/stm-core/src/interp/bytes.rs`, 실행기 연산 70~76): `hal-memory.js`의 `elementSize`·`byteLength`·`readBytes`·`writeBytes`·`readElement`·`writeElement`·`checkRange`. DMA·DCMI·SD·USART가 쓴다. 전송 바이트처럼 긴 수 목록은 `runtime._numbers`로 보낸다(인자 펼침 한도를 피한다).
- **NVIC 모델**(`rust/stm-core/src/halnvic.rs`): `hal-nvic.js`의 표와 `Nvic` 클래스.
  - 만들기·해제·거절될 수 있는 설정은 요청(`hal_nvic_new`·`hal_nvic_free`·`hal_nvic_name`·`hal_nvic_set_grouping`·`hal_nvic_set_priority`), 나머지는 수만 오가는 내보내기(`stm_nvic_get`·`stm_nvic_set`·`stm_nvic_active`·`stm_nvic_encoded`·`stm_nvic_calc`)다. 문장마다 불리는 선점 판단이 여기를 지난다.
  - 인터럽트 선은 번호(모델을 만들 때 준 이름 목록의 자리)다. JavaScript의 `Nvic`가 이름 ↔ 번호를 맡는다.
  - `active`는 JavaScript 배열 그대로이고(어댑터들이 배열로 쓴다) 모델에 물을 때 Rust에 맞춘다. `encoded`는 바꾸면 Rust에 전하는 Map, `tick`은 Rust의 값을 읽고 쓰는 객체다.
- **요청 이름 주의**: NVIC 설정 쪽(`mcu.rs`)에 `nvic_tables`·`nvic_problems`가 이미 있다. 어댑터 모델의 요청은 `hal_nvic_*`다(같은 이름을 쓰면 앞의 것이 가려진다 — `lib.rs`의 분기가 먼저다).
- **검사 중에 지킬 것**: `tests/unit/rust-core.test.js`가 커밋된 wasm이 지금 트리의 Rust 소스로 만든 것인지 본다. 게시 전 검사의 단위 시험이 도는 동안에는 `rust/stm-core/src`를 고치지 않는다(1.63.65의 검사에서 이 시험이 그래서 한 번 실패했다).
- **옮기기 전 코드**: `tests/unit/helpers/hal-memory-before-move.js`, `hal-nvic-before-move.js`.
- **6단계의 다음**: HAL 어댑터의 나머지(`hal-wdg`, `hal-rtc`, `hal-timers`, `hal-dma`, `hal-usart`, `hal-dac`, `hal-dcmi`, `hal-can`, `hal-storage`, `hal.js`)와 FSP 어댑터. 이들은 실행기의 예약 이벤트(`runtime.event`에 넘기는 JavaScript 함수)와 버스·세션 객체를 쓴다.

## 1.63.65 Rust 이전(62번) 6단계 ⑤: 실행 중인 프로그램의 C 라이브러리

- **옮긴 것**(`rust/stm-core/src/interp/stdio.rs`): `hal-stdio.js`의 printf 형식(`formatPrintf`), `stringCall`(sprintf·snprintf, `<string.h>`, sscanf, strtol 계열, atof 계열, `<ctype.h>`), 값↔바이트(`valueBytes`·`bytesValue`·`memoryBytes`), `writeCString`, %f·%e의 자릿수(`cFixed`·`cExponential`).
- **C 문자열**: 0으로 끝나는 문자 코드의 줄이고, JavaScript가 문자열로 들고 있던 것과 같게 UTF-16 단위로 다룬다.
- **자릿수**: double을 정확한 값으로 놓고 큰 정수(32비트 단위)로 반올림한다. 중간값은 짝수 쪽(2.5 → "2")이라 ARM GCC의 printf와 같다.
- **부르는 길**: 실행기 연산 60~67(`abi.rs`). `hal-stdio.js`가 실행기의 `_one`·`_list`로 부른다. 실행 중인 프로그램 없이 형식만 쓰는 경우(시험)는 요청 `c_printf`·`c_fixed`·`c_exponential`.
- **JavaScript에 남은 것**: `numberBytes`·`bytesNumber`(한 줄짜리 변환; 어댑터들이 직접 쓴다 — 어댑터와 함께 옮긴다), `runtime.format`(아두이노 `Serial.print`와 `String`이 쓴다).
- **옮기기 전 코드**: `tests/unit/helpers/hal-stdio-before-move.js`.
- **6단계의 다음**: HAL 어댑터(`hal.js`와 `hal-*`), FSP 어댑터. 어댑터는 버스·부품 모델·세션(7단계)의 객체를 직접 쓰므로, 그쪽에 묶이지 않은 부분부터 옮긴다.

## 1.63.64 Rust 이전(62번) 6단계 ④: 내장 인터프리터의 실행기

- **Rust 쪽**(`rust/stm-core/src/interp`):
  - `tree.rs`: 파서의 프로그램을 Rust 구조로 한 번 읽는다(노드 종류, 자식, 선언, case; 반복문이 "세는 반복문"인지도 여기서 정한다).
  - `mod.rs`: 값과 범위. `Value`(수, 글, 함수, 라이브러리, 장치, 초기값 목록, 배열, 구조체, 포인터, JavaScript만 아는 값), 셀(`CellData`: 값·const·소속 범위·형·volatile·인터럽트가 썼는지), `Scope`, 그리고 실행 없이 하는 일(선언, 복사, 형 변환, typeLayout, 기본값, 초기화, 공용체 바이트, 이항 연산).
  - `exec.rs`: `reference`·`evaluate`·`statement`·`invoke`·`checkpoint`·`run`과 식의 선언된 형. JavaScript의 제너레이터 함수와 한 줄씩 대응하는 `async` 함수이고, 멈춤(`stop`)은 한 번 Pending을 돌려주는 future다. 블록·반복문·호출을 떠날 때의 정리(JavaScript의 finally)는 Drop 가드가 한다.
  - `abi.rs`: 경계. 값은 "전달 목록"으로 오간다(부르는 쪽이 인자를 넣고 받는 쪽이 결과를 넣는다). 셀·배열·구조체·범위·장치는 손잡이(번호)로 오가고, JavaScript의 얼굴 객체가 살아 있는 동안 Rust가 그 값을 붙들고 있다. 내보내기: `ivm_new/free`, `ivm_get/set`(단계 수·시간 같은 수), `ivm_op`(연산 52가지), `ivm_resume/drop`(실행 단위), `ivm_x_*`(전달 목록), `ivm_release`. 가져오기: `interp.host`(어댑터 함수 호출, 아두이노 함수, 장치 호출, 레지스터·메모리 대역, 선점 여부, 전역 선언, 어댑터 셀 읽기·쓰기, 배열 밖 메시지).
- **`runtime.js`**: Rust 실행기의 JavaScript 쪽.
  - 그대로인 것: 일정(`tick`, 실행 문맥과 `enterIsr`·`stepContext`, 예약 이벤트, 타이머, 핀 인터럽트), 아두이노 함수(`call`), `format`, 디버그 `resume`.
  - 바뀐 것: `run`·`invoke`·`evaluate`는 Rust 실행 단위를 도는 제너레이터(`_drive`)다. 어댑터 함수가 기다리면(지연·전송) 그 제너레이터가 내놓는 값을 그대로 밖으로 넘기고, 끝나면 결과를 Rust에 주고 이어 간다.
  - 값의 얼굴: `CellFace`(value·constant·dataType·pointeeType·volatile·async·cols·readOnly·owner), `ArrayFace`(cells는 길이·원소를 읽을 때 Rust에 묻는 배열), `StructFace`(type·fields·last·bytes), `ScopeFace`(cells·alive), `DeviceFace`. 같은 값은 같은 얼굴 객체다(손잡이 → WeakRef). 어댑터가 직접 만든 셀·배열·구조체 객체는 Rust에 처음 넘어갈 때 그 자리에서 얼굴이 된다. 값을 계산해 주는 셀(getter가 있는 셀: 데이터 플래시)은 값이 JavaScript에 남고 Rust가 읽고 쓸 때 묻는다.
  - `steps`·`microTime`·`polls`·`atomic`·`depth` 등은 Rust에 있는 수를 읽고 쓰는 접근자다. `globals`·`scopes`·`frames`·`location`·`vars`도 Rust에서 읽는다.
- **옮기기 전 코드**: `tests/unit/helpers/runtime-before-move.js`, `c-expression-type-before-move.js`(비교 시험용). `src/c-expression-type.js`는 지웠다. `c-types.js`는 `runtime.coerce`와 시험이 써서 남아 있다.
- **속도**: 계산 위주 스케치 1,610 → 1,064 ms. 식 하나마다 future를 하나 만드는 방식 그대로이고, 호출이 없는 식을 한 번에 계산하는 길은 아직 없다.
- **6단계의 다음**: HAL 어댑터(`hal.js`, `hal-*`), FSP 어댑터(`fsp-interp.js`, `fsp-*`, RA 데이터 플래시), 그리고 `runtime.js`에 남은 일정·아두이노 함수(세션과 함께 7단계).

## 1.63.63 Rust 이전(62번) 6단계 ③: compileHal과 c-inline

- **HAL 프로젝트 컴파일**(`rust/stm-core/src/chal.rs`; 요청 `c_compile_hal`, `hal_source_tables`): HAL 구조체 표(F4 54개, F1은 11개가 다르고 F4 전용 10개가 없다), 정수로 읽는 형 이름, 빈 것으로 읽는 헤더 목록, 그리고 전처리 → 파싱을 한 번에 하는 `compile_hal`. 토큰 단계의 오류(`N행:`)를 원래 파일·줄로 바꾸는 것도 여기서 한다.
- **`hal-source.js`에 남은 것**: 표를 받아 내보내는 것(`HAL_STRUCTS`, `halStructs`, `HAL_ALIASES`), `compileHal`·`prepareHalSource`·`evalCondition`·`expandMacros`의 부르는 층. `prepareHalSource`는 FSP 쪽(`fsp-interp.js`)이 자기 헤더·매크로를 넘겨 계속 쓴다.
- **`parser.js`의 `programOf`**: Rust가 준 프로그램을 인터프리터가 읽는 모양으로 만든다(프로토타입 없는 표, 두 이름의 구조체). `compile`과 `compileHal`이 같이 쓴다.
- **`c-inline`**(`rust/stm-core/src/cinline.rs`; 요청 `c_inline`): 예제의 보조 함수 호출을 main에 넣을 수 있는 블록으로 펼친다. 이름 붙이는 순서(번호)가 결과에 드러나므로 식과 문장을 도는 순서를 전과 같게 했다.
- **알고 둔 차이**: 보조 함수를 인자가 모자라게 부르면 전에는 엔진 오류였고 이제 "…의 인자가 부족합니다."다.
- **시간**: `compileHal` blink 3.7 → 2.9 ms, camera_tft 8.5 → 7.6 ms(줄 지도와 구조체 표가 경계를 넘지 않는다).
- **6단계의 다음**: 실행기(`runtime.js`, `c-expression-type`, `c-types`)와 HAL·FSP 어댑터. 실행기의 값(셀·배열·구조체·포인터)은 JavaScript 객체이고 어댑터(`hal.js`, `hal-*`, `fsp-*`)가 그 객체를 직접 읽고 고치므로, 값을 Rust에 두고 어댑터에는 같은 모양의 얼굴 객체를 주는 방식(5단계의 주변장치 모델과 같은 방식)으로 나눠 옮긴다.

## 1.63.62 Rust 이전(62번) 6단계 ②: 전처리기와 중복 핸들러 검사

- **전처리기**(`rust/stm-core/src/cprep.rs`; 요청 `c_prepare`, `c_condition`, `c_expand`): `hal-source.js`의 `prepareHalSource`·`evalCondition`·`expandMacros`. 주석 제거, 프로젝트 파일의 `#include` 넣기(한 번만), 조건부 블록, 값 매크로는 `#define` 줄로 남기기(파서가 상수로 만든다), 함수형 매크로는 글로 펼치기, 결과의 줄마다 원래 파일·줄을 적은 줄 지도.
- **`hal-source.js`에 남은 것**: 구조체 표(`HAL_STRUCTS` 등), 계열의 헤더 이름 목록(`systemHeaders`), `compileHal`, 그리고 세 함수의 부르는 층. 계열 자료(HAL 접두사, 칩 매크로)는 JavaScript가 정해 `headers`·`defines`로 넘긴다.
- **중복 핸들러 검사**(`rust/stm-core/src/irqdup.rs`; 요청 `irq_duplicates`, `irq_duplicate_message`, `hal_callback_for`): `irq-duplicates.js`의 세 함수. RA 프로젝트인지는 JavaScript가 먼저 본다.
- **그대로 둔 예전 동작**(옮기면서 고치지 않았다): 중복 핸들러 검사는 지시문 줄을 비운 글에서 찾은 자리를 원문에 그대로 쓴다(앞에 지시문이 있으면 "생성된 형태인지" 보는 창이 어긋난다). 이름 바로 뒤에 괄호가 오는 `#define`은 이름의 마지막 글자가 빠진 채 기억된다. `\r`이 붙은 줄의 지시문은 보지 않는다(앱은 소스를 `\n`으로 맞춰 둔다).
- **시험용**: `prepProbe.seen`, 옮기기 전 코드 `tests/unit/helpers/hal-source-before-move.js`·`irq-duplicates-before-move.js`.
- **6단계의 다음**: `hal-source.js`의 표와 `compileHal`, `c-inline` → 실행기(`runtime.js`, `c-expression-type`, `c-types`)와 HAL·FSP 어댑터.

## 1.63.61 Rust 이전(62번) 6단계 ①: 내장 인터프리터의 C 파서

- **옮긴 것**(`rust/stm-core/src/cparse.rs`, 요청 `c_compile`): `parser.js`의 `compile` 전부 — 토큰 나누기(`#include` 확인, `#define`을 상수 선언으로 바꾸기), 선언·식·문장·구조체·공용체·열거형·함수의 트리, 상수식 계산, 그리고 파서가 쓰던 `c-types.js`의 변환·연산·숫자 상수 읽기.
- **`parser.js`에 남은 것**: 요청을 보내고 결과를 전과 같은 모양으로 돌려주는 층. `functions`·`structs`·`unions`를 프로토타입 없는 객체로 만들고, 프로젝트가 준 구조체는 준 객체로, 이름이 둘인 구조체는 한 목록을 같이 가리키게 한다(Rust가 `same`으로 알려 준다). 실패는 `{message, location}`으로 받아 Error로 던진다.
- **트리**: 옮기기 전과 키·순서까지 같다. 줄 정보(`loc`)는 줄 지도의 항목과 같은 값이지만 같은 객체는 아니다(전에는 지도의 객체를 그대로 가리켰다 — 동일성을 보는 코드는 없다).
- **`c-types.js`**: 실행 중(`runtime.js`)에 연산마다 쓰이므로 JavaScript에 그대로 있다. 같은 계산이 Rust에도 있다(파서의 상수식용) — 인터프리터 본체를 옮길 때 하나로 합친다.
- **알고 둔 차이**: 문자열 상수의 짝 없는 서로게이트는 이제 오류다. 식 뒤의 `toString`·`constructor` 같은 이름을 연산자로 읽던 결함이 없어졌다. 컴파일 시간은 늘었다(blink 0.6 → 2.6 ms, camera_tft 1.6 → 7.1 ms: 구조체 표·줄 지도·트리를 JSON으로 주고받는 값).
- **시험용**: `parserProbe.seen`(컴파일에 들어오는 소스와 옵션을 본다), 옮기기 전 파서 `tests/unit/helpers/parser-before-move.js`.
- **6단계의 다음**: 전처리(`hal-source.js`의 `prepareHalSource`), `c-expression-type`·`c-inline`·`irq-duplicates`, 그 뒤 실행기(`runtime.js`)와 HAL·FSP 어댑터.

## 1.63.60 Rust 이전(62번) 5단계 ④-4: 칩의 인터럽트 선 묶음과 타이머가 묻는 것

- **인터럽트 선**(`mod.rs`의 `Bus::irq_number`): "선마다 누가 잡고 있는가"를 버스가 든다. 선이 바뀌거나 다시 켜지면 NVIC의 선을 그 자리에서 바꾼다. `soc.irqSources`는 그 목록을 Map(인터럽트 번호 → 키의 Set)으로 읽어 주는 접근자이고 `clear()`가 Rust의 목록을 비운다. 순서(선이 처음 쓰인 순서, 키가 들어온 순서)와 비워진 선이 남는 것은 전과 같다.
- **키**: 번호로 주고받는다(`rust.js`의 `keyId`·`keyName`). `periph::NAMES`의 이름은 그 번호이고, 그 밖의 키(`dma1c3`, `SCI9` …)는 JavaScript가 다음 번호를 준다. 모델 자신의 이름으로 잡는 경우(`irq_number_own`)는 `attach` 때 그 키를 모델에 알려 둔다.
- **이름으로 거는 선**(`soc::irq(name, …)`): 칩이 `IRQ` 표를 버스에 알려 둔다(`bus.irqName`). 표에 없는 이름은 전처럼 아무 일도 하지 않는다.
- **타이머가 묻던 것**: "이 트리거를 쓰는 곳이 있는가"는 버스가 ADC·DAC에 바로 묻는다(칩이 `bus.triggerUser`로 타이머·트리거마다 누구에게 무엇을 물을지 알려 둔다). `pwmWaveform`은 `soc.options`의 접근자가 되어 바뀔 때 버스에 알린다.
- **JavaScript를 거치는 채로 둔 것**: 트리거를 보내는 것(`soc.trigger`), DMA 선, 핀 게시, 모델별 면(`_face`). 트리거 보내기는 한 번 옮겼다가 되돌렸다 — 재생 시험이 그 호출을 감싸 기록한다.
- **속도**: TIM2 CNT 읽고 쓰기 루프 1.6 → 4.5 M사이클/초(JavaScript 경유 → 직접). 쓰기 중 가져오기 10 → 0번.
- **5단계에 남은 것**: `machine.js`의 나머지(잠듦 처리, 단계 실행, 세미호스팅, 폴트 설명), 버스의 JavaScript 쪽 길(디버거 읽기·쓰기, ELF 싣기), RA6E1의 버스와 데이터 플래시, 세 칩의 본체(시간축·리셋·핀 경로·DMA 선·바깥 연결). 데이터 플래시는 인터프리터도 쓰므로 6단계와 함께 옮긴다. 나머지(`machine.js`의 나머지, 버스의 JavaScript 쪽 길, 칩의 본체)는 이벤트·장치·리셋·바깥 연결이 JavaScript 객체(세션의 콜백, 면)에 묶여 있어 7단계(세션·부품 모델)와 함께 옮긴다. 다음은 6단계(인터프리터)다.

## 1.63.59 Rust 이전(62번) 5단계 ④-3: machine.run의 조각 루프를 Rust에서 돈다

- **`cpu.runSlices(target, slice, limit, first)`**(`cpu.rs`의 `run_slices`): 조각(기본 64사이클)을 돌고, 조각 끝마다 코어의 타이머를 진행시키고(`scs.sync_to`) 칩의 예약 이벤트가 때가 됐으면 실행한다(`Bus::tick` → `emu.tick` → `soc.sync()`). 조각이 "사이클을 다 썼다"로 끝나는 동안 반복한다.
- **JavaScript로 돌아오는 때**: 조각이 다른 이유로 끝남(잠듦·중단점·BKPT·리셋·정지·잠금), `target`에 닿음, `limit`(기계 자신이 `machine.schedule`로 예약한 다음 이벤트)에 닿음, 실행 중에 `machine.schedule`이 불림(`cpu.yieldSlices`). 그 뒤는 `machine.run`의 전과 같은 코드가 처리한다.
- **쓰는 조건**(`machine._slicesOnRustSide()`): tick이 있는 장치가 SCS와 칩의 라우터(`syncOnly`)뿐이고 칩이 버스에 시간 기준을 알렸을 때(`bus._chip`). `machine.rustSlices = false`나 `directAccess.on = false`면 전의 JavaScript 루프다.
- **SCS의 tick**: 기계의 장치로서는 "기계의 사이클 수까지 진행"이 됐고(`stm_emu_scs_sync`), 어디까지 진행했는지는 Rust가 든다. `machine`의 장치 상태(`st.last`)는 SCS에 대해서는 부르는 때만 정한다. `scs.tick(n)`을 기계 없이 직접 부르면 전처럼 n사이클을 진행한다.
- **속도**(JavaScript 루프 → Rust 루프, M사이클/초): F446 연산 루프 81.3 → 121.6, SysTick 1 kHz를 켠 채 89.2 → 123.0, GPIO 읽고 쓰기 34.7 → 39.7, RA6E1 연산 루프 61.3 → 79.9.
- **남은 것**: ④-4(칩의 인터럽트 선 묶음·트리거·DMA 선·옵션, RA6E1의 버스와 데이터 플래시). 잠듦(WFI) 처리와 디버그 단계 실행은 JavaScript에 남아 있다.

## 1.63.58 Rust 이전(62번) 5단계 ④-2: 모델의 예약 이벤트·시각·클록을 Rust 안에서 답한다

- **모델의 이벤트**(`timecore.rs`): 칩이 버스에 알린 모델이 `soc::after`·`at_us`·`at`·`defer`로 예약하면 시간 코어가 "모델 포인터와 번호"로 들고 있다가(`at_own`) 때가 되면 그 모델의 `event(n)`을 바로 부른다(`take_calling`: `stm_time_take`가 이것이다). JavaScript의 이벤트와 같은 힙·같은 순서 번호라 순서는 전과 같다.
  - 핸들: 모델의 이벤트는 `-(순서 번호 + 1)`, JavaScript 쪽은 전처럼 1부터. `soc::cancel`이 부호로 가른다. 이미 불렸거나 `clear`로 지워진 이벤트의 취소는 무시한다.
  - 모델 이벤트가 한 번의 `take`에서 백만 번 불리면 `-2`를 답하고, `Scheduler.run`이 JavaScript 이벤트 때와 같은 오류를 낸다.
- **시각·클록·정지 상태**(`periph.rs`의 `soc`): `now`·`now_us`·`clock(field)`·`pclk1`·`halted`·`dbg_frozen_index`를 버스가 아는 값으로 답한다. 칩은 `soc.clock`과 `soc.halted`를 대입할 때 버스에 알린다(둘 다 접근자가 됐다: `bus.clock(v)`, `bus.halted(v)`). 칩에 없는 클록 필드는 NaN이다(전에도 undefined가 NaN으로 넘어갔다).
- **칩을 모르는 모델**은 전처럼 JavaScript에 묻는다: 가짜 칩을 쓰는 시험, `directAccess.on = false`, 그리고 생성자 안에서 `attach` 전에 한 예약(RA6E1 워치독의 자동 시작 등 — 그 이벤트는 JavaScript 함수로 남고, 같은 힙에서 같이 돈다).
- **속도**(레지스터 읽고 쓰기 루프, JavaScript 경유 → 직접, M사이클/초): F446 GPIOA 9.4 → 37.1, USART2 SR 5.0 → 11.3, TIM2 CNT 1.4 → 2.2, RA6E1 ICU 7.0 → 16.0, GPT1 CNT 8.9 → 28.9.
- **남은 경계**(④-4에서): 모델이 칩의 묶음에 묻는 것 — 인터럽트 선(`irq`·`irqNumber`), 트리거(`triggerWanted`·`trigger`), DMA 선, 핀 게시, 옵션(`pwmWaveform`). TIM2 CNT에 쓰면 아직 10번 묻는다.

## 1.63.57 Rust 이전(62번) 5단계 ④-1: 코어가 주변장치 레지스터를 Rust 안에서 바로 읽고 쓴다

5단계의 남은 부분(칩·실행 루프·버스의 장치 찾기)을 ④로 부르고 묶음으로 나눈다: ④-1 버스의 장치 찾기(이번) → ④-2 장치의 예약 이벤트와 시각 → ④-3 실행 루프 → ④-4 칩의 인터럽트·DMA 묶음과 RA6E1의 버스(데이터 플래시).

- **직접 접근**(`emu/mod.rs`의 `Bus`): 칩이 모델마다 `bus.attach(base, size, 면, {raw, gate})`로 블록을 알린다. 코어가 메모리 밖 주소를 읽고 쓰면 버스가 그 목록에서 찾아 모델을 바로 부른다. 순서는 JavaScript 경로와 같다 — 예약 이벤트가 있으면 먼저 실행(`emu.sync` → `soc.sync()`), RCC 게이팅(`gate`: 이름 번호), STM32는 워드·shift·mask, RA6E1(`raw`)은 오프셋·크기 그대로.
- **목록에 없는 주소**는 전처럼 JavaScript 버스(`slowRead`·`slowWrite`)에 묻는다: 비트밴드, 시스템 메모리, SCS(PPB), 칩에 없는 블록(버스 폴트), RA6E1의 모르는 레지스터와 FACI 명령 영역. JavaScript에서 하는 접근(디버거, DMA 모델의 `bus.read32`)도 그 길이다 — 두 길이 같은 모델에 닿는다.
- **누구의 호출인가**: 전에는 면이 호출 전후로 JavaScript 변수(`current`)를 바꿨다. 이제 Rust가 들고 있고(`periph::within`), `emu.soc(모델, 번호, a, b, c)`로 넘긴다. JavaScript는 모델 포인터로 면을 찾는다(`rust.js`의 `FACES`, 약한 참조). 면의 `_in`·`within`은 이름만 남았다.
- **폴트**: 코어가 직접 부른 호출 안에서 난 버스·코어 폴트는 던지지 않고 코어에 넘긴다(번호에 `NATIVE_CALL` 0x100이 붙어 온다). 전에는 `emu.read`·`emu.write`의 try가 잡았는데, 이제 그 사이에 JavaScript 프레임이 없다. 첫 폴트가 남는다. 모델은 끊기지 않고 실패 답을 받는다(해당: STM32 DMA의 FIFO 비우기).
- **끄는 스위치**: `bus.js`의 `directAccess.on = false`면 칩이 모델을 알리지 않아 모든 접근이 JavaScript 버스로 간다(시험이 두 길을 비교한다).
- **속도**(레지스터 읽고 쓰기만 도는 루프): F446 GPIOA 8.6 → 29.0 M사이클/초, RA6E1 ICU 4.9 → 12.3. 타이머 CNT는 1.1 → 1.5로 거의 그대로다 — 읽을 때마다 모델이 칩에 시각·예약을 물어 경계를 넘기 때문이고, ④-2에서 옮긴다.

## 1.63.56 Rust 이전(62번) 5단계 ③-19: RA6E1의 저전력 모델

- **옮긴 것**(`rust/stm-core/src/emu/ra6e1/lpm.rs`, 모델 종류 50): Deep Software Standby 레지스터(DPSBYCR·DPSIER·DPSIFR·DPSIEGR), WFI에서 들어갈 모드의 결정, 모드마다 멈추는 것과 되살리기, 이벤트·NMI를 막거나 미뤄 두는 규칙, IRQn-DS 핀 가장자리, 깨울 수 있는 소스 찾기(깨울 수 없는 이유 포함), 깨어남, Deep Software Standby 해제(내부 리셋과 I/O 유지).
- **면에 남긴 것**(`src/emu/ra6e1/lpm.js`의 `LowPower`): 멈춘 모델 객체 — 모델은 번호로 부른다(0 WDT, 1 IWDT, 2 SysTick, 3 RTC, 10+채널 GPT, 20+채널 AGT; `_dev`·`_op`). 실행 로그와 문구(`ra-lpm.js`의 `LpmLog`와 이름 함수 — 인터프리터와 같이 쓴다). 소스는 모델이 "비트 × 8 + 이유 번호"로 주고 면이 이름과 문구로 바꾼다.
- **면의 멤버**: `mode`·`since`·`hold`·`frozen`·`deferred`·`deferredNmi`·`viaLpm`·`quiet`·`deepcut`·`iokeep`는 읽기, `dpsbycr`·`dpsier`·`dpsifr`·`dpsiegr`은 읽고 쓰기(시험이 값을 넣는다).
- **시스템 블록**(`chip.rs`): 저전력 모델에 묻는 것을 SBYCR(쓰기)과 0x400~0x40C로 좁혔다. 전에는 레지스터 접근마다 물었다(결과는 같다).
- **기록**: `tests/fixtures/moved-emu/ra-lpm-1.63.55.json`(18개, 9,403단계). 재생기에 보기 `lpm`, 단계 `S`(WFI 0·WFE 1로 잠듦)·`W`(예외로 깨어남), GPT·AGT의 시작·정지가 생겼다.
- **남은 것**(5단계 ③의 RA6E1): 버스(`bus.js`와 `ra-data-flash.js`), 칩 본체(`Ra6e1`: 시간축·인터럽트 묶음·핀 경로·리셋). `ra-lpm.js`의 로그 규칙과 문구는 인터프리터와 함께 쓰는 것이라 인터프리터를 옮길 때 같이 옮긴다.

## 1.63.55 Rust 이전(62번) 5단계 ③-18: RA6E1 칩의 자체 블록

- **옮긴 것**(`rust/stm-core/src/emu/ra6e1/chip.rs`, 모델 종류 46~49): `soc.js`에 있던 `RegisterFile`(값만 보관하는 블록 8개), `System`(클록 생성, 리셋 상태, USBCKCR·OPCMTSF 읽기), `Icu`(IELSR·IR·NVIC 선, 이벤트 올리기와 DTC 경유, NMI 레지스터, IRQ 핀 가장자리), `Ports`(PCNTR1~4·PmnPFS·PWPR, 핀의 전기 상태, 입력 비트·가장자리).
- **면에 남긴 것**(`soc.js`의 같은 이름 클래스, `RaModel`을 잇는다): 핀 이름 글자, 회로에 내보내는 상태 객체(타이머의 PWM 정보는 면이 붙인다), 다른 모델에 묻는 것 — 저전력 모델의 레지스터(`lpm.read`·`write`), DTC(`enabled`·`activate`), 주변장치가 핀에 내보내는 값(`peripheralOutput`), 회로의 핀 레벨(`digitalIn`).
- **`soc.resetStatus`**: 시스템 블록의 RSTSR0~2를 읽고 쓰는 객체다(`system.resetStatus`와 같은 것). 쓰는 방법(`s.rstsr1 |= flag`, `{...soc.resetStatus}`)은 전과 같다. 블록의 리셋에도 남는다.
- **전과 다른 점**: 없는 포트 15의 PCNTR에 쓰면 전에는 `P15nn`이라는 없는 핀이 한 번 게시됐는데 이제 아무 일도 없다. 블록 끝을 넘는 접근은 전에는 예외(RangeError)였고 이제 없는 바이트를 0으로 읽는다.
- **기록**: `tests/fixtures/moved-emu/ra-chip-1.63.54.json`(16개, 8,323단계). 재생기(`ra-replay.mjs`)에 보기 `chip`과 단계 `P`(핀의 회로 레벨)·`M`(NMI 요청, 2는 코어가 NMI를 받음)·`Z`(리셋 요청)·`O`(핀이 내보내는 것)가 생겼다.
- **남은 것**(5단계 ③의 RA6E1): 저전력 모델(`lpm.js`와 `ra-lpm.js`), 버스(`bus.js`와 `ra-data-flash.js`), 칩 본체(`Ra6e1`: 시간축·인터럽트 묶음·핀 경로·리셋). 그 뒤 계열별 칩과 `machine`의 실행 루프, `Bus`의 장치 찾기.

## 1.63.54 남겨 둔 결함 정리: CNT > ARR, 동기식 USART의 클록 설정, 카메라 예제의 DCMI

사용자 지시("결함 수정 여부 묻지 말고 다 해결하라고")로 1.63.52·1.63.53에서 "남은 것"으로 적어 둔 것을 고쳤다.

- **타이머의 CNT > ARR**(`emu/stm32/timer.rs`): CNT에 ARR보다 큰 값을 쓰거나, 돌고 있는 카운터보다 작은 ARR을 쓰면(프리로드 없음), 위로 세는 타이머는 카운터 폭의 끝(0xFFFF / 0xFFFFFFFF)까지 센 뒤 갱신 이벤트 없이 0으로 넘어간다. 그 구간은 0보다 작은 위상으로 둔다(`phase_of_written`; `masked`가 카운터 값으로 되돌려 읽는다). 전에는 주기 끝에 붙이거나 0으로 던졌고, 큰 주기에서는 ARR+1로 읽혔다. 아래로 세는 타이머는 쓴 값에서 0까지 내려와 갱신과 함께 ARR을 싣는다(전과 같음). 중앙 정렬은 ARR로 본다.
  - 옮기기 전 모델의 타이머 기록 12개 중 8개가 이 상태에 들어가, 처음 달라지는 단계(모두 CNT·ARR 쓰기)부터의 기대값을 이 버전의 모델로 다시 만들었다(기록 파일의 note).
- **인터프리터 엔진의 타이머**: 1.63.53의 32비트 결함이 없다(JavaScript 숫자로 계산). 시험만 추가했다. 인터럽트 주기 1시간 제한은 오류 메시지다.
- **동기식 USART의 .ioc**(`iocout.rs`): `IPParameters`에서 `CLKPolarity,CLKPhase,CLKLastBit`을 `VirtualMode,BaudRate` 앞에 쓴다. CubeMX 6.19는 목록 순서대로 읽으며, 클록 설정이 `VirtualMode` 뒤에 있으면 버린다.
- **카메라 예제의 DCMI**: 예제의 Pinout에 DCMI 선이 없었고, 그 자리(PB6~PB9, PA6, PC8)를 I2C1·TFT·SPI1 MISO·카메라 RESET이 쓰고 있었다. CubeMX는 핀 없는 DCMI를 버린다.
  - 예제의 핀을 실제 칩(STM32F446RE LQFP64)에 맞췄다: D0 PA9, D1 PA10, D2 PC8, D3 PC9, D4 PC11, D5 PB6, D6 PB8, D7 PB9, VSYNC PB7, HSYNC PA4, PIXCLK PA6(Reserved 핀 + 신호 이름). SCCB는 I2C2(PB10/PC12), 카메라 RESET PC5, TFT CS PB13 · DC PB14, SPI1 MISO PB4.
  - 데이터선은 Pinout에만 있고 회로에는 그리지 않는다(카메라 모델은 선 없이 프레임을 넘긴다. 전선 11가닥을 그리면 교차가 36개가 되어 뺐다).
  - `.ioc`: DCMI 신호를 가진 Reserved 핀에 `<핀>.Mode=Slave_8_bits_External_Synchro`를 쓴다.
  - 코드 생성(`halgen.rs`): 그 핀들에 `GPIO_AF13_DCMI`를 설정한다(전에는 핀 설정이 없어 실제 보드에서 데이터가 들어오지 않는 코드였다). 인터프리터(`hal.js`)가 그 `HAL_GPIO_Init`을 받아들인다.
- **시작 화면 창의 처음 크기**: E2E 시험이 생겼다(하네스 `launch({size:null})`).
- **남은 것**: F446RE의 CubeMX 코드 생성 확인(FW_F4 패키지의 사용 조건 동의는 사용자가 해야 한다). F446RE의 `.ioc`에 쓰는 `Dma.<요청>.<n>.Channel`은 CubeMX가 저장할 때 빼는 줄이다(스트림에서 채널을 정하므로 결과는 같다).

## 1.63.53 32비트 타이머의 음수 값 결함 수정, 시작 화면 창 1280×960

- **결함**(1.63.26에서 찾아 둔 것): F446의 32비트 타이머(TIM2·TIM5)에서 ARR·CNT·CCR에 최상위 비트가 선 값을 쓰면 음수로 계산됐다. ARR의 리셋 값이 0xFFFFFFFF라, 프로그램이 ARR을 건드리지 않거나 바이트·하프워드로만 써도 해당됐다. 주기 길이가 0 이하가 되어, 갱신 인터럽트처럼 예약이 필요한 설정에서 다음 갱신을 계산하는 일이 끝나지 않았다(에뮬레이터 실행이 멈춘다).
- **원인과 수정**(`emu/stm32/timer.rs`): JavaScript 모델의 `v & this.max`(32비트 타이머에서는 부호 있는 값)를 옮길 때 그대로 옮겼다. `masked`·`masked_word`가 이제 카운터 폭의 부호 없는 값을 준다. 16비트 타이머와, 최상위 비트가 서지 않은 값의 결과는 같다.
- **고치지 않은 것**(같은 파일에서 본 것): CNT에 ARR보다 큰 값을 쓰면 읽을 때 ARR+1이 나온다(주기 안으로 잘라 넣는 처리). 실제 칩은 쓴 값에서 계속 센다. 이번 결함과 다른 문제이고 요청 범위 밖이라 그대로 뒀다. → 1.63.54에서 고쳤다.
- **시작 화면 창**: 1280×800 → 1280×960(`main.cjs`의 `START_SIZE`, 사용자 지정).
- 1.63.26 항목의 "옮기며 본 기존 결함"은 이 버전에서 고쳐졌다.

## 1.63.52 기능 목록 73번: .ioc 내보내기를 STM32CubeMX가 받아들이는 형식으로

- **무엇이 문제였나**: 내보낸 .ioc는 지금까지 앱 자신의 가져오기로만 확인했다(1.63.8). 실제 CubeMX로 읽히면 USART·SPI·I2C·타이머·ADC·SYS가 버려졌다 — 예제 Pinout 112가지 가운데 그대로 남는 것이 없었다.
- **CubeMX가 보는 것**(`iocout.rs`가 이제 쓰는 것):
  - 핀의 **Mode** 줄이 핀을 주변장치에 묶는다(`PA2.Mode=Asynchronous`, `I2C`, `Full_Duplex_Master` …, `pin_mode`). 없으면 주변장치를 버린다.
  - **공유 신호**는 용도 줄이 있어야 한다: `SH.ADCx_IN0.0=ADC1_IN0,IN0`, `SH.S_TIM2_CH1_ETR.0=TIM2_CH1,PWM Generation1 CH1`, `SH.GPXTI13.0=GPIO_EXTI13`, `SH.COMP_DAC1_group.0=DAC_OUT1,DAC_OUT1`.
  - **가상 핀**(`VP_TIM2_VS_ClockSourceINT`, `VP_SYS_VS_Systick`, 워치독·RTC)은 `Mcu.PinN` 목록에 있어야 한다.
  - **핀 이름**은 CubeMX의 것이다(`cube_pin`: `PA0-WKUP`, `PC13-TAMPER-RTC`, `PD0-OSC_IN` …). 앱의 가져오기는 원래 이 이름을 읽는다.
  - **매개변수 목록**(`<IP>.IPParameters`, DMA 요청의 `RequestParameters`)에 이름이 있는 설정만 남는다. 내보내기 끝에서 쓴 매개변수 전부로 목록을 만든다.
- **클록**: 클록 트리가 없는 Pinout은 생성되는 main.c가 쓰는 계획(`halgen::clock_plan`·`clock_plan_f1`)과 같은 RCC 설정을 쓴다(`planned_tree`) — 전에는 비어 있어 CubeMX가 HSI 8 MHz로 잡았다. F1에서 PLL 입력이 HSI면 `RCC.PLLSourceVirtual`을 쓰지 않는다(CubeMX에 "HSI"라는 값이 없고, 모르는 값이면 발진기 설정 코드를 빼고 생성한다). HSE를 쓰는 트리는 발진기 핀을 `HSE-External-Clock-Source`로 쓴다: F1은 `PD0-OSC_IN`·`PD1-OSC_OUT` 둘, F4는 `PH0-OSC_IN` 하나(CubeMX가 직접 쓰는 방식을 그 스크립트로 확인했다). 이 핀들은 다시 가져오면 Reserved 핀으로 돌아온다(CubeMX 파일을 가져올 때와 같다).
- **그 밖**: `board=custom`(NUCLEO 이름을 쓰면 CubeMX가 보드 지원 코드를 덧붙인다), 엔코더 모드 타이머는 내부 클록 가상 핀을 쓰지 않는다.
- **확인하는 방법**: CubeMX에는 창 없이 도는 스크립트 모드가 있다 — `jre/bin/java -jar STM32CubeMX.exe -q <스크립트>`, 명령은 `config load <.ioc>`, `config saveas <.ioc>`, `project generate`, `load <MCU>`, `set mode <IP> <모드>`, `set pin <핀> <신호>`, `exit`. CubeMX가 직접 쓴 파일을 정답으로 삼을 수 있다. 이 모드에서도 경고 창은 뜰 수 있고(뜨면 클릭을 기다리며 멈춘다) 화면 없는 Java 옵션은 받지 않는다 — 시험은 출력이 멈추면 프로세스를 끝낸다. 스크립트의 경로에 `\t` 같은 것이 들어가지 않게 파일로 쓴다.
- **남은 차이**: 동기식 USART의 CLKPolarity·CLKPhase·CLKLastBit를 CubeMX가 버린다(원인 모름). 카메라 예제의 DCMI는 Pinout에 DCMI 신호가 없어 인식되지 않는다. F446RE는 CubeMX가 FW_F4 패키지를 받으려면 ST 라이선스 동의가 필요해 코드 생성은 확인하지 못했다(읽기와 다시 저장은 된다).

## 1.63.51 기능 목록 71·72번: 프로젝트 폴더에 .ioc와 CMake 프로젝트(CLion)

- **무엇이 바뀌나**: STM32 HAL 프로젝트의 폴더에 앱이 세 가지를 더 쓴다 — `<이름>.ioc`, `CMakeLists.txt`, `stm-simulator/` 폴더. CLion에서 그 폴더를 열면 CMake 프로젝트로 열리고 빌드된다. 소스는 앱과 같은 파일(`main.c` 등)이라, CLion에서 고치면 앱 창으로 돌아올 때 앱이 다시 읽는다(68번).
- **언제 쓰나**(`desktop/workspace.cjs`의 `writeIoc`·`writeCmake`): 프로젝트를 만들 때, 저장될 때마다(내용이 같으면 쓰지 않는다), 폴더를 열 때(이전 버전에서 만든 폴더도 이때 생긴다). 이 파일들은 앱이 다시 읽지 않는 출력이라 "밖에서 바뀐 파일" 확인 대상(`state.hashes`)이 아니고, 무엇을 썼는지는 `state.ioc`·`state.cmake`에 둔다.
- **.ioc**(71번, `iocout.rs`의 `export_ioc_for`): Pinout의 CubeMX 형식에 Project Manager 줄(ProjectName, ProjectFileName, TargetToolchain=STM32CubeIDE, UnderRoot, MainLocation=Core/Src, KeepUserCode)을 더한 것. 파일 이름은 `iocName`(영문·숫자·`_`·`.`·`-`만, 한글 이름은 `project`). 프로젝트 이름이 바뀌면 전의 파일을 지운다. 탐색기의 .ioc 보기도 같은 내용이다.
- **CMake**(72번, `buildenv.rs`의 `project_cmake` → `{cmake, files}`): 앱의 ARM 빌드(`native-build.cjs`의 `prepareBuild`)를 그대로 따른다 — HAL 모듈 목록(`hal_modules`), CPU 옵션과 정의(USE_HAL_DRIVER, 부품 이름, HSE_VALUE, Pinout 라벨), 링커 옵션(nano·nosys specs, `-u _printf_float`, gc-sections). 프로젝트에 같은 이름의 파일(`stm32f4xx_hal_conf.h`, `system_*.c`, `startup_*.s`, `.ld`, HAL 소스)이 있으면 SDK 것 대신 그것을 쓴다.
- **stm-simulator/**: 앱의 빌드가 프로젝트 소스에 덧붙이던 것 — `environment.c`(인터럽트 핸들러·시스템 호출·힙, `build_environment`의 글), 링커 스크립트, `main.h`(프로젝트에 없을 때), 소스가 포함하는데 프로젝트에 없는 주변장치별 `.c/.h`(`generated_sources`). HAL 설정 헤더가 없으면 CMake가 SDK의 틀을 빌드 폴더로 복사한다.
- **도구를 찾는 곳**: `%LOCALAPPDATA%/STM-Simulator-Tools`의 `STM32CubeF4`·`STM32CubeF1`과 `xpack-arm-none-eabi-gcc-*`. 다른 곳은 `-DSTM_SIMULATOR_TOOLS`, `-DSTM32_CUBE`, `-DCMAKE_C_COMPILER`로 준다. 도구가 없으면 CMake가 한국어 안내와 함께 멈춘다.
- **쓰지 않는 경우**: Renesas RA 프로젝트(둘 다), Pinout을 내보낼 수 없는 프로젝트(.ioc), 사용자가 직접 둔 `CMakeLists.txt`가 있는 폴더(첫 줄이 `# STM Simulator`가 아니면 CMake 쪽은 아무것도 쓰지 않는다).
- **CubeIDE는 아직**: 폴더를 CubeIDE 프로젝트로 바로 열려면 `.project`·`.cproject`와 `Core/Src` 구조가 필요하다. 사용자가 "CLion에서라도 열리면 된다"고 해 하지 않았다.
- 앱의 빌드와 다른 점: libgcc를 DWARF 4로 바꿔 링크하는 처리(STM Studio용)는 없다. 프로젝트가 `Drivers/…` 아래에 둔 헤더 폴더에 SDK의 헤더를 채워 넣는 처리도 없다.

## 1.63.50 Rust 이전(62번) 5단계 ③-17: RA6E1의 USBFS 모델과 그 PC

- **옮긴 것**: `src/emu/ra6e1/usbfs.js`의 장치 모델(SYSCFG·FIFO 포트·파이프 0~9·상태와 인터럽트 요청)과 PC 모델(버스 리셋, 정해진 순서의 열거, CDC 요청, 벌크 IN/OUT) → `rust/stm-core/src/emu/ra6e1/usbfs.rs`(종류 `KIND_RA_USBFS` 45). 화면과 동작은 그대로다.
- **껍데기**(`usbfs.js`): `UsbFs`는 `RaModel`(읽기·쓰기는 모델로, `peek`은 FIFO를 건드리지 않는 읽기), `pipes`(번호와 `anyValid`)·`inPacket`·`outPacket`·`dvsq`·`setLatched`·`busReset`은 시험이 쓰는 그대로 남겼다. `UsbHost`의 `state`·`queue`·`endpoints`는 모델에서 읽고, `output`(PC의 터미널)과 `events`(PC의 기록)는 전처럼 JavaScript 배열이다 — 세션과 인터프리터가 배열 자체를 넘겨받아 쓰기 때문이다.
- **칩에 묻는 것**(`_face`): 0 모듈 정지 상태(MSTPCRB 11번), 1 인터럽트 요청(USBFS_INT), 2·3 PC 기록의 한 줄, 4·5 터미널의 한 바이트와 패킷 끝(4096바이트만 남김).
- **PC의 시간 걸리는 단계**: JavaScript에서는 `soc.after(us, 클로저)`였고 PC가 다시 시작했으면(세대가 바뀌면) 버렸다. Rust에서는 모델의 시간 이벤트다: 번호의 아래 3비트가 하는 일(버스 리셋·열거 시작·다음 단계·포기 시한·전송 시도), 나머지 비트가 세대(포기 시한은 그 제어 전송의 번호). 예약하는 순서는 전과 같다.
- **쓰는 곳 둘**: 에뮬레이터의 칩(`soc.usbfs`)과 인터프리터(`fsp-usb.js`가 같은 모델을 자기 시계·인터럽트 대기열로 쓴다). 둘 다 손대지 않았다.
- **상태를 두는 방식**: 이 모델은 상태 전체를 `RefCell` 하나에 둔다(다른 RA 모델은 `Cell` 여럿). 모델이 칩에 묻는 동안 그 답이 모델로 다시 들어오지 않는다는 전제다(지금의 두 사용처에서 그렇다). 인터럽트 요청을 받는 쪽이 그 자리에서 USB 레지스터를 읽도록 바꾸면 이 전제가 깨진다.
- **5단계에 남은 것**: RA6E1의 저전력(`lpm.js`)·버스(`bus.js`)·칩(`soc.js`). 셋은 장치 하나가 아니라 칩 전체를 엮는 코드라 함께 옮긴다. 그 뒤가 계열별 칩과 `machine`의 실행 루프다.

## 1.63.49 기능 목록 70번: 시작 화면·새 프로젝트 화면을 시안대로, 시작 화면 창은 작게 + RA 프로젝트에서의 HAL 예제 수정

- **시작 화면**(`project-folder-ui.js`, `ide.css`): 왼쪽(`.start-main`)에 최근 프로젝트(개수 `#start-count`, 예전 초안 카드, 빈 안내), 오른쪽 옆 칸(`.start-side`)에 제목·설명·버튼 셋·오류 줄. 목록 줄 앞의 머리글자 네모는 스타일 시트가 `data-initial`로 그린다(줄의 글자에 들어가지 않는다). 좁은 창(760px 이하)에서는 위아래로 쌓인다.
- **새 프로젝트 화면**(`ide-ui.js`): `#project-dialog`는 그대로 `<dialog>`이고 창 전체를 채운다(`.project-page`). 왼쪽 보드 카드(`#new-project-boards`), 가운데 이름·상위 폴더·만들어질 위치·템플릿 카드(`#new-project-templates`), 오른쪽 만들어질 폴더(`#new-project-tree`), 아래 요약(`#new-project-summary`)과 취소·프로젝트 생성.
- **카드와 선택 칸**: 보드·템플릿의 값은 전처럼 `#new-project-board`·`#new-project-template`(select)에 있고, 이 둘은 화면에서만 감춘다(`.pick-native`: 1px, 탭 순서 밖, aria-hidden). `drawCards()`가 그 옵션(숨기지 않은 것)으로 카드를 그리고, 카드를 누르면 select의 값을 바꾼 뒤 다시 그린다. 보드에 따라 템플릿이 달라지는 규칙(`filterTemplates`)은 손대지 않았다. 카드 묶음은 라디오 묶음이다: 고른 카드만 탭 순서에 있고 화살표 키로 옮긴다.
- **시안과 다른 곳**: 템플릿 카드는 이름만 있다(설명 문구는 데이터가 없다). 보드 순서와 사양 줄은 보드 표(`boards.rs`의 순서와 description) 그대로다. 만들어질 폴더에는 늘 생기는 파일 셋과 "템플릿의 보조 소스" 한 줄을 적는다(main.h 등은 템플릿마다 다르다). 가짜 제목 표시줄은 넣지 않았다(운영체제 창의 것이 있다).
- **창 크기**(`main.cjs`): 시작 화면이 켜지는 실행은 창을 1280×800(`START_SIZE`)으로 만든다. 시작 화면이 닫히면(프로젝트를 만들거나 엶) 화면 쪽이 `window:start-screen`(false)을 보내고, 창은 가운데를 유지한 채 1540×1020(`WORK_SIZE`)이 된다. 시작 화면이 프로젝트 위에 다시 뜨는 경우에는 그때의 창 크기를 적어 두었다가 돌려준다. 최대화·전체 화면이면 건드리지 않는다. 시험 프로필(시작 화면 꺼짐)의 창은 전과 같은 1540×1020이다.
- **고친 결함**(`hal-examples.js`): HAL 예제의 배선·배치는 편집 중인 보드의 핀 표(`pins.js`의 `PINS`)를 읽는다. RA 프로젝트가 열려 있으면 그 표가 FPB-RA6E1의 것이라 ① 템플릿 목록을 만들다 오류가 나 새 프로젝트 창이 열리지 않았고(RA 프로젝트로 앱을 다시 켠 직후 — 그 전에 목록이 한 번 만들어졌으면 드러나지 않았다), ② STM32 예제로 만든 프로젝트에서 보드로 가는 선이 빠졌다. `halExample`·`applyHalExample`이 그동안만 NUCLEO 표로 바꾼다. STM32 프로젝트에서의 결과는 그대로다.
- 화면과 Electron 창 코드라 Rust로 옮길 것이 없다(메인 프로세스는 59번에서 옮긴다).

## 1.63.48 기능 목록 69번: 회로 파일 가져오기 — 여러 개 한 번에, 마지막으로 가져온 폴더에서

- **무엇이 바뀌나(사용자가 보는 것)**: 시작 화면의 **회로 파일(.stm32lab)에서 가져오기**가 파일을 여러 개 받는다(한 번에 50개까지). 파일마다 프로젝트 폴더가 하나씩 생기고 모두 최근 목록에 오르며, 마지막으로 만든 것이 열린다. 파일 창은 마지막으로 회로 파일을 가져온 폴더에서 열린다.
- **왜**: 예전 버전 사용자의 회로 파일은 "회로 저장" 창에서 각자 고른 곳에 있다(앱이 정한 폴더가 없었다). 그래서 고정 폴더가 아니라 "마지막으로 쓴 폴더"가 그 파일들이 있는 곳일 가능성이 높다.
- **창이 열리는 곳**: `desktop/projects.cjs`의 `importFolder()` — `projects.json`의 `importDir`(마지막으로 가져온 파일의 폴더)이 아직 있으면 그 폴더. 없으면 창에 폴더를 주지 않는다: Windows가 이 앱이 파일 창에서 마지막으로 쓴 폴더를 열고, 그것도 없으면 문서 폴더다. 앱 안의 "회로 불러오기"도 같은 폴더에서 열리고 같은 값을 기억한다(하나만 고르는 것은 그대로).
- **메인 프로세스**: `main.cjs`의 `pickCircuitFiles(many)`·`readCircuitFile`, IPC `project:open-many`(→ `[{name, text}]`, 읽지 못한 파일은 `{name, error}`), preload의 `openMany`.
- **화면**: `project-folder-ui.js`의 `adoptFiles(files)` — 파일마다 `circuitData`(지원하지 않는 보드를 빼고 검사, `app-files.js`)를 거친 뒤 폴더를 만든다. 프로젝트가 아닌 파일은 폴더를 만들기 전에 걸러진다. 폴더 이름은 `make(data, file)`가 회로 이름 → 파일 이름(`fileStem`) → 비어 있는 첫 `projectN` 순서로 고른다(끌어다 놓기·예전 초안은 파일 이름이 없으니 전과 같다).
- **실패한 파일**: 이름과 이유를 알린다 — 하나라도 가져왔으면 출력 창에, 하나도 못 가져왔으면 시작 화면에(시작 화면에 남는다).
- 새 로직은 Electron 메인 프로세스(파일 창·파일 시스템)와 화면이라 Rust로 옮길 것이 없다.

## 1.63.47 (1.63.46의 내용을 게시): 보드 간 CAN 툴체인 시험 수정

- 1.63.46은 CI의 toolchain 6/7에서 실패해 게시되지 않았다. 앱의 문제가 아니라 시험의 문제다: `tests/toolchain/board-links.test.mjs`의 CAN 시험이 응답 횟수를 고정했는데, 보드가 CAN을 시작하는 시점은 컴파일러가 만든 코드에 따라 다르다(CI의 ARM GCC와 이 PC의 15.2.1이 다르다). 시험을 "F103의 첫 응답부터는 101·102가 번갈아 나온다"로 바꾸고 실행 시간을 4초로 늘렸다. 앱 코드는 1.63.46과 같다.

## 1.63.46 기능 목록 68번: 프로젝트를 폴더로 — 시작 화면, 기본 폴더, 폴더 자동 저장

(게시는 1.63.47로 됐다.)

- **무엇이 바뀌나(사용자가 보는 것)**: 앱을 켜면 **시작 화면**이 먼저 나온다 — 최근에 연 프로젝트(이름, 보드, 언제, 경로)와 **프로젝트 만들기 / 프로젝트 열기**. 프로젝트는 언제나 폴더에 있고, 고친 내용은 저장을 누르지 않아도 1초 뒤 그 폴더의 파일(`project.stm32lab`, `main.c`, 추가한 소스)에 쓰인다. 폴더 없이 쓰던 방식은 없앴다.
- **기본 위치**: `<사용자 홈>/STMSimulatorProjects`(IntelliJ의 IdeaProjects처럼). 새 프로젝트 창은 이 폴더와 비어 있는 첫 이름(`project1`, `project2` …)으로 열리고 만들어질 전체 경로를 보여 준다. 다른 폴더를 고르면 그 폴더를 기억해 다음부터 기본으로 쓴다. 없는 상위 폴더는 만든다.
- **메인 프로세스**: `desktop/projects.cjs`(`Projects`: 기본·기억한 상위 폴더, 빈 이름, 최근 목록 `<userData>/projects.json` — 최신 순 30개, 폴더가 아직 프로젝트인지), `desktop/workspace.cjs`의 `checkWorkspace`(앱이 읽거나 쓴 뒤 밖에서 바뀐 파일 이름)·`forceWorkspace`(앱의 내용으로 덮어쓰기). IPC: `workspace:defaults / recent / forget / open-recent / check / reload / overwrite`, `workspace:create`의 `parent`. 경로로 여는 것은 최근 목록에 있는 폴더만, 만들 수 있는 곳은 기본·기억한 폴더나 방금 고른 폴더만이다.
- **화면**: `src/project-folder-ui.js`(시작 화면, 밖에서 바뀐 파일 처리, 폴더 없는 내용을 프로젝트로 만들기), `app-core.js`의 `scheduleFolderSave`·`saveFolderNow`(마지막 변경 1초 뒤, 한 번에 하나, 창을 떠날 때·실행 시작·종료 때도), `ide-ui.js`의 새 프로젝트 창. 상태 표시는 "폴더에 저장됨 / 저장 중… / 폴더 저장 실패".
- **밖에서 고친 파일**: 창이 다시 앞으로 오면 폴더를 확인한다. 앱에 쓰지 않은 변경이 없으면 바뀐 파일을 다시 읽고 출력에 알린다. 양쪽이 다 바뀌었으면 묻는다 — "폴더의 내용 불러오기 / 내 내용으로 덮어쓰기". 실행 중에는 확인하지 않는다(정지 뒤 다음에 창이 올 때). 다시 읽으면 실행 취소 기록은 비워진다.
- **그대로인 것과 달라진 것**: 예제 적용·보드 바꾸기는 같은 폴더 안에서 내용을 바꾼다(Ctrl+Z 가능, 폴더의 파일도 따라 바뀐다). 회로 파일(`.stm32lab`)을 열거나 끌어다 놓으면 그 내용으로 새 프로젝트 폴더를 만든다. "저장"(Ctrl+S)은 전처럼 바로 폴더에 쓰고(저장할 때 정렬 설정도 이때만), 회로 파일 하나로 내보내는 길은 폴더가 없을 때의 저장이었으므로 지금은 폴더의 `project.stm32lab`이 그 파일이다.
- **예전 버전의 작업**: 폴더 없이 앱 안에만 있던 초안은 이 버전을 처음 켤 때 따로 보관하고(`stm32lab.legacyDraft.v1`), 시작 화면에 "이전 버전에서 작업하던 회로 — 프로젝트로 저장 / 지우기"로 내놓는다. 저장하거나 지울 때까지 남는다.
- **시험 환경**: 시작 화면은 시험 프로필(`CIRCUIT_LAB_TEST_PROFILE`)과 스모크 실행에서 꺼져 있고 `STM_SIMULATOR_WELCOME=1`로 켠다 — 기존 화면 시험은 폴더 없는 내부 경로로 그대로 돈다. `STM_SIMULATOR_PROJECTS_DIR`는 시험용 기본 폴더다.
- 새 로직은 Electron 메인 프로세스(파일 시스템)와 화면이라 Rust로 옮길 것이 없다.

## 1.63.45 기능 목록 67번: 의존성과 CI 도구를 최신으로(보안)

- 앱에 들어가는 것: Electron 45.4.1 → 45.6.1, DOMPurify 3.4.18 → 3.5.1(3.5.0이 SAFE_FOR_TEMPLATES·IN_PLACE 우회 수정을 담은 보안 릴리스), Monaco Editor 0.57.0 → 0.58.0.
- 개발 도구: ESLint 10.15.0 → 10.16.0, globals 17.14.0 → 17.15.0, Playwright 1.65.1 → 1.65.2.
- 고정값(`package.json`의 `overrides`): global-agent 4.1.3 → 4.1.8, @electron/asar 4.3.1 → 4.3.4와 그 glob 14.0.3 → 14.0.8, minimatch 11.0.3 → 11.0.11, **tar 8.1.5 추가**(electron-builder가 끌어오는 tar 7.x의 높음 등급 권고), `npm audit fix`로 cross-spawn 7.1.2(치명 등급 권고).
- `npm audit`: 앱에 들어가는 의존성 0건. 개발 의존성에는 보통 등급 1종이 남는다 — electron-builder → electron-winstaller → temp → rimraf 2가 쓰는 glob 7.2.3. rimraf 2는 새 glob과 맞지 않아 덮어쓸 수 없고, 이 경로(Squirrel 설치 파일)는 이 프로젝트의 빌드(포터블 EXE·ZIP)가 쓰지 않는다. electron-builder가 올리면 사라진다.
- GitHub Actions(커밋 해시 고정): checkout v6 → v7.0.1, setup-node v6 → v7.2.0, upload-artifact v7 → v7.0.2. cache v6.1.0은 최신이다. (11월의 Dependabot PR 1~3은 이력을 다시 쓸 때 닫혀, Dependabot이 같은 버전을 다시 올리지 않고 있었다.)
- Dependabot PR 9(dompurify·electron·eslint·monaco)는 병합하지 않고 같은 변경(과 그 뒤에 나온 더 새 버전)을 직접 커밋했다 — 공개 이력을 moonsyu 커밋으로 유지하는 방식(PR 4·7 때와 같음).
- 화면과 동작은 바뀌지 않았다.

## 1.63.44 기능 목록 66번: 한 회로의 STM32 보드끼리 CAN 통신

- 한 회로에 놓은 STM32 보드들(주 보드와 "다른 보드", 4개까지 — `stm32-boards.js`)이 CAN으로 통신한다. 실행 한 번에 모든 보드가 시작하는 기존 구조에 CAN 버스를 이었다(UART·I²C·SPI는 전부터 됨).
- **규칙**: 보드마다 자기 CAN 핀에 트랜시버를 달고(CAN-TX ← TX 핀, CAN-RX → RX 핀, 전원), 트랜시버들의 CANH끼리·CANL끼리 이으면 한 버스다. 한 보드가 보낸 프레임은 그 버스의 다른 보드 컨트롤러(실행 중인 것)가 받고 ACK한다. 버스 선이나 상대 트랜시버의 전원이 빠지면 서로 못 듣는다(각 버스의 가상 노드는 여전히 ACK한다).
- **구조**: 보드마다 자기 세션과 자기 `CanBus`(`can-bus.js`, 공유 회로를 그 보드의 이름으로 본 것)가 있다. `stm32-boards.js`의 `linkCanBoards`가 실행을 시작할 때 서로를 상대(`peers`)로 잇는다 — 상대마다 `{wires, controllers()}`. `CanBus.deliver`가 같은 버스의 상대 컨트롤러에 프레임을 넣고, `spread`가 가상 노드의 프레임을 넣는다. 해석기(`hal-can.js`)와 에뮬레이터(`firmware-session.js`)가 같은 길을 쓴다. 가상 노드의 줄은 주 보드의 목록 하나에 모인다. 보드의 RESET은 그 보드만 다시 잇는다.
- **예제**: 예제 목록의 "STM32·STM32 CAN 통신"(보드 간 통신) — NUCLEO-F446RE(주 보드)와 NUCLEO-F103RB, 각자 CAN1의 PA12(TX)·PA11(RX), 500 kbit/s(F446: Prescaler 2, F103: Prescaler 1). F446이 0.5초마다 0x101로 명령을 보내면 F103이 LD2를 바꾸고 0x102로 답한다.
- 시간: 보드들은 같은 시간축을 한 걸음씩 차례로 달린다. 프레임은 보낸 보드의 시각에 상대의 FIFO에 들어가므로, 상대가 그것을 보는 때는 한 걸음(기본 1 ms) 안에서 어긋날 수 있다.

## 1.63.43 기능 목록 65번: STM32 보드의 CAN — Pinout 주변장치, 단일 보드 CAN 통신, 예제

- **무엇이 되나**: NUCLEO-F446RE(CAN1·CAN2)와 NUCLEO-F103RB(CAN1)에서 CAN을 Pinout으로 설정해 코드를 만들고, 내장 해석기와 에뮬레이터(빌드한 펌웨어) 둘 다에서 루프백, 가상 노드와의 통신, CAN1 ⇄ CAN2 통신을 실행한다. 보드 두 개를 잇는 CAN은 아직 없다.
- **설정(Pinout)**: 주변장치 목록의 CAN1 / CAN2 카드 — RX·TX 핀, Operating Mode(Normal / Loopback / Silent / Loopback combined with Silent), Prescaler, Bit Segment 1·2, SJW. 카드에 비트 속도(PCLK1 ÷ (Prescaler × (1 + BS1 + BS2)))와 샘플 위치가 나온다. 1 Mbit/s를 넘거나 SJW가 BS2보다 크면 오류다. 켜면 빈 핀 묶음을 잡는다(F446: PA11/PA12 → PB8/PB9, CAN2: PB12/PB13 → PB5/PB6, F103: PA11/PA12 또는 리맵 PB8/PB9 — 둘이 함께 옮겨진다).
  - Rust `canconfig.rs`(검증·비트 속도·문제 목록·MX_CANx_Init 본문·.ioc 키·인터럽트 줄), `mcu.rs`(핀 경로·IRQ), `halgen.rs`·`csedit.rs`(핸들·초기화·IRQ 핸들러·`HAL_CAN_RxFifo0MsgPendingCallback`), `pfiles.rs`(can.c / can.h), `ioc.rs`·`iocout.rs`. 화면은 `can-config.js`·`can-ui.js`.
  - 이름: 두 보드 모두 `hcan1` / `MX_CAN1_Init`(F446의 CAN2는 `hcan2`). CubeMX의 F103 코드는 `hcan` / `MX_CAN_Init`인데, 예제 하나가 두 보드에서 쓰이도록 하나로 했다. `.ioc`만 F103에서 CubeMX의 이름(IP `CAN`, 신호 `CAN_RX` / `CAN_TX`)을 쓴다. F103의 인터럽트는 `USB_HP_CAN1_TX_IRQn`·`USB_LP_CAN1_RX0_IRQn`·`CAN1_RX1_IRQn`·`CAN1_SCE_IRQn`.
  - 전에는 `.ioc`의 CAN 핀이 "실행 모델 미지원"으로 Reserved가 됐다. 이제 CAN1 / CAN2의 핀으로 들어온다.
- **버스(`can-bus.js`, 두 실행 방식 공용)**: 컨트롤러는 전원이 들어간 CAN 트랜시버 부품(SN65HVD230 보드)의 CAN-TX(3번)가 TX 핀에, CAN-RX(4번)가 RX 핀에 연결돼 있을 때 버스에 있다. 두 트랜시버의 CANH(5번)끼리, CANL(6번)끼리 이어져 있으면 두 컨트롤러가 서로 듣는다. 트랜시버가 만든 버스에는 **가상 노드**가 있다 — 시리얼 모니터의 대상 "CAN 가상 노드": ACK를 주고, 들은 프레임을 한 줄씩 보여 주고(`123 [2] AB CD`), 적은 줄(`123 AB CD`, 확장 ID는 4자리 이상, 리모트는 `123 R 2`)을 버스에 올린다(RA6E1의 가상 노드와 같은 형식). 트랜시버가 없으면 Normal 모드의 프레임은 ACK 오류로 끝난다. Loopback은 트랜시버 없이 된다. 종단 저항은 따지지 않는다.
- **내장 해석기(`hal-can.js`)**: 에뮬레이터의 bxCAN 모델(Rust `emu/stm32/can.rs`)을 그대로 쓰고, HAL 드라이버의 순서대로 레지스터를 다룬다 — `HAL_CAN_Init`·`DeInit`·`Start`·`Stop`·`ConfigFilter`(16/32비트, 마스크/목록, FIFO 0·1, CAN2는 뱅크 14~27)·`AddTxMessage`·`AbortTxRequest`·`GetTxMailboxesFreeLevel`·`IsTxMessagePending`·`GetRxMessage`·`GetRxFifoFillLevel`·`ActivateNotification`·`DeactivateNotification`·`IRQHandler`(TX 완료·중단, FIFO 대기·가득·넘침, 오류 콜백)·`GetState`·`GetError`·`ResetError`·`RequestSleep`·`WakeUp`. 인터럽트는 레벨로 다룬다(걸려 있는 동안 NVIC 줄이 켜져 있으면 다시 들어간다). NVIC 줄이 꺼져 있으면 한 번 알려 준다.
  - Reserved 핀에 손으로 초기화하던 예전 CAN 예제(저장된 프로젝트)는 예전 경로(`catalog-peripherals.js`)로 그대로 실행된다.
- **에뮬레이터**: 칩(`soc.js`)이 세션에 `canLink`(CAN1·CAN2가 한 버스인가)와 `canNode`(프레임을 가상 노드에 알림, ACK 여부)를 묻고, `firmware-session.js`가 회로 배선으로 답한다. 훅이 없는 시험 환경에서는 전과 같다.
- **예제**: "HAL · CAN 루프백 (부품 없이 송수신)", "HAL · CAN 통신 (트랜시버 + 가상 노드)", "HAL · CAN1 ⇄ CAN2 통신 (트랜시버 2개)"(F446 전용). 부품 예제 "SN65HVD230 CAN 보드"도 Pinout CAN1 방식으로 바꿨다. 모두 500 kbit/s(16 MHz: Prescaler 2 · BS1 13 · BS2 2, F103의 8 MHz: Prescaler 1).
- WebAssembly 크기: 약 3.15 MB.

## 1.63.42 기능 목록 64번(3차): "반영" 버튼의 모양과 자리

- "반영" 버튼은 "설정으로 HAL 코드 생성"과 같은 클래스(`run-button`)를 써서 같은 색이고, 표 아래 줄의 **오른쪽 끝**에 있다. 버튼 옆의 안내 문구는 없앴다(`clock-ui.js`, `style.css`의 `.clock-solve`). 로직은 그대로다.

## 1.63.41 기능 목록 64번(2차): 적은 클록 값을 적는 즉시 판단, 코드 지도

- **적는 즉시 판단**: Clock 탭의 원하는 값 칸에 값을 적을 때마다(`oninput`) 그 값들을 만들 수 있는지 본다. 만들 수 있으면 아무 표시도 없다. 만들 수 없는 값의 칸은 **빨간 글씨에 취소선**(`clock-target-bad`)이 되고, **표 바로 아래**(`#clock-target-reasons`)에 값마다 한 줄씩 사유와 가까운 값이 나온다 — 예: "SYSCLK 73 MHz: 최대 72 MHz를 넘습니다. 가까운 값: 72 MHz."
  - 로직: Rust `clock.rs`의 `solve`가 `missed`(`[{name, wanted, nearest, text}]`)를 함께 돌려준다. 사유 넷: ① 한계를 넘음 ② F446 PLL의 최저(24 MHz) 미만 ③ 그 값이 나오는 원본·PLL·분주 조합이 없음 ④ 혼자는 되지만 함께 적은 다른 값과 같이는 안 됨(그 값만으로 다시 풀어 ③과 구분한다).
  - 화면: `clock-ui.js`의 `judge(root, config)`가 칸을 읽어 표시와 사유를 쓰고, "반영"(`solve`)이 같은 함수를 쓴다. 만들 수 없는 값이 있으면 "반영"은 바꾸지 않고 표 아래를 보라고 안내한다(가까운 값은 표 아래에 나오므로 예전의 "가장 가까운 값" 문구는 없앴다). 숫자가 아닌 값도 같은 표시를 받는다.
- **코드 지도**: `docs/CODEMAP.md`(영역별 하는 일·파일·시험·커밋 번호)와 `docs/CODEMAP-HISTORY.md`(버전 순 커밋). `node scripts/build-codemap.mjs`가 git 이력과 스크립트의 `AREAS`에서 만든다. 규칙은 AGENTS.md.
- WebAssembly 크기: 약 3.12 MB.

## 1.63.40 기능 목록 64번: Clock 탭에서 원하는 클록 값으로 설정 맞추기 (+ 62번 5단계 ③-16 RA6E1 CAN)

- **기능(64번)**: Pinout & Configuration의 Clock 탭, 주파수 표의 줄마다 **원하는 값(MHz)** 칸이 있고 표 아래에 **반영** 버튼이 있다. 값을 적은 줄(PLLCLK·SYSCLK·HCLK·PCLK1·APB1 타이머·PCLK2·APB2 타이머·ADC)이 그 값이 되도록 원본·PLL·분주 설정을 찾아 바꾼다.
  - 로직: Rust `clock.rs`의 `solve`(호출 `clock_solve`, JavaScript `clock-tree.js`의 `solveClockTree`). 시스템 클록 원본(HSI·HSE·PLL)과 PLL 설정(F103: 소스·Prediv·PLLMul, F446: 소스·M·N·P — 한계 안의 것 모두), 분주 넷을 모두 살펴 **정확히 맞고 지금 설정에서 가장 적게 바뀌는** 트리를 고른다.
  - 규칙: ① 적지 않은 줄은 되도록 그대로. 바꿔야 하면 아래쪽 분주(APB·ADC)부터, AHB는 나중. ② CubeMX 한계를 넘는 트리는 고르지 않는다(ADC 한계는 ADC1을 쓰거나 ADC를 적었을 때 반드시, 아니면 되도록). ③ PLLCLK만 적으면 시스템 클록이 PLL이 된다. PLLCLK와 SYSCLK를 다르게 적으면 발진기가 시스템 클록이고 PLL만 맞춘다. ④ 맞는 트리가 없으면 바꾸지 않고 가장 가까운 값을 알려 준다(0.5 kHz 안이면 맞은 것). ⑤ F446의 PLLQ는 건드리지 않는다.
  - 화면: `clock-ui.js`. 칸은 글자 칸이다 — 대화상자 적용(`pinout-ui.js`의 `commit`)이 숫자 칸마다 숫자를 요구하는데 이 칸은 평소 비어 있다. PLLCLK 줄은 시스템 클록이 PLL이 아니어도 보인다. 반영한 뒤 무엇을 바꿨는지 한 줄로 알려 준다("반영했습니다: PLL Source HSE, PLLMul ×9, …").
- **62번 5단계 ③-16**: RA6E1의 CAN 모델(가상 CAN 노드 포함)을 Rust `emu/ra6e1/can.rs`로 옮겼다. 껍데기 `Can`과 `CanNode`: 노드가 보인 줄(`output`)과 줄 해석·표시는 JavaScript, 기다리는 프레임과 중재·수신은 모델. 껍데기 바탕에 시간을 흘리지 않는 읽기(`_read`)가 생겼다(디버거의 `peek`).
- **RA6E1에서 아직 JavaScript인 모델**: `usbfs.js`, `lpm.js`, `bus.js`, 칩(`soc.js`의 System·Ports·Icu 포함).
- WebAssembly 크기: 약 3.11 MB(변화 약 25 KB).

## 1.63.39 기능 목록 62번: Rust 마이그레이션 5단계 ③-15 — RA6E1의 RIIC, 플래시 시퀀서 (+ 1.63.38의 시험 수정)

- **1.63.38은 게시되지 않았다**: CI의 RA 기록 시험 4건이 실패했다(아래 "시험 기록과 시간대"). 이 버전이 1.63.38의 내용(DMAC·RTC·SCI·RSPI)까지 함께 게시한다.
- **옮긴 것**(JavaScript 파일 → Rust `emu/ra6e1/`):
  - `iic.js` → `iic.rs`: 마스터(조건·주소·데이터·ACK, 더미 읽기로 시작하는 수신)와 슬레이브(다른 보드 마스터의 버스 사건을 줄 세워 프로그램이 앞의 것을 처리하면 하나씩 반영, SCL 붙듦과 시간 초과). 껍데기: 버스의 장치(`device`, 세션의 I²C 어댑터)와 기록(`log`). 모델은 장치에 할 일을 번호로 청하고(잡기·재시작·STOP·주소·쓰기·읽기·NACK·놓기), 기록 한 줄을 종류와 값으로 넘긴다.
  - `flash.js` → `faci.rs`: FENTRYR, 명령 영역의 순서(프로그램 0xE8·지우기 0x20·블랭크 체크 0x71·강제 정지 0xB3·상태 지우기 0x50), 명령 시간과 FRDY, 명령 잠금, 이벤트. 껍데기: 데이터 플래시 저장소(`RaDataFlash`, 세션·화면과 같이 쓴다)와 안내 문구(모델이 번호로 넘긴다), 데이터 플래시 읽기·대입·범위 밖 접근 안내(`dataRead`·`assigned`·`outside`와 한 번만 말하는 표시 `blankNoted` 등). 데이터 플래시의 위치·크기·단위·명령 시간은 껍데기가 `ra-data-flash.js`의 값으로 알려 준다.
- **인터프리터도 쓰는 모델**: `fsp-flash.js`가 FACI 모델을 가짜 칩으로 만들어 레지스터와 명령 영역으로 다룬다.
- **시험 기록과 시간대**: RTC는 전원 켤 때 PC의 **지역** 시각으로 시작한다. 기록에 시작 시각을 UTC 시각으로 적어 두면 시간대마다 달력이 달라진다. 기록은 지역 날짜·시각(`options.hostLocal`: 년·월·일·시·분·초)으로 적고, 재현 도구가 그 PC의 시간대로 `hostTime`을 만든다.
- **RA6E1에서 아직 JavaScript인 모델**: `can.js`, `usbfs.js`, `lpm.js`, `bus.js`, 칩(`soc.js`의 System·Ports·Icu 포함).
- WebAssembly 크기: 약 3.09 MB(변화 약 15 KB).

## 1.63.38 기능 목록 62번: Rust 마이그레이션 5단계 ③-14 — RA6E1의 DMAC, RTC, SCI, RSPI

- **옮긴 것**(JavaScript 파일 → Rust `emu/ra6e1/`):
  - `dmac.js` → `dmac.rs`: 8채널. 일반·반복·블록 전송, 주소 모드(고정·오프셋·증가·감소), 반복 영역 되돌리기, 끝·반복 끝 인터럽트, 소프트웨어 시작(CLRS), DELSR 이벤트. 모델이 버스를 직접 읽고 쓴다. 채널의 바이트는 모델의 메모리.
  - `rtc.js` → `rtc.rs`: 필드로 둔 달력과 START 뒤 센 초, 2000~2099년 반복 달력, 알람, 1 Hz 작업과 주기 인터럽트. 날짜 계산은 Rust가 `Date.UTC`와 같은 넘침 규칙으로 한다(31일 2월 → 3월 3일). 전원 켤 때의 시각은 껍데기가 PC 시계·시간대로 읽어 달력 초로 넘긴다(`rtcPowerOn`·`rtcSeconds`는 JavaScript에 남음).
  - `sci.js` → `sci.rs`: UART 프레임 형식·보드레이트, 송수신 플래그와 TXI·TEI·RXI·ERI, 간이 SPI. 껍데기: TXD 핀 신호선에 프레임 그리기, RXD 선을 읽는 수신기(`UartReceiver`), SPI 부품과의 교환, `spiLog`.
  - `spi.js` → `spi.rs`: RSPI 마스터. 버퍼·시프트 레지스터, SPTEF·SPRF·OVRF·CENDF·IDLNF, RSPCK 자동 정지로 붙든 프레임, SSL0. 껍데기: 프레임 교환(`exchangeFrame`)과 파형(`spiWave`), `log`.
- **껍데기를 거치는 길 하나**: RSPI 모델은 SSL0을 바꿀 때 껍데기의 `selectSlave`를 부르고, 그 메서드가 모델의 값을 바꾼다 — 펌웨어 시험이 그 메서드를 바꿔 끼워 SSL0 변화를 보기 때문이다.
- **인터프리터도 쓰는 모델**: `fsp-interp.js`가 RTC 모델을 가짜 칩으로 만들어 쓰고 `matched`를 써넣는다(껍데기에 설정자가 있다).
- **달라진 것**: 옛 DMAC는 채널 블록 끝을 넘는 접근(예: 0x3E에서 4바이트)에서 RangeError로 멈췄다. 지금은 블록 밖 바이트를 0으로 읽고 쓰기는 버린다.
- **RA6E1에서 아직 JavaScript인 모델**: `iic.js`, `flash.js`, `can.js`, `usbfs.js`, `lpm.js`, `bus.js`, 칩(`soc.js`의 System·Ports·Icu 포함).
- WebAssembly 크기: 약 3.07 MB(변화 약 17 KB).

## 1.63.37 기능 목록 62번: Rust 마이그레이션 5단계 ③-13 — RA6E1의 ELC, AGT, 워치독, GPT, ADC12, DTC

- **RA6E1 모델의 자리**: Rust `emu/ra6e1/`. 주변장치 틀(`periph.rs`의 `Model`)을 그대로 쓰되, RA의 레지스터는 바이트·하프워드가 홀수 자리에 있어서 접근의 **오프셋과 크기를 그대로** 모델에 넘긴다(`read_reg(off, size, _)`, `write_reg(off, value, _, size)`).
- **껍데기 바탕**: `src/emu/ra6e1/rust.js`의 `RaModel`(`read`·`peek`·`write`·`reset`·`call`). 시간과 예약은 STM32 모델과 같은 길(`emu.soc`의 after·atUs·cancel·nowUs, 버스 읽기·쓰기)로, RA 칩에만 있는 것(이벤트 올리기 `raiseEvent`, 듣는 쪽 `listens`, 클록, NMI 등)은 모델마다의 `_face`로 답한다. 다른 껍데기 바탕이 모델 호출을 감쌀 수 있게 `stm32f446/rust.js`가 `within()`을 내보낸다.
- **옮긴 것**(JavaScript 파일 → Rust):
  - `elc.js` → `elc.rs`: ELCR, 소프트웨어 이벤트(ELSEGR의 세 번 쓰기), ELSRn 링크와 ADC0으로의 전달.
  - `agt.js` → `agt.rs`: 타이머 모드의 내림 카운터, 카운트 소스·분주, 언더플로 예약과 TUNDF. 블록의 16바이트는 모델의 메모리이고 껍데기의 `b`가 그 창이다(저전력 모델이 읽는다).
  - `wdt.js` → `wdt.rs`: WDT·IWDT. 새로 고침 순서, 레지스터 시작/OFS0 자동 시작, 허용 창, 리셋 또는 NMI, 멈춤·다시 세기. 리셋 사유 문구는 껍데기가 만든다(모델이 남은 카운트와 창을 넘긴다).
  - `gpt.js` → `gpt.rs`: 올림 카운터, 주기 끝 예약 조건, 버퍼 전송, GTSTR·GTSTP·GTCLR, 출력. 출력은 모델이 종류(없음·레벨·토글 PWM·PWM)와 듀티·주파수를 주고 껍데기가 회로용 객체로 만든다. 레지스터는 모델의 메모리(`r`).
  - `adc.js` → `adc.rs`: 단일·연속 스캔, 분해능·정렬, ELC 트리거. 핀의 전압은 껍데기가 `soc.analogIn`으로 답한다.
  - `dtc.js` → `dtc.rs`: 벡터 표와 전송 정보, 일반·반복·블록·체인, 되쓰기. 모델이 버스를 직접 읽고 쓴다.
- **시험의 가짜 SoC**: RA 단위 시험은 모델을 가짜 칩 객체로 만든다(`nowUs`·`atUs`·`clock`만 있는 객체). 껍데기가 예전 모델과 같은 이름으로 칩을 부르므로 그 시험들이 그대로 통과한다 — `sync`가 없어도 된다.
- **RA6E1에서 아직 JavaScript인 모델**: `dmac.js`, `rtc.js`, `sci.js`, `spi.js`, `iic.js`, `flash.js`, `can.js`, `usbfs.js`, `lpm.js`, `bus.js`, 칩(`soc.js`의 System·Ports·Icu 포함).
- WebAssembly 크기: 약 3.06 MB(변화 약 18 KB).

## 1.63.36 기능 목록 62번: Rust 마이그레이션 5단계 ③-12 — 칩의 스케줄러와 시간 기준

- **옮긴 것**: Rust `emu/timecore.rs` ← `src/emu/stm32f446/core.js`의 `Scheduler`(이벤트 힙)와 세 칩(`stm32f446/soc.js`, 그것을 물려받는 F103, `ra6e1/soc.js`)의 시간 기준(`now`·`nowUs`·`cycleAtUs`·`atUs`의 올림, 구간 `segment`, 리셋 기준 `cycleOffset`).
- **JavaScript에 남긴 것**: 이벤트가 할 일(함수). `Scheduler` 껍데기가 이벤트 번호로 쥐고, 순서는 Rust가 정한다(`stm_time_take`가 다음에 실행할 번호를 준다).
- **같게 둔 것**: 같은 사이클의 이벤트는 청한 순서대로, 취소된 이벤트는 맨 위에 올 때까지 힙에 남는다(크기에 센다). 0보다 앞선 시각은 0으로.
- **칩의 접근자**: `soc.segment`·`soc.cycleOffset`은 스케줄러의 값을 읽고 쓰는 접근자다(이름과 쓰임은 그대로).
- **속도**: 레지스터 접근마다 하던 "처리할 이벤트가 있는가"를 호출 하나(`due`)로 묻는다. GPIO 포트는 바뀐 핀을 알릴 때 핀의 요약을 함께 넘긴다. 측정(GPIO BSRR 쓰기 100만 번 / TIM2 CNT 읽기 100만 번과 이벤트): GPIO·스케줄러를 옮기기 전 617 ms / 967 ms → 지금 824 ms / 1,071 ms. 경계를 넘는 호출 때문이며, 칩 전체가 Rust에 가면 줄어든다.
- **칩에서 아직 JavaScript인 것**: 주변장치 조립과 주소 찾기(`build`), 인터럽트 원인 묶음(`irqSources`), 핀 상태 표와 AF 경로(`pins`·`routes`), DMA 요청선, 리셋 순서, 바깥 연결(`env`). JavaScript 객체들을 잇는 일이라 세션(7단계)과 함께 본다.
- WebAssembly 크기: 약 3.04 MB(변화 약 3 KB).

## 1.63.35 기능 목록 62번: Rust 마이그레이션 5단계 ③-11 — DCMI, GPIO 포트, ADC 공통 레지스터

- **DCMI**: Rust `emu/stm32/dcmi.rs` ← `src/emu/stm32f446/dcmi.js`의 `Dcmi` — 캡처 시작·정지, 스냅샷/연속, 프레임 건너뛰기(FCRC), 크롭 창, 줄마다 FIFO 채움과 넘침, DMA 요청, VSYNC·LINE·FRAME 플래그와 인터럽트. 한 프레임의 줄 이벤트는 예전처럼 프레임 시작 때 한꺼번에 예약한다(이벤트 번호 = 줄 순서 + 1).
  - JavaScript에 남긴 것: 카메라(`Camera`, 그림이 화면에서 온다)와 `frameToRgba`, 캡처한 프레임(`lastFrame`·`captured`). 껍데기가 카메라의 프레임 속도·높이를 알려 주고 한 줄의 픽셀을 모델의 버퍼에 채운다. 세션(7단계)과 함께 옮긴다.
  - 칩에 청하는 일 하나를 더했다: `SERVICE_DMA`(53, `soc.serviceDma()` — 프레임 끝 플래그 전에 FIFO를 비운다).
  - 껍데기 멤버: `lastFrame`·`captured`·`capturing`·`frameIndex`·`fifo.length`·`stats`·`updateIrq()`.
- **GPIO 포트**: Rust `emu/stm32/gpio.rs` ← `src/emu/stm32f446/gpio.js`와 `src/emu/stm32f103/gpio.js`의 포트 — 레지스터와 리셋 값, BSRR·BRR·ODR(set 우선), 잠금 순서와 잠긴 핀의 설정 보호, 쓰기로 바뀐 핀 계산, 입력 변화 계산. F446(MODER·OTYPER·PUPDR·AFR)과 F103(CRL·CRH의 CNF/MODE)을 한 모델이 종류로 나눠 맡는다.
  - JavaScript에 남긴 것: 회로가 읽는 핀 상태 객체(`state(n)` — 주변장치가 내보내는 것은 `soc.afOutput`이 객체로 준다), 입력 레벨 읽기(`inputBit` — 회로의 레벨은 `soc.digitalIn`), 회로에 알리기(`publish`), 입력 변화를 EXTI·타이머에 넘기기(`refreshInputs`). 칩(`soc.js`)을 옮길 때 함께 옮긴다.
  - 모델은 핀 하나를 숫자 하나로 알려 준다(`describe`: 모드 2비트, 풀 2, 오픈 드레인 1, 출력 비트 1, AF 또는 CNF/MODE 4). 껍데기의 `moder`·`pupd`·`af`·`outputBit`·`cfg`가 이것을 푼다.
  - 껍데기 멤버: `pin`·`moder`·`pupd`·`af`·`cfg`(F103)·`outputBit`·`signal`·`state`·`inputBit`·`idr`·`idrSilent`(F446)·`publish`·`publishAll`·`refreshInputs`·`locked`·`inputs`·`lock`.
- **ADC 공통 레지스터**: Rust `adc.rs`의 `AdcCommon` ← `adc.js`의 `AdcCommon`. 곁의 ADC들의 SR·DR은 껍데기가 알려 준다.
- **F446·F103에서 아직 JavaScript인 모델**: 없다. 남은 것은 칩(`soc.js` 둘), 표(`tables.js` 둘), `core.js`(Peripheral·Scheduler), `machine.js`·`bus.js`, FAT 도구(`fat.js`), 카메라.
- WebAssembly 크기: 약 3.03 MB(변화 약 8 KB).

## 1.63.34 기능 목록 62번: Rust 마이그레이션 5단계 ③-10 — SD 카드와 SDIO

- **옮긴 것**: Rust `emu/stm32/sdcard.rs` ← `src/emu/stm32f446/sdcard.js`의 모델 — SD 버스 명령 집합(CMD0·2·3·6·7·8·9·10·12·13·16·17·18·24·25·32·33·38·55, ACMD6·13·22·23·41·42·51)과 카드 상태, CID·CSD·SCR, SPI 모드(명령 프레임, R1·R3·R7 응답, 데이터 토큰, 여러 블록 읽기·쓰기, 바쁨). Rust `emu/stm32/sdio.rs` ← `src/emu/stm32f446/sdio.js` 전부 — 명령 경로(짧은/긴 응답, 시간 초과), 데이터 경로(32워드 FIFO, 블록 전송, 방향·길이), 폴링·인터럽트·DMA 요청.
- **JavaScript에 남긴 것**: 카드의 블록. 디스크 이미지(Uint8Array)나 프로젝트의 블록 장치(`{sectors, read, write}`)는 세션과 화면이 같이 쓰는 객체라 `SdCard` 껍데기가 쥐고, 모델이 새 가져오기 `emu.card(op, id, a, b)`로 블록 읽기(0)·쓰기(1)·지우기(2)를 카드 번호로 청한다. 카드는 약한 참조 표에 있고 수거되면 잊힌다. SDIO 껍데기는 슬롯의 카드(`soc.sdCard()`)와 명령 기록(`log`)만 쥔다.
- **두 모델 사이**: SDIO 모델이 카드 모델을 Rust 안에서 바로 부른다(껍데기는 카드의 포인터만 알려 준다).
- **달라진 것**: 옛 모델은 카드 끝을 넘는 블록을 읽는 전송에서 TypeError로 멈췄다(없는 블록의 `null`을 FIFO에 넣다가). 지금은 전송을 조용히 끝낸다. 그 밖의 레지스터·응답·블록 내용은 같다.
- **껍데기에 남긴 멤버**: 카드 — `device`·`image`·`blocks`·`dirty`·`state`·`app`·`rca`·`width`·`blockLen`·`stats`·`spi`·`status()`·`cid()`·`csd()`·`scr()`·`command()`(답을 객체로 다시 만든다)·`spiByte()`·`deselect()`·`readBlock()`·`writeBlock()`·`erase()`. SDIO — `card()`·`log`·`xfer`·`fifo`·`clockHz()`·`width()`·`afOutput()`·`update()`.
- **아직 JavaScript**: FAT 도구(`src/emu/stm32f446/fat.js`, 시험만 쓴다)는 7단계의 `src/sdcard.js`와 함께 옮긴다.
- WebAssembly 크기: 약 3.03 MB(변화 약 25 KB).

## 1.63.33 기능 목록 62번: Rust 마이그레이션 5단계 ③-9 — CAN

- **옮긴 것**: Rust `emu/stm32/can.rs` ← `src/emu/stm32f446/can.js` 전부 — MCR·MSR의 초기화/정상/슬립 핸드셰이크(11비트 뒤 전환), 송신 메일박스 3개(요청·중단·완료, 프레임 시간, ACK 오류와 TEC·ESR, 자동 재전송 끔 NART), 수신 FIFO 2개(가득 참·넘침·잠금 RFLM, 해제), 식별자 필터(32/16비트, 마스크/목록, FIFO 배정, 필터 일치 번호), 루프백·사일런트, 인터럽트 4선. F103의 CAN1도 이 모델이다.
- **프레임**: JavaScript에서는 객체(`{tir, ide, rtr, stid, exid, dlc, tdlr, tdhr}`)이고 모델에는 숫자 8개로 건너간다 — 버스(`soc.canBus`)와 상대 컨트롤러(`receive(frame)`)가 객체로 주고받기 때문이다. 받는 쪽은 신호 기록의 입력 버퍼를 같이 쓴다(`signals::input`).
- **JavaScript에 남긴 것**: 프레임 객체 만들기와 버스에 올리기(`soc.canBus`), 보낸 프레임 목록(`sent`), 인터럽트 번호 표, CAN2가 CAN1의 필터 레지스터를 읽는 길(`filterBank()`).
- **예약한 일**: 비행 중인 프레임(메일박스와 프레임 내용)을 이벤트 번호로 찾는다 — 재전송이 겹쳐도 각자의 프레임을 쓴다.
- **껍데기에 남긴 멤버**: `receive()`·`initMode()`(칩이 CAN1⇄CAN2를 잇는다), `bitrate()`·`stats`·`fifos`·`sent`·`irqs`·`filterBank()`·`update()`.
- WebAssembly 크기: 약 3.00 MB(변화 약 7 KB).

## 1.63.32 기능 목록 62번: Rust 마이그레이션 5단계 ③-8 — I2C

- **옮긴 것**: Rust `emu/stm32/i2c.rs` ← `src/emu/stm32f446/i2c.js`의 레지스터와 순서 제어 — CR1·CR2·OAR1·DR·SR1·SR2·CCR의 읽기·쓰기 규칙(SR1 읽기 뒤 SR2 읽기로 ADDR 지움, SR1 읽기 뒤 DR 쓰기로 SB 지움, STOPF, SWRST, PE 끄기), 마스터 순서(START·반복 START, 주소 단계의 ADDR·AF, TxE·BTF 송신 파이프라인, RxNE·BTF 수신과 ACK·POS, 진행 중인 바이트 뒤로 미루는 STOP·RESTART, DMA의 LAST, 슬레이브의 클록 늘이기 재시도), 슬레이브(자기 주소, ADDR·TRA, 읽지 않은 바이트 보관, STOPF·AF), SCL 주파수, 인터럽트와 DMA 요청선. F103의 I2C1·2도 이 모델이다.
- **JavaScript에 남긴 것**: 핀(`pins()`), 버스의 장치(`soc.i2cBus`가 주는 세션의 객체: `address`·`write`·`read`·`stop`·`restart`·`nack`), 잡음으로 바이트 바꾸기(`corrupt`), 신호선에 START·STOP·바이트 그리기(`wave`)와 채널·주석, 기록(`log`). 모델이 `_face`로 "주소를 내보내라 → ACK 여부", "바이트를 주어라 → 값 또는 대기" 같은 것을 묻는다.
- **예약한 일**: 전 모델의 `after(bits, fn)` 클로저는 이벤트 번호에 종류와 잡아 둔 값(ACK, 읽기 여부, 받은 바이트)을 실은 것으로 바꿨다. 한 번에 하나만 예약된다(새로 예약하면 앞의 것을 취소한다).
- **껍데기에 남긴 멤버**: `slaveListens()`·`pins()`(다른 보드 연결), `slaveAddress()`·`slaveWrite()`·`slaveRead()`·`slaveNack()`·`slaveStop()`, `state`·`slaveState`(글자), `busy()`·`enabled()`·`sclHz()`·`bitUs()`·`afOutput()`·`device`·`log`·`update()`.
- **칩에 묻는 것 추가**(`emu.soc` 52번): 모델 이름에 `_TX`·`_RX`를 붙인 DMA 요청의 남은 개수.
- WebAssembly 크기: 약 2.99 MB → 3.00 MB.

## 1.63.31 기능 목록 62번: Rust 마이그레이션 5단계 ③-7 — SPI

- **옮긴 것**: Rust `emu/stm32/spi.rs` ← `src/emu/stm32f446/spi.js`의 레지스터와 상태 — CR1·CR2·SR·DR·CRC·I2S 레지스터의 읽기·쓰기 규칙(MODF, CRC 초기화, SPE 끄기, 수신 전용의 연속 클록), 프레임 시작과 끝(TXE·BSY·RXNE·OVR), 프레임 시간(비트 수 ÷ SCK), CRC 계산, 슬레이브 교환(다른 보드의 마스터가 한 바이트씩), I2S 송신(샘플 주기, 채널 플래그, 128개마다 묶음), 인터럽트와 DMA 요청선. F103의 SPI1·2도 이 모델이다.
- **JavaScript에 남긴 것**: 핀(`pins()`)과 `config()`, 버스의 장치와 바이트 주고받기(`exchange` → `soc.spiTransfer`, 잡음 비트 뒤집기), 신호선에 프레임 그리기(`wave`)와 채널·주석 등록, I2S 샘플 묶음(`i2sBlock`)과 앰프에 넘기기. 모델이 `_face`로 "이 워드를 내보내라 → 돌아온 워드"를 묻는다.
- **그대로 옮긴 특이 동작**: 수신 전용 마스터를 바쁜 중에 다시 켜면 프레임이 겹쳐 시작되고 끝도 각각 온다 — 끝 이벤트가 자기 프레임이 받아 온 워드를 들고 가게 했다.
- **껍데기에 남긴 멤버**: `config()`·`bits()`·`master()`(toolchain 시험이 읽는다), `slaveSelected()`·`slaveExchange()`·`pins()`(다른 보드 연결), `enabled()`·`i2s()`·`sckHz()`·`receiveOnly()`·`afOutput()`·`stats`·`busy`·`rxBuf`·`txBuf`·`i2sBlock`·`i2sRate()`.
- WebAssembly 크기: 약 2.99 MB(변화 약 5 KB).

## 1.63.30 기능 목록 62번: Rust 마이그레이션 5단계 ③-6 — USART

- **옮긴 것**: Rust `emu/stm32/usart.rs` ← `src/emu/stm32f446/usart.js`의 레지스터와 상태 — SR·DR·BRR·CR1~3의 읽기·쓰기 규칙(DR을 읽으면 RXNE와, SR을 읽은 뒤라면 오류 플래그까지 지움; rc_w0), 보레이트(BRR·OVER8·APB 클록), 프레임 형식(비트 수·정지 비트·패리티), 송신 상태 기계(유휴 프리앰블, TXE·TC, 대기 바이트, 패리티 비트 계산, 브레이크), 수신 저장(오버런·패리티·프레이밍·잡음 플래그), 인터럽트와 DMA 요청선. F103의 USART1~3도 이 모델이다.
- **JavaScript에 남긴 것**: 핀(`txPins`·`rxPins`: AF 경로), 신호선에 프레임 그리기(`asyncTransfer`·`syncTransfer`·브레이크 — 선은 세션이 이름으로 쥔 객체다), 수신기 연결(`UartReceiver`에 주는 `sources`·`config`), 바깥과 주고받기(터미널에 알리는 `uartEvent`, 동기 버스의 장치 `usartSync`). 모델이 `_face`로 "이 프레임을 선에 올려라 → 끝나는 시각"을 묻는다.
- **껍데기에 남긴 멤버**(세션·다른 보드 연결·시험이 읽는다): `baud()`·`frameBits()`·`stopBits()`·`parity()`·`enabled()`·`txEnabled()`·`rxEnabled()`·`syncMode()`·`frameUs()`·`txPins()`·`rxPins()`·`rxConfig()`·`rxSources()`·`afOutput()`·`stats`·`receiver`·`rdr`·`txBusy`·`received()`·`storeRx()`.
- **칩에 묻는 것 추가**(`emu.soc` 51번): 모델 이름에 `_TX`·`_RX`를 붙인 DMA 요청선.
- WebAssembly 크기: 약 2.98 MB → 2.99 MB.

## 1.63.29 기능 목록 62번: Rust 마이그레이션 5단계 ③-5 — 신호 기록(선, 잡음, 해석, UART 수신)

- **옮긴 것**: Rust `emu/stm32/signals.rs` ← `src/emu/stm32f446/signals.js`의 계산 — 신호선의 가장자리 목록(`push`·`levelAt`·`nextEdgeAfter`·`samples`, 한도를 넘으면 앞을 버림), 잡음(mulberry32 난수, 비트 오류·글리치·지터), 구동(`drive`)과 UART 프레임 만들기, 해석 세 가지(`decodeUart`·`decodeI2c`·`decodeSpi`), UART 프레임 표본(`sampleUartFrame`: 비트마다 세 번 읽어 다수결), 수신기의 다음 시작 비트 찾기(`UartReceiver.scan`의 탐색).
- **JavaScript에 남긴 것**(다른 코드가 쥐는 것): `Line`(이름·동일성과 덧붙는 필드 `protocol`·`uart`·`rx`), `Signals`의 선 표(`lines`)·로직 분석기 채널(`channelMap`)·주석(`frames`)·기록할 핀·수신기 집합, 해석 결과를 화면용 문구로 만드는 `decode()`, 잡음 설정 값 다듬기(`normalizeNoise`: 아무 값이나 받는 입력 변환), `UartReceiver`의 예약과 콜백(`sources`·`config`·`onFrame`·`onIdle`은 세션의 클로저다).
- **주고받기**: `Line` 하나가 Rust 객체 하나다(혼자 만들 수 있다 — `new Line('x')`). 숫자 하나는 export로 바로 주고받고, 목록(구동할 비트 칸, 수신기의 선들, 해석 결과)은 Rust의 입력·출력 버퍼(`stm_sig_input`·`stm_sig_output`)로 주고받는다. `line.edges`는 읽을 때마다 복사본을 만들고, 대입하면 통째로 바꾼다(`soc.machineReset`이 리셋 시각 뒤를 자른다).
- **없앤 export**: `sampleUartFrame`(파일 안에서만 쓰였다). `Signals.random`은 속성에서 메서드로 바뀌었다(부르는 모양은 같다). `decodeI2c`의 결과에서 내부용 `byteStart`는 뺐다.
- **시간**: UART 프레임 하나 보내고 받기 4.7~6.3 → 4.0~5.4 µs, 9,077프레임 해석 18~22 → 18~20 ms, `levelAt` 한 번 30~41 → 65~80 ns(경계 넘기), `edges` 읽기는 가장자리 5만 개에 0.6~0.7 ms(전에는 배열을 그대로 줬다 — 리셋과 GPIO 채널 해석에서만 읽는다).
- WebAssembly 크기: 약 2.97 MB → 2.98 MB.

## 1.63.28 기능 목록 62번: Rust 마이그레이션 5단계 ③-4 — RTC, F103 시스템 블록 (1.63.27의 CI 실패 수정 포함)

- **1.63.27은 게시되지 않았다**: CI의 toolchain 묶음 7/7이 실패했다(실행 47777185011). `tests/toolchain/adc-sampling.test.mjs`가 ADC 모델의 `sampleCycles(ch)`·`conversionUs(ch)`를 직접 부르는데 새 껍데기 클래스에 없었다. 이 PC에는 ARM GCC가 없어 그 시험을 돌리지 못한다. 1.63.28에서 두 메서드와 `resolution()`·`on()`을 껍데기에 더했고(Rust 호출), 1.63.27의 내용(DAC·DMA·ADC)은 1.63.28에 함께 들어 있다.
- **다시 일어나지 않게**: ① 모델을 옮기기 전에 `tests/toolchain`·`tests/e2e`와 앱 코드가 그 모델에서 읽는 멤버를 찾아 껍데기에 남긴다. ② 로컬에서 도는 시험(`tests/emu/stm32-periph-moved.test.js`의 "the faces … keep the members other code reads")에 그 멤버들을 적어 둔다.
- **옮긴 것**: Rust `emu/stm32/rtc.rs` ← `stm32f446/system.js`의 `Rtc`(달력, 초기화 모드, 쓰기 잠금, 알람 A/B, 웨이크업 타이머, 백업 레지스터)와 `stm32f103/rtc.js`(`RtcF1`: 초 카운터·프리스케일러·알람·설정 모드, `BkpF1`), `emu/stm32/f1sys.rs` ← `stm32f103/gpio.js`의 `Afio`·`FlashF1`·`DbgmcuF1`·`PwrF1`. 이로써 `system.js`에는 `SystemMemory`(쓰이지 않는 표)만 JavaScript로 남았다.
- **달력 계산**: JavaScript의 `Date`를 쓰던 곳(`Date.UTC`, `getUTC*`)을 날짜 계산으로 옮겼다 — 범위를 벗어난 필드(13월, 0일, 25시 등)가 넘어가는 방식까지 같다.
- **칩에 묻는 것 추가**(`emu.soc` 47~50번): RCC 레지스터 읽기(RTC 클록 선택), EXTI 입력(RTC 알람·웨이크업 선), 백업 영역 쓰기 허용(`pwr.backupAccess`), 핀 리맵 변경.
- WebAssembly 크기: 약 2.96 MB → 2.97 MB.

## 1.63.27 기능 목록 62번: Rust 마이그레이션 5단계 ③-3 — DAC, DMA, ADC

- **옮긴 것**: Rust `emu/stm32/dac.rs` ← `stm32f446/dac.js`(DAC 두 채널: 트리거, 잡음·삼각파, DMA 요청), `emu/stm32/dma.rs` ← `stm32f446/dma.js`(DMA1/2: 스트림 8개, 요청 매핑, P2M·M2P·M2M, 순환·이중 버퍼, 바이트 FIFO, 플래그와 인터럽트)와 `stm32f103/dma.js`(채널 7개), `emu/stm32/adc.rs` ← `stm32f446/adc.js`의 `Adc`와 `stm32f103/adc.js`(단일·연속·스캔, 정규·주입 시퀀스, 트리거, EOC·오버런, 아날로그 워치독, DMA, 내부 채널, F1의 보정 비트와 ADON 재시작).
- **JavaScript에 남긴 것**: `AdcCommon`(옆의 ADC 레지스터를 읽는 공통 레지스터 — 칩과 함께 옮긴다), ADC의 단일 변환 안내 문구, DMA 요청 이름 표(`tables.js`).
- **모델 자신의 얼굴**(`_face`): 모델만 아는 것을 JavaScript 클래스에 묻는 길을 `emu.soc` 33번으로 뒀다 — DMA의 인터럽트 이름(`DMA1_Stream3`), ADC 클록(공통 블록의 분주, F1은 `clock.adc`), ADC_CCR, 안내 문구. 그 밖에 34~46번: 버스 읽기·쓰기(DMA 전송; 버스 오류를 답으로 받을지 그대로 내보낼지 고른다), `dmaKick`, GPIO 다시 내보내기, 트리거 수요 변경, 이름 붙은 DMA 요청, 옵션(온도·VBAT·ADC 잡음), ADC 채널의 아날로그 입력, `signals.random`, DMA 요청선.
- **이름을 번호로**: DMA 요청 이름은 JavaScript 클래스가 번호를 매겨(`requestId`) 스트림·채널이 받는 번호를 모델에 알려 준다. `service(name)`·`remaining(name)`은 번호와 데이터 레지스터 주소를 넘긴다(주소는 이름별로 기억). DAC·ADC의 트리거 이름은 TSEL·EXTSEL·JEXTSEL 값으로 바꿔 넘긴다(표는 Rust의 `emu_stm32_tables`).
- **그대로 옮긴 특이 동작**: ADC에서 주입 변환이 예약된 채 정규 변환을 시작하면 변환 끝이 두 번 예약되는 것(뒤의 것이 끝난 주입 시퀀스를 정규로 처리한다)을 시퀀스의 동일성까지 그대로 옮겼다. DMA의 예약 크기 코드(8바이트)는 전처럼 바이트로 읽고 쓴다.
- **달라진 것**: DMA 전송의 버스 접근이 그 전송 자신을 끝내는 경우(스트림의 자기 제어 레지스터에 쓰거나, 스케줄러 밖에서 같은 요청을 겹쳐 서비스) 전에는 TypeError로 멈췄고 지금은 그 요청이 조용히 끝난다. 칩의 스케줄러를 거치는 정상 경로에서는 일어나지 않는다.
- WebAssembly 크기: 약 2.93 MB → 2.96 MB.

## 1.63.26 기능 목록 62번: Rust 마이그레이션 5단계 ③-2 — 타이머

- **옮긴 것**: Rust `emu/stm32/timer.rs` ← `src/emu/stm32f446/timer.js`(TIM1~TIM14: 위상 공간의 지연 계산, 갱신·비교 일치, 프리로드, 반복 카운터, PWM 평균 출력과 토글 출력, 입력 캡처, 슬레이브 모드(리셋·게이트·트리거·외부 클록), 엔코더, DMA 버스트 레지스터, 인터럽트 묶음, 예약). F103의 TIM1~TIM4도 이 모델이다.
- **껍데기**: `Timer`는 `RustPeripheral`이다. `info`를 대입하면 종류(채널 수, 비트 수, 고급·기본·업 전용, APB, 인터럽트 번호)를 Rust에 숫자로 넘긴다(F103의 TIM2는 16비트로 바꿔 넣는다). `afOutput(role)`은 Rust가 적어 둔 숫자 8개로 전과 같은 모양의 객체(`level`, 있으면 `value`·`pwm`, `oc`, `on`)를 만든다. `pinEdge(pin, level)`은 그 핀이 어느 채널인지(`routedPins`)만 JavaScript에서 보고 채널 마스크를 넘긴다. `c0`·`u0`·`arr`·`psc`·`ccr`·`stats` 등은 읽기 전용 getter다(`c0`만 쓸 수 있다 — `soc.setClock`이 쓴다). `event` 필드는 없애고 `scheduled`(예약 여부)를 뒀다.
- **칩에 묻는 것 추가**(`emu.soc` 20~32번): 사이클 시각, 미루기(`defer`), 사이클 예약(`at`), 클록 값, DMA 요청·트리거·트리거 수요·AF 변경(이름은 "모델 이름 + 종류 번호"로 넘기고 JavaScript가 `TIM3_CH1` 같은 글로 만든다), 채널 핀의 수준, `pwmWaveform`, `halted`, 번호로 묻는 DBGMCU 정지·인터럽트.
- **숫자**: 전 모델처럼 double로 계산한다. `v & this.max`가 32비트 타이머에서 부호 있는 값이 되는 것, `Math.max`·`Math.min`의 NaN, `cnt & max`를 그대로 옮겼다.
- **옮기며 본 기존 결함(고치지 않음, 사용자 확인 필요)**: 32비트 타이머(TIM2·TIM5)의 ARR에 최상위 비트가 선 값(예: 0xFFFFFFFF)을 쓰면 `arr`이 음수가 되어 주기 길이가 0 이하가 되고, 갱신 인터럽트 등 예약이 필요한 설정에서 예약 계산이 끝나지 않는다. ARR을 바이트·하프워드로 쓸 때도 리셋 값(0xFFFFFFFF)과 합쳐져 같은 일이 난다. 옮기기 전과 같은 동작이라 그대로 뒀다. DMAR이 자기 자신을 가리키는 버스트(DBA=19)는 전에는 스택이 넘쳤고 지금은 64단계에서 0을 읽는다.
- **시간**: CNT 읽기 약 1.06~1.13 → 0.66~0.70 µs, CCR 쓰기 1.74~1.85 → 1.61~1.74 µs, 갱신 이벤트 한 번 3.6~3.8 → 3.1~3.2 µs.
- WebAssembly 크기: 약 2.91 MB → 2.93 MB.

## 1.63.25 기능 목록 62번: Rust 마이그레이션 5단계 ③-1 — 주변장치 모델의 틀, RCC와 시스템 블록

- **옮긴 것**: Rust `emu/stm32/rcc.rs` ← `src/emu/stm32f446/rcc.js`·`stm32f103/rcc.js`(RCC: 준비 플래그, SYSCLK 전환, PLL·버스 주파수, MCO, 주변장치 리셋), `emu/stm32/system.rs` ← `stm32f446/system.js`의 FLASH 인터페이스·PWR·SYSCFG·EXTI·DBGMCU·CRC·IWDG·WWDG. F103은 EXTI·CRC·IWDG·WWDG를 같이 쓴다.
- **틀**(`emu/periph.rs`, `src/emu/stm32f446/rust.js`): 주변장치 모델 하나는 Rust 객체다(`Model` trait: 레지스터 `Regs`, `reset`, `read_reg`, `write_reg`, 예약한 일 `event(n)`, 번호로 부르는 자체 메서드 `call`). JavaScript의 같은 이름 클래스는 `RustPeripheral`(= `Peripheral`의 하위 클래스)로 남아, `r`은 Rust 레지스터를 보는 Uint32Array이고 `readReg`·`writeReg`·`reset`은 export `stm_periph_*`를 부른다. 바이트 병합, 클록 게이팅(`clocked()`), `soc.sync()`는 `Peripheral`의 것을 그대로 쓴다. 다른 모델과 `soc.js`는 고치지 않았다.
- **모델이 칩에 묻는 것**: 가져온 함수 `emu.soc(op, a, b, c)` 하나로 묻는다(`periph.rs`의 `soc` 모듈: 시각, 예약·취소, 인터럽트 선, 클록 설정, 주변장치 리셋, 시스템 리셋, EXTI 경로 등 20가지). JavaScript는 지금 호출 중인 모델의 `soc`(`Stm32f446`)로 답한다. 칩(시간축·스케줄러·인터럽트 묶음)을 Rust로 옮길 때는 이 모듈의 안쪽만 바꾼다.
- **예약한 일**: 클로저 대신 "모델 + 번호"다. `soc.after(us, fn)`의 `fn`은 `모델.event(n)`을 부르는 얇은 함수이고, 취소할 일만 번호표(handle)로 JavaScript가 쥔다. 이름(주변장치·인터럽트·리셋 사유)은 양쪽이 같은 목록의 번호로 주고받는다(`emu_periph_names`).
- **순서를 바꾼 것**: 계획 문서에 "장치 등록·찾기부터"라고 적었으나 장치 모델부터 옮긴다. 장치가 JavaScript인 동안 등록·찾기를 Rust로 옮기면 접근과 시간 진행마다 경계를 한 번 더 넘어 느려지기만 한다. 한 계열의 장치가 다 옮겨지면 칩과 실행 루프를 옮긴다(계획 문서 고침).
- **남긴 것**: `system.js`의 RTC 달력과 `SystemMemory`, F103의 FLASH·PWR·DBGMCU·AFIO(`stm32f103/gpio.js`)는 다음 묶음이다. `Exti.log`는 JavaScript 배열로 남기고 Rust가 줄을 넘긴다.
- **시간**: 주변장치 접근 한 번이 GPIO 약 500 → 550~640 ns(클록 게이팅 확인이 Rust 호출), RCC 약 220~270 → 340~410 ns, CRC는 비슷하다. 칩을 옮기면 경계 넘기가 없어진다.
- WebAssembly 크기: 약 2.89 MB → 2.91 MB.

## 1.63.24 기능 목록 62번: Rust 마이그레이션 5단계 ② — ELF 읽기

- **옮긴 것**: Rust `emu/elf.rs` ← `src/emu/elf.js`의 읽기(ELF 머리말·세그먼트·섹션·심볼, 함수 목록, 이름으로 찾을 심볼 고르기, DWARF `.debug_line` v2~v5의 줄 프로그램, 구간·줄 진입 지점 만들기, `normalizePath`·`fileMatches`).
- **파일 바이트 넘기기**: `rustBytes(what, bytes)`(`rust-core.js`) — 바이트를 WebAssembly 메모리에 복사하고 export `stm_call_bytes`를 부른다(`what` 0이 ELF). 답은 `stm_call`처럼 JSON 글이다.
- **답은 표**: 머리말, 세그먼트·섹션(자리와 크기), 심볼 `[이름, 값, 크기, 종류, 바인딩, 섹션]`, 함수 `[심볼 자리, 시작, 끝]`, 이름별 심볼 자리, 줄 표(파일 이름 표 + 행·구간·진입 지점의 숫자 목록). `elf.js`가 받은 파일 위에 `data`(subarray)를 얹고 객체로 만든다. 결과 객체의 모양(`segments`·`sections`·`symbols`·`functions`의 `sym`·`lineTable`의 키)은 전과 같다.
- **JavaScript에 남긴 것**: 표에서 찾는 일 — `functionAt`·`addrToLine`(이진 탐색), `symbolize`, `findSymbol`, `lineToAddrs`·`resolveBreakpoint`. 디버거가 단계마다 부르므로 표를 JavaScript에 두고 찾는다. `lineToAddrs`의 파일 이름 비교는 Rust에 한 번 묻는다(`elf_files_matching`: 줄 표의 파일 이름 가운데 어느 것이 맞는지, 물은 이름별로 기억).
- **깨진 파일**: 끝을 넘는 읽기는 전과 같은 오류가 된다(머리말·심볼은 "손상되었거나 잘렸습니다", 줄 표는 빈 표와 `error`). 전의 코드는 줄 표의 한 바이트 읽기가 끝을 넘으면 `undefined`로 계속 갔는데, 그 동작도 옮겼다(`Reader::byte`가 NaN을 답한다). 폼 값 읽기에서 끝을 넘는 드문 경우는 오류로 끝난다.
- `parseDebugLine` export는 없앴다(파일 안에서만 쓰였다).
- **시간**: ELF 73개를 읽는 합이 168 → 654 ms(파일 하나 평균 2.3 → 9 ms). 표를 JSON으로 주고받는 비용이다. 빌드나 파일 열기 때 한 번이라 받아들였다(61번 후보).
- WebAssembly 크기: 약 2.83 MB → 2.89 MB.

## 1.63.23 기능 목록 62번: Rust 마이그레이션 5단계 ① — CPU 코어, 메모리, SCS·NVIC

- **옮긴 것**: Rust `emu/` ← `src/emu/cpu.js`(Thumb/Thumb-2, DSP, FPv4-SP, 예외 모델, 실행 루프), `scs.js`(NVIC, SCB, SysTick, DWT, ITM, CoreDebug, FPU 제어), `bus.js`의 메모리(Flash·SRAM·시스템 메모리)와 CPU용 빠른 경로. 파일: `emu/mod.rs`(메모리, 가져오는 함수, export), `cpu.rs`(상태·실행 루프·예외), `exec.rs`(명령어), `fp.rs`(부동소수점), `scs.rs`(NVIC·SCS).
- **구조**(계획 문서 "5단계(에뮬레이터)의 경계"대로):
  - 상태는 WebAssembly 메모리에 있다. `Cpu`·`Scs`·`Nvic`·`Bus` 클래스는 이름과 필드를 그대로 둔 껍데기다 — 필드는 `emu_layout`이 알려 주는 자리의 Rust 상태를 읽고 쓰고(`src/emu/core.js`의 `defineFields`), 메서드는 export를 부른다. 주변장치 모델·`machine.js`·디버거·세션은 고치지 않았다.
  - `bus.flash`·`sram`·`rom`과 16/32비트·DataView 형태, `cpu.r`·`cpu.s`, `nvic.pending` 등은 같은 바이트를 보는 TypedArray다. WebAssembly 메모리가 자라면 끊기므로 getter가 그때 다시 만든다(`viewOf`).
  - Flash·SRAM 밖의 주소(주변장치, 비트밴드, 시스템 메모리 읽기, Flash 쓰기)는 Rust가 가져온 함수 `emu.read`·`emu.write`로 JavaScript의 `bus.slowRead`·`slowWrite`에 묻는다. `Bus`의 장치 찾기와 `onDeviceAccess`는 JavaScript에 남아 있다. 장치 접근에서 난 `BusFaultSignal`·`FaultSignal`은 export `stm_emu_fault`로 표시해 돌려주고, 그 밖의 오류는 Rust 호출을 그대로 지나 호출한 쪽으로 나간다.
  - 가져오는 함수는 "지금 누구의 호출인지"(`hosted`: {bus, cpu, machine})를 보고 답한다. 호출은 겹칠 수 있다(실행 중 장치 읽기 → SCS 쓰기).
  - JavaScript가 Rust 호출 도중에 상태를 바꿀 수 있어(가져온 함수 안에서 인터럽트를 걸거나 세미호스팅이 r0을 씀), Rust의 상태 필드는 모두 `Cell`이고 메서드는 `&self`다. 메모리 블록은 원시 포인터로만 읽고 쓴다.
  - 칩별 메모리: `Bus(kind)` — F446(Flash 512 KB, SRAM 128 KB), F103(같은 블록에 128 KB·20 KB 한계), RA6E1(코드 Flash 1 MB, SRAM 256 KB). RA의 데이터 Flash·옵션 메모리는 JavaScript에 남아 있다.
  - 중단점은 `cpu.breakpoints`(Set)를 실행을 시작할 때 Rust로 보낸다. `cpu.lastFault`·`cpu.lockup`은 읽을 때 Rust 상태로 객체를 만든다.
  - Rust 객체는 JavaScript 객체가 수거될 때 해제한다(`FinalizationRegistry`). 쉬는 틈이 있으면 회수된다(기계 200개씩 만들면 139 → 279 MB에서 멈춤). 쉬지 않고 한 번에 1,500개를 만들면 1.3 GB까지 늘고 WebAssembly 메모리는 줄지 않는다 — 앱은 실행할 때 기계 하나를 만들므로 문제가 없지만, 명시적으로 해제하는 길은 61번에서 본다.
- **달라진 것**: `cpu.fpscr`·`cpu.msp` 등은 부호 없는 32비트 수로 읽힌다(전에는 비트 연산 결과라 N 플래그가 서면 음수였다). 비트는 같다. `scs.dwtRegs`·`scs.misc`는 읽기(`get`)만 되는 객체다.
- **속도**(이 PC, `cpu-perf.test.js`의 perf.elf 2,438만 명령): 42.2 → 52.0 MIPS. 명령 수와 사이클 수(41,083,784)는 같다.
- 5단계에서 남은 것: ② `machine`·`elf`, ③ 계열별 주변장치와 `Bus`의 장치 찾기·느린 경로, `ra-lpm`·`ra-data-flash`.
- WebAssembly 크기: 약 2.72 MB → 2.83 MB.

## 1.63.22 기능 목록 62번: Rust 마이그레이션 4단계 — 끝점 조회, 배선 끝, 회로 편집

- **옮긴 것**: Rust `ends.rs` ← `pins.js`의 조회 가운데 회로 전체를 보는 것(`endpointInfo`·`endpoints`의 Rust 판)과 `wire-ends.js`(`endpointBlocked`·`endpointAt`·`moveWireEnd`·`freeEquivalent`·`legalizeWireEnds`). Rust `cedit.rs` ← `circuit-edit.js`의 `boxSelection`·`insertWirePoint`·`pasteSelection`.
- **끝점 조회의 구조**(계획 문서의 "남은 4단계 모듈의 설계 메모"에서 정하지 못했던 것): 편집할 때 한 번 불리는 함수는 다른 4단계 모듈(`find_mount`, `occupied_holes`)처럼 호출마다 회로를 보낸다 — `[부품 보기, surfaces, 편집 중인 보드 id]`(`wire-ends.js`의 `circuitOf`). Rust의 `Ends`가 그 회로의 끝점(편집 중인 보드의 헤더 핀 → 구멍 → 추가 보드의 핀 → 부품 단자, `pins.js`의 `endpoints`와 같은 순서)을 만들고 id로 찾는다. handle로 올려 두는 구조는 쓰지 않았다: 프로젝트 객체가 제자리에서 바뀌어 "언제 다시 올릴지"를 정해야 하는데, 호출마다 보내도 충분히 빠르다(아래 시간).
  - 그릴 때마다 불리는 조회(`pins.js`의 `endpointInfo`·`holeInfo`·`endpoints`, `circuit-edit.js`의 `wirePoints`)는 화면 코드로 JavaScript에 남긴다. 이미 Rust가 답한 표·구멍 좌표·부품 모양을 부품 객체별로 기억해 이어 붙이는 층이다. 같은 좌표가 두 곳에서 나오므로, 옮기기 전과의 비교(아래)가 두 쪽이 같은지도 본다.
  - 다른 보드 배치의 핀(`PIN_BY_ID`는 모든 배치의 핀을 안다)은 Rust도 id로는 찾되 끝점 목록에는 넣지 않는다.
- **자동 배선**: `route_wires`에 좌표를 보내던 것을 `route_project`로 바꿨다 — 회로와 깔 배선·남는 배선을 보내면 Rust가 끝점을 찾아 깐다. `wire-router.js`는 답을 Map으로 바꾸는 일만 한다.
- **프로젝트를 고치는 함수**: Rust는 바뀔 것만 답하고 JavaScript 층이 프로젝트 객체에 쓴다. `move_wire_end` → 옮겨도 되는지(true/false, 안 되면 오류 문구), `legalize_wire_ends` → `[배선 자리, 'from'|'to', 새 끝점]` 목록, `insert_wire_point` → 꺾임점을 넣을 자리(`index`)와 꺾임점이 없던 배선의 기본 꺾임점 둘(`bends`), `paste_selection` → 넣을 부품·배선과 빠진 배선 수.
- **붙여넣기의 id**: `uid`는 JavaScript 함수라, 층이 부품·배선 수만큼 먼저 만들어 보낸다(부품 전부, 그다음 배선 전부 — 전과 같은 순서). 한도 오류일 때도 id를 만들지만 `uid`는 난수라 달라지는 것이 없다.
- **JavaScript에 남긴 `circuit-edit.js`의 것**: 선택 상태 도우미(`selectedIds`·`isSelected`·`toggleSelection`, 화면 상태), `wirePoints`(그리기), `mountSelection`·`moveSelection`(이미 Rust인 `findMount`·`moveBreadboard`를 부품마다 부르는 층), `connectedNet`·`copySelection`(넷 구성이 `catalog-model.js`를 거치므로 7단계에서 그 모듈과 함께 옮긴다).
- **시간**(이 PC, 호출 한 번 평균): `endpointAt` 0.16 → 0.74 ms, `freeEquivalent` 0.23 → 0.72 ms, `boxSelection` 0.015 → 0.35 ms(드래그 중 마우스 이동마다 불린다), `endpointBlocked` 0.03 → 0.05 ms, `legalizeWireEnds` 1.96 → 1.58 ms, `pasteSelection` 1.97 → 1.07 ms, 자동 배선 8.4 → 6.6 ms. 처음에는 `endpointAt`이 9 ms였다 — 호출마다 핀·구멍 표를 새로 만들던 것을 한 번만 만들게 했다(`pins::shared`, 보드 모델의 핀은 모델별로 기억). 남은 비용은 회로를 JSON으로 보내고 읽는 것이다(61번).
- `moved-to-rust.test.js`: 인자 `'<uid>'`는 id를 만드는 함수(pN0, pN1 …)다.
- 4단계에서 남은 것: `circuit-diagnostics`(6단계의 `irq-duplicates`와 함께), `catalog-model`과 그 위의 `connectedNet`·`copySelection`(7단계), `catalog-*`의 예제(8단계). 4단계만의 일은 끝났다.
- WebAssembly 크기: 약 2.64 MB → 2.72 MB.

## 1.63.21 기능 목록 62번: Rust 마이그레이션 4단계 — 자동 배선, 핀 허용 전압

- **옮긴 것**: Rust `route.rs` ← `wire-router.js`(`routeWires`), Rust `tolerance.rs` ← `pin-tolerance.js`(`pinStructure`·`pinLimit`·`overVoltagePins`, 상수 `VDD`·`TT_MAX`·`FT_MAX`·`VIN_MIN`).
- **자동 배선의 경계**: 끝점의 위치는 아직 JavaScript가 찾는다(`pins.js`의 `endpointInfo` — 프로젝트를 Rust에 올려 두는 구조와 함께 옮길 것). `wire-router.js`는 배선 끝·남는 배선의 끝·헤더 핀·부품 단자의 좌표와 부품 몸통 상자를 숫자 목록으로 보내고(`route_wires(ends, fixed, pins, leads, bodies, origin x, origin y, passes)`), Rust가 격자·A* 탐색·다시 깔기를 한 뒤 `{points, crossings}`(배선마다 꺾임점의 x, y 목록) 또는 `{failed}`(길을 못 찾은 배선의 자리)를 답한다. 오류 문구와 `e.wire`는 전과 같다.
  - 같은 답을 내려고 지킨 것: 힙의 올림·내림 순서(우선순위가 같은 상태가 나오는 순서), 합을 더하는 순서, 배선을 시도하는 세 가지 순서의 안정 정렬, `Math.round(v*100)/100`, `Math.hypot`(`jsmath::hypot_fast` — V8과 같은 방법이라 호스트를 부르지 않는다).
  - 시간(이 PC, 예제 260개를 적용하며 부른 345건의 합): 12.7초 → 9.8초.
- **핀 허용 전압의 경계**: `overVoltagePins`는 전압을 묻는 함수(`voltageOf`)를 받으므로, JavaScript 층이 정격이 있는 핀(구조를 Rust에 물어 기억한 답)만 한 번씩 전압을 물어 `[끝점, 핀, 기능, 전압]` 줄로 보내고 Rust가 한계·문구를 만든다. 전압을 묻는 핀과 순서는 전과 같다. `toFixed(2)`(반은 0에서 먼 쪽)는 `tolerance.rs`의 `to_fixed2`.
- `pins.rs`의 `ALIASES`를 크레이트 안에서 쓰게 했다(Arduino 이름을 문구에 붙인다).
- **시험 창**(2026-12-07 사용자 규칙): E2E 하네스가 창을 3번 디스플레이(`\.\DISPLAY3`)의 작업 영역 왼쪽 위로 옮긴 뒤 맨 뒤에서 포커스 없이 보여 준다. `E2E_DISPLAY`로 다른 번호를 줄 수 있고, 그 디스플레이가 없으면 옮기지 않는다. 다크 모드와 맨 뒤 표시는 전과 같다.
- **이 PC의 도구**(2026-12-07, 새로 받은 저장소): Node.js 24.22.2를 `%LOCALAPPDATA%\Programs\node-v24.22.2-win-x64`에 다시 풀었다(공식 ZIP, SHA-256 확인). Rust는 기존 rustup(`%USERPROFILE%\.cargo`)에 1.100.0 + wasm32를 더했다(`rust/rust-toolchain.toml`이 고른다). npm 11은 의존 패키지의 설치 스크립트를 막으므로 `npm ci` 뒤에 `node node_modules/esbuild/install.js`, `node node_modules/electron/install.js`, `npm run build:editor`를 따로 돌린다. ARM GCC·STM32Cube·FSP는 이 PC에 없어 toolchain 시험은 건너뛰고 CI가 본다.
- 4단계에서 남은 것: `pins.js`의 조회(`endpointInfo` 등)와 그 위의 `wire-ends`·`circuit-edit`·`circuit-diagnostics`, `catalog-*`의 모델·예제.
- WebAssembly 크기: 약 2.58 MB → 2.64 MB.

## 1.63.20 기능 목록 62번: Rust 마이그레이션 4단계 — 회로의 넷 구성과 풀이

- **옮긴 것**: Rust `circuit.rs` ← `engine.js`(`topology`, `solveCircuit`·`solveOnce`), `circuit-topology.js`(`wiringTopology`), `catalog-topology.js`(`catalogTies`), `catalog-electrical.js`(`catalogBranches`), `l298n.js`의 함수(`l298State`·`l298Branches`·`l298BranchOn`).
- **넷은 Rust에 올려 둔다**(계획 문서 "4단계부터의 경계"의 셋째 방식): `circuit_nets(회로, 눌린 버튼)` → `{handle, ids, parent}`. Rust가 넷과 회로의 고정된 부분(부품의 id·종류, NRST 배선 여부, 보드)을 handle로 보관한다(최근 24개). JavaScript는 `ids`·`parent`로 `UnionFind`를 만들어 호출자에게 주고(`result.uf`), id가 목록의 몇 번째인지(`index`)를 기억한다.
- **풀이**: `circuit_solve([handle, 부품별 설정, 핀, 눌린 버튼, 시간 간격·커패시터 전하·에코·엔코더 신호, 편집 중인 보드])` → `{fault, warnings, parts, current, diagnostics, capacitors, hasLed, volts, met?, inexact?}`.
  - `volts`는 `[넷 자리, 전압, …]` 숫자 목록이다. `result.voltage(id)`는 `uf.find(id)`의 자리로 읽는다.
  - `met`: 풀이가 처음 만난 id(구동되는 핀의 `drive:PA5` 등). JavaScript의 넷도 같은 순서로 배운다.
  - 읽기의 `on`이 없는 부품(LED·부저가 아닌 것)은 null로 오고 JavaScript 층이 `undefined`로 되돌린다. NaN·무한대가 섞인 답은 `inexact` 표시와 함께 표식으로 온다.
  - Rust에 handle이 없으면(`circuit nets: gone`) 넷을 다시 만들어 한 번 더 푼다.
- **같은 요청은 다시 풀지 않는다**: 풀이는 요청만으로 정해지므로, 넷마다 직전 요청 글과 답 글을 기억해 같으면 답 글을 다시 읽는다(호출마다 새 객체). 실행 중 아무것도 바뀌지 않는 단계가 대부분이라 이 경우가 흔하다.
- **넷을 기억하는 열쇠**(`structureKey`)와 `CircuitSimulation`(시간·다른 보드 드라이버), `digitalRead`, `UnionFind` 클래스는 `engine.js`에 그대로 있다. 카탈로그 부품을 모델로 바꾸는 `catalog-model.js`는 부품 모델 코드가 그 객체의 상태(`catalogState`)를 고치므로 7단계에서 옮긴다 — `engine.js`가 모델로 바꾼 뒤 Rust를 부른다.
- JavaScript에서 없앤 것: `catalog-electrical.js`(파일), `l298n.js`의 함수 셋 — `engine.js`만 쓰던 것이다.
- **숫자**: 가우스 소거의 연산 순서, 넷과 가지를 만난 순서(행렬의 자리), `Math.max`의 NaN 처리, `toFixed(1)`의 반올림을 JavaScript와 같게 했다 — 전압·전류가 비트 단위로 같다.
- 시간(이 PC, 풀이 한 번): 입력이 그대로인 반복 풀이 24~89 µs → 8~30 µs, 입력이 바뀌는 풀이는 약 1.5~2배(빈 보드 22~30 µs → 45 µs), 넷 다시 만들기 0.1 ms → 0.4~0.7 ms. 남은 비용은 Rust 쪽 메모리 할당과 JSON 변환(61번).
- 검사 도구: 디버그 시험 실행 파일의 증분 링크 산출물이 한 번 깨져 나온 적이 있다(1.63.19 검사, 다시 링크하면 정상). 로컬 전체 검사는 `CARGO_INCREMENTAL=0`으로 돌린다.
- 4단계에서 남은 것: `pins.js`의 조회(`endpointInfo` 등), `wire-router`·`wire-ends`·`circuit-edit`·`circuit-diagnostics`, `catalog-*`의 모델·예제.
- WebAssembly 크기: 약 2.44 MB → 2.58 MB.

## 1.63.19 기능 목록 62번: Rust 마이그레이션 4단계 — 크기 조절·보드 이동/회전·표면 제거

- **옮긴 것**: Rust `edit.rs` ← `resize.js`(`resize_object`, `resize_frame`, `resize_from_handle`), `surface-move.js`(`rotate_board`, `rotate_devboard`, `move_surface`), `surfaces.js`(`remove_surface`).
- **주고받는 것**: JavaScript 층은 프로젝트에서 부품의 종류·자리·크기·붙은 곳(`partsView`), 표면, 전선의 양 끝과 꺾임점만 보낸다. Rust는 "무엇이 어떻게 바뀌는지"를 답한다 — 크기 조절은 `{children: [{index, fields, x, y}], fields, x, y, rotation?}`, 이동·회전은 여기에 `wires: [{index, points}]`. JavaScript 층이 그 답을 프로젝트 객체에 적용한다(`resize-apply.js`의 `applyResize`).
- **도중에 멈추는 경우**: 전의 JavaScript는 프로젝트를 바꾸다가 읽을 수 없는 값을 만나면 그 자리에서 멈췄다(앞의 것은 이미 바뀜). Rust는 답에 `error`를 함께 넣고, JavaScript 층이 거기까지 적용한 뒤 던진다 — 호출 뒤의 프로젝트가 전과 같다.
- 주 보드의 크기(`BOARD`)는 편집 중인 보드에 따라 달라지므로 JavaScript 층이 Rust로 넘긴다.
- JavaScript에 남긴 것: 답을 적용하는 코드, `resizeFrame`의 `point` 함수(조절점을 그릴 때의 좌표 변환), `showSurface`·`surfacePresent`, `removeSurface`의 표면 숨김과 Docs 연결 거르기.
- 화면 코드로 남기는 것(정함): `wire-path.js`(전선의 SVG 경로 글을 만드는 그리기 코드)와 `wire-draft.js`(그리는 중인 전선의 상태).
- `stm32-boards.js`는 실행 드라이버(`Stm32Driver`)와 한 파일이라 7단계(세션)에서 옮긴다.
- 4단계에서 남은 것: 프로젝트의 부품 목록으로 찾는 조회(`pins.js`의 `endpointInfo` 등)와 `circuit-topology`·`engine`(회로를 Rust에 올려 두는 구조), `wire-router`·`wire-ends`·`circuit-edit`·`circuit-diagnostics`, `catalog-*`의 모델·예제.
- WebAssembly 크기: 약 2.41 MB → 2.44 MB.

## 1.63.18 기능 목록 62번: Rust 마이그레이션 4단계 — 프로젝트 도구

- **옮긴 것**: Rust `ptools.rs` ← `code-reset.js`(`reset_main_code`: main.c를 프로젝트 종류별 시작 코드로), `board-reset.js`(`reset_board_configuration`), `firmware-import.js`(`import_firmware`: .ioc·main.c·소스·시작 코드·링커 스크립트 가져오기, .ioc만이면 main.c 다시 생성), `ioc-circuit.js`(`suggest_circuit`: Pinout에서 첫 회로 제안, `circuit_parts`: 그 부품과 전선), `ra-usb-descriptor.js`(디스크립터 글은 `data/usb_descriptor.json`, `usb_descriptor_missing`).
- 다섯 JavaScript 파일은 같은 export로 Rust를 한 번 부르는 층이다. 프로젝트는 JavaScript가 가진 그대로 보낸다(`rustExact`).
- **편집 중인 보드**: `suggestCircuit`·`buildCircuit`은 편집 중인 보드의 헤더 핀을 쓴다(`boardPin`). `pins.js`에 `activeBoard()`(`setActiveBoard`가 받은 id)를 두고 JavaScript 층이 그 id를 Rust로 넘긴다.
- JavaScript에 남긴 것: `buildCircuit`이 만든 부품을 브레드보드에 놓고 배선하는 호출(`arrangeExampleOnBreadboards(physicalExample(p))` — 예제 배치 엔진은 8단계), `addUsbDescriptor`가 프로젝트 객체에 파일을 더하는 두 줄.
- 자료 글을 Rust에 둘 때: `include_str!`은 줄 끝을 바꾸지 않으므로, Windows에서 CRLF로 내려받아지는 `.txt` 대신 `.json`(저장소 설정 `eol=lf`)에 넣는다.
- 4단계에서 남은 것: 프로젝트의 부품 목록으로 찾는 조회(`pins.js`의 `endpointInfo` 등)와 `circuit-topology`·`engine`(회로를 Rust에 올려 두는 구조), `wire-router`·`wire-ends`·`resize`·`surface-move`·`surfaces`·`circuit-edit`·`circuit-diagnostics`, `stm32-boards`, `catalog-*`의 모델·예제.
- WebAssembly 크기: 약 2.31 MB → 2.41 MB.

## 1.63.17 기능 목록 62번: Rust 마이그레이션 4단계 — 프로젝트 검사와 빈 프로젝트

- **옮긴 것**: Rust `project.rs` ← `project.js`(27 KB → 호출 층 2 KB). `validate_project`(프로젝트를 열거나 붙여 넣거나 고칠 때마다 거치는 검사: 부품·전선·표면·핀 설정·소스·시뮬레이션·디버그·장치 Docs·데이터 플래시, 버전 1 파일 옮기기, ZS-042 핀 옮기기, 추가 STM32 보드를 프로젝트 하나로 검사), `blank_project`·`example_project`·`start_project`·`project_for_board`(빈 프로젝트), `strip_unsupported_boards`·`removed_boards_message`(지원이 끝난 보드 빼기와 안내문), `has_board_changes`.
- 검사가 쓰는 작은 검사도 `project.rs`에 있다: `validate_noise`(signals.js), `valid_card_image`(sdcard.js), `valid_camera_image`(camera.js), `validate_data_flash`(ra-data-flash.js). 그 JavaScript 모듈들의 같은 함수는 아직 그대로이며, 그 모듈이 옮겨질 때 Rust 것을 쓰도록 바꾼다.
- **한 번의 호출**: 전에는 JavaScript가 검사하면서 핀 설정 검사·소스 줄 끝 정리·이름 충돌 검사마다 Rust를 따로 불렀다. 지금은 프로젝트를 JavaScript가 가진 그대로(`rustExact`: undefined와 숫자가 아닌 값을 없는 값·null과 구분) 한 번 보내고 깨끗한 사본을 받는다. 그래서 같은 입력을 같은 문구로 거절한다.
- `stripUnsupportedBoards`는 뺀 것이 없으면 받은 객체를 그대로 돌려준다(전과 같음; Rust는 `{removed: null}`만 답한다).
- 새 프로젝트의 main.c에서 생성기의 UART 인사말 두 줄을 빼는 일은 정규식 대신 줄 비교로 한다. `normalize_text`는 \r이 없는 글을 한 번만 복사한다.
- `place.rs`의 `hole_exists`(내장 브레드보드가 숨겨졌으면 그 구멍은 없다)·`hole_place`를 프로젝트 검사가 쓴다.
- 시간(이 PC, 검사 한 번): 빈 프로젝트 0.26 → 0.29 ms, 가장 큰 예제(24 KB) 0.19 → 0.20 ms, 소스 1 MB(파일 40개) 9.1 → 11.4 ms, hasBoardChanges 5.5 → 5.0 ms. 소스가 큰 프로젝트에서 느려진 것은 프로젝트 전체를 JSON 값으로 만드는 비용이다(61번에서 다룬다).
- 4단계에서 남은 것: 프로젝트의 부품 목록으로 찾는 조회(`pins.js`의 `endpointInfo` 등)와 `circuit-topology`·`engine`(회로를 Rust에 올려 두는 구조 — 계획 문서의 설계 메모), `wire-router`·`wire-ends`·`circuit-edit`·`circuit-diagnostics`, `catalog-*`의 모델·예제.
- WebAssembly 크기: 약 2.18 MB → 2.31 MB.

## 1.63.16 기능 목록 62번: Rust 마이그레이션 4단계 — 추가 보드 부품

- **옮긴 것**: Rust `devboards.rs` ← `devboards.js`. `devboard_model_pins`(보드 부품의 핀 목록: 헤더 핀을 보드 중심 기준으로, 내장 LED·버튼·ST-LINK·열린 브리지 안내 포함), `devboard_net`(핀이 속한 넷), `devboard_part_pins`(돌리고 키운 보드의 핀 자리와 이름), `devboard_bounds`, `devboard_next_name`, 표(`devboard_tables`).
- `devboards.js`는 전처럼 보드 부품별(WeakMap)로 답을 기억한다. 모델의 핀 목록은 처음 쓸 때 만들며 그때의 `BOARD` 크기를 Rust로 넘긴다(옮기기 전과 같은 시점).
- JavaScript에 남긴 것: `updateDevboardSvg`(화면 그리기), `devboardPinInfo`(기억해 둔 목록에서 찾기), `removeDevboard`(전선·부품 목록 거르기), 모델 객체를 조립하는 부분.
- 4단계에서 남은 것: `project.js`(프로젝트 검사), 프로젝트의 부품 목록으로 찾는 조회(`pins.js`의 `endpointInfo` 등)와 `circuit-topology`·`engine`(회로를 Rust에 올려 두는 구조 — 계획 문서의 설계 메모), `wire-router`·`wire-ends`·`circuit-edit`·`circuit-diagnostics`, `catalog-*`의 모델·예제.
- WebAssembly 크기: 약 2.16 MB → 2.18 MB.

## 1.63.15 기능 목록 62번: Rust 마이그레이션 4단계 — 꽂을 자리 찾기, 브레드보드 이동

- **옮긴 것**: Rust `place.rs` ← `placement.js`·`breadboards.js`. `find_mount`(부품의 다리를 빈 구멍에 꽂을 자리), `occupied_holes`, `breadboard_bounds`, `new_breadboard_fields`, `move_breadboard`, `remove_breadboard`.
- **프로젝트를 고치는 함수의 방식**: Rust는 "무엇이 어떻게 바뀌는지"를 답하고(부품의 번호와 새 자리, 또는 새 붙은 곳; 남는 전선) JavaScript 층이 프로젝트의 객체에 적용한다(`moveBreadboard`, `removeBreadboard`, `applyMount`).
- **`partView(p)`(components.js)**: 부품에서 Rust가 읽는 속성(id, type, name, variant, 자리·회전·크기·기울기, span, electricalPins, 붙은 곳)만 추린 것. 프로젝트의 부품 목록을 Rust로 보낼 때 쓴다. 값이 없는 속성은 넣지 않는다.
- **`jsmath::hypot_fast`**: 호스트를 부르지 않는 `hypot`(V8과 같은 방법: 큰 쪽으로 나눈 뒤 Kahan 보정 합). `tests/unit/js-math.test.js`가 `Math.hypot`과 60만여 건을 대조한다. 거리를 아주 많이 구하는 곳에 쓴다.
- 시간(끄는 동안의 `findMount` 한 번): 부품 30개에서 0.11 → 0.27 ms, 브레드보드 부품 3개가 있으면 0.51 → 0.30 ms. 남은 비용은 계산이 아니라 부품 목록을 JSON에서 값으로 만드는 할당(부품당 약 4 µs)이다. 61번(최적화)에서 줄일 곳: 부품 목록을 serde_json::Value 대신 정해진 구조체로 읽거나, 회로를 Rust에 올려 두는 구조(계획 문서의 설계 메모)로 가면 없어진다.
- WebAssembly 크기: 약 2.12 MB → 2.16 MB.

## 1.63.14 기능 목록 62번: Rust 마이그레이션 4단계 — 좌표·행렬 계산, 소수 읽기·찍기

- **옮긴 것**: Rust `geom.rs` ← `geometry.js`. 크기 표(`geometry_tables`: BOARD, BB, FULL_BB, MIN_SCALE, MAX_SCALE), 숫자 export `stm_geom_matrix`·`stm_geom_vector`·`stm_geom_part_vector`·`stm_geom_inverse`·`stm_geom_multiply`·`stm_geom_surface_point`·`stm_geom_surface_bounds`(답이 여러 숫자면 첫 값을 돌려주고 나머지는 바로 뒤에 `stm_geom_1`~`3`으로 읽는다), `valid_scale`·`scale_fields`·`matrix_fields`.
- JavaScript에 남긴 것: SVG transform 글(`scaleTransform`, `partTransform`, `surfaceTransform`), 한 줄 조회(`scaleOf`·`scaleXOf`·`scaleYOf`, `surfaceOrigin`), 제자리 수정(`assignScale`). `BOARD`·`BB`·`FULL_BB`는 고칠 수 있는 복사본이다(`pins.js`의 `setActiveBoard`가 `BOARD`의 크기를 바꾼다).
- **`serde_json`의 `float_roundtrip`을 켰다**: 기본 설정은 소수를 읽을 때 마지막 자리가 어긋날 수 있다(`matrixFields` 비교에서 1e-31 수준 차이로 드러남). 이제 JSON으로 받은 숫자가 JavaScript의 값과 정확히 같다.
- **`mcu::js_number`를 JavaScript의 숫자 찍기와 같게** 고쳤다: 1e21 이상·1e-7 미만은 지수 표기(`1e+21`, `2.5e-9`). 전에는 그 범위에서 다르게 찍혔다(설정값이 그 범위에 드는 일은 없었다).
- `jsmath.rs`에 `atan`·`atan2`·`hypot` 추가.
- **`pins.rs` ← `pins.js`의 표**: 보드 헤더 핀(NUCLEO-64와 F103의 신호 차이, FPB-RA6E1), 열린 솔더 브리지, 보드 크기, GPIO 목록, 브레드보드 구멍(400·830홀)을 `pin_tables`로 주고, 브레드보드 부품의 구멍 좌표는 `breadboard_places`가 x, y 숫자 목록으로 준다. `pins.js`에는 실행 중 바뀌는 것(`PINS`·`GPIO_PINS`, `PIN_BY_ID`·`HOLE_BY_ID`, `setActiveBoard`)과 프로젝트의 부품 목록으로 찾는 조회(`endpointInfo`, `holeInfo`, `endpoints`, `circuitHoles`, `boardPin`, `searchPins`, `bridgeNote`)가 남아 있다 — 회로를 Rust에 올려 두는 구조와 함께 옮긴다.
- 숫자를 옮길 때 지킬 것과 남은 4단계 모듈(`pins`, 회로 풀이)의 설계 메모를 [RUST-MIGRATION-PLAN.md](docs/RUST-MIGRATION-PLAN.md)에 적었다.
- WebAssembly 크기: 약 2.05 MB → 2.09 MB.

## 1.63.13 기능 목록 62번: Rust 마이그레이션 4단계 — 부품 정의와 단자 위치

- **옮긴 것**: Rust `parts.rs` ← `components.js`. 부품 표(`part_tables`: PART_DEFS, TWO_PIN_TYPES, MULTI_PIN_TYPES, LCD_LABELS, WIRE_COLORS; 기본 부품 13종의 정의는 `data/basic_parts.json`), `part_shape`(단자 키, 자기 좌표, 작업 공간 좌표, 직접 배선·꽂는 단자를 한 번에), `part_terminal_label`, `part_lead_span`, `part_physical_pins`, 숫자 export `stm_rotate`·`stm_rotate_y`·`stm_normalize_angle`.
- **그릴 때마다 불리는 함수의 방식 — 부품별 기억**: `terminalKeys`·`localTerminals`·`nominalTerminals`·`wiredKeys`·`pluggedKeys`는 `components.js`의 `shape(p)`가 부품 객체별(WeakMap)로 Rust의 답을 기억하고, 부품의 type·x·y·rotation·scale·scaleX·scaleY·skewX·span·electricalPins가 바뀌면 다시 묻는다. 호출자에게는 늘 새 복사본을 준다. 부품의 단자에 영향을 주는 속성을 새로 만들면 이 열쇠에도 넣어야 한다.
- 좌표는 Rust가 x, y 숫자 목록으로 보내고(`at`: 그 좌표가 속한 단자 키) JavaScript 층이 `{key, x, y}`로 만든다. 단자마다 객체를 만들어 보내는 것은 WebAssembly 안에서 할당이 많아 2~3배 느렸다.
- `jsmath.rs`에 `sin`·`cos`·`tan` 추가(호스트의 `Math`). 좌표가 마지막 자리까지 전과 같다.
- JavaScript에 남긴 것: `attachments`(여러 핀 부품은 `p.attachments` 객체를 그대로 돌려줌), `detachPart`·`assignAttachments`(부품을 제자리에서 고침).
- 시간(부품 48개): 다시 그리기 0.090 → 0.030 ms, 끌기 0.067 → 0.088 ms, 부품 객체가 전부 새것일 때 0.052 → 1.67 ms(프로젝트를 읽은 직후 한 번; Rust 호출 하나에 15~30 µs). 61번(최적화)에서 줄일 곳으로 적어 둔다.
- WebAssembly 크기: 약 2.02 MB → 2.05 MB.

## 1.63.12 기능 목록 62번: Rust 마이그레이션 4단계 — 보드·장치 정의·부품 카탈로그 표, 호스트 Math

- **옮긴 것**
  - Rust `boards.rs` ← `boards.js`: 보드 표와 검색(`search_boards`). NFKC 정규화는 JavaScript 층이 해서 넘긴다(문자열 기본 기능).
  - Rust `devdefs.rs` ← `device-defs.js`: 장치 정의 표(`data/device_defs.json`), LDR·NTC 저항 계산.
  - Rust `catalog.rs` ← `catalog-defs.js`, `device-catalog-data.js`, `part-datasheets.js`, `l298n.js`·`wireless.js`의 표: 자료 표 5개(`data/*.json`)와 파생 표(`CATALOG_BY_TYPE`, `CATALOG_TWO_PIN`, `CATALOG_DEFS` — 패키지 크기·핀 자리 계산 `catalog_geometry` 포함), `catalog_map`.
- **자료 표는 `rust/stm-core/src/data/*.json`**: JavaScript 모듈의 표를 도구(구현 세션의 `data-extract.mjs`)로 그대로 뽑았다. 부품·장치 자료를 고칠 때는 이 JSON을 고친다. JavaScript는 `src/catalog-tables.js`가 `catalog_tables`를 한 번 읽어 여러 모듈에 나눠 준다. 표는 모두 얼어 있다.
- **`jsmath.rs` — 초월 함수는 호스트의 `Math`**: Rust의 `powf`는 V8의 `Math.pow`와 마지막 자리가 다를 때가 있다(LDR 저항 약 7,000건 중 190건). 옮긴 코드의 숫자가 전과 같도록 WebAssembly가 `Math.pow`·`Math.exp`를 가져와 쓴다(`src/rust-core.js`가 인스턴스를 만들 때 `{math: {pow, exp}}`를 넘김). 숫자 코드를 옮길 때 초월 함수는 `jsmath`의 것을 쓰고, 필요한 함수는 여기에 더한다. cargo test(네이티브)에서는 Rust 것을 쓴다.
- **`rustNumber(name)`(src/rust-core.js)**: 숫자만 오가는 export `stm_<name>`을 꺼낸다(JSON 없음). `ldrResistance`·`ntcResistance`가 처음 쓴다 — 회로를 풀 때마다 불리는 함수의 방식.
- JavaScript에 남긴 한 줄 조회: `getBoard`·`projectBoard`·`boardForFamily`(표의 객체를 그대로 돌려줌), `answersI2c`, `catalogName`·`catalogType`·`isWiredContact`·`datasheetLine`.
- `l298n.js`의 함수(`l298State` 등)와 `wireless.js`의 클래스는 그대로다(회로 풀이·세션 단계에서 옮긴다).
- WebAssembly 크기: 약 1.84 MB → 2.02 MB.

## 1.63.11 기능 목록 62번: Rust 마이그레이션 4단계 시작 — 고친 생성 파일의 재생성 처리

- **옮긴 것**: Rust `overrides.rs` ← `project-overrides.js`. `regenerate_overrides`(고친 생성 파일마다 keep / drop / 새 글과 사라지는 줄 보고), `generation_plan`, `generator_texts`, `generated_main`, `override_arm_only`·`override_regenerated`·`override_file_kind`, `override_lost_lines`.
- 생성 글 만들기(`buildenv`, `pfiles`), USER CODE 구역 유지(`regen::keep_user_code`), 정렬(`cformat`)이 모두 Rust에 있어 한 번의 호출 안에서 끝난다. JavaScript 층은 프로젝트에서 main.c 글, 파일의 이름·글·origin·base, Pinout 설정만 넘기고 답을 프로젝트의 파일 객체에 적용한다(손대지 않은 파일은 같은 객체).
- JavaScript에 남긴 것: `USER_SECTION` 정규식 상수(역참조 `\2`를 쓰는 패턴, 화면 코드가 씀), 한 줄 조회 `overrides`·`editedLabel`(Set을 받음).
- USER CODE 구역 찾기는 Rust에서 정규식 없이 손으로 썼다(regex-lite에는 역참조가 없다): BEGIN 주석의 이름을 짧은 것부터 보며 같은 이름의 END 주석이 뒤에 있는지 찾는다.
- **4단계의 순서를 바꿨다**: `project`·`components`·`pins`·`engine`은 7·8단계로 잡았던 자료 모듈에 기댄다. 단계 번호가 아니라 의존 순서(잎 모듈부터)로 옮긴다. 호출 방식은 계획 문서의 "4단계부터의 경계" 절.
- WebAssembly 크기: 약 1.82 MB → 1.84 MB.

## 1.63.10 기능 목록 62번: Rust 마이그레이션 3단계 — RA 생성기

- **옮긴 것**: Rust `ragen.rs` ← `ra-generator.js`. `ra_instances`(hal_data.c가 정의하는 FSP 인스턴스), `ra_vectors`(벡터 배정), `ra_generate_files`(ra_cfg·ra_gen·script의 파일 전체), `ra_pin_cfg_word`, `ra_sci_baud`, `ra_usb_clock`, `ra_pclka`, `ra_io_name`, `ra_hal_entry`.
- **글 템플릿은 `ragen_text.rs`**: 생성 파일의 본문 85개를 상수로 두고, 구멍을 `⟦t.name⟧`(값의 경로)·`⟦#0⟧`(계산한 글)으로 적었다. `ragen.rs`의 `fill(템플릿, 값들, 구멍들)`이 채운다. 생성 파일의 글을 고칠 때는 `ragen_text.rs`의 해당 상수를 고친다.
- 템플릿은 손으로 옮겨 적지 않고 JavaScript의 템플릿 리터럴에서 도구로 뽑았다(구현 세션의 `tpl-extract.mjs`: acorn으로 큰 템플릿 리터럴을 찾아 Rust 상수와 "계산식만 남긴 뼈대"를 만든다). 다른 생성기를 옮길 때도 같은 방법을 쓴다.
- 3단계에서 옮길 모듈은 끝났다. `ra-usb-descriptor`·`ioc-circuit`·`firmware-import`는 4단계(프로젝트·회로), `ra-lpm`·`ra-data-flash`는 5단계(에뮬레이터)에서 옮긴다.
- WebAssembly 크기: 약 1.62 MB → 1.82 MB.

## 1.63.9 기능 목록 62번: Rust 마이그레이션 3단계 — RA 설정

- **옮긴 것**: Rust `raconfig.rs` ← `ra-config.js`. 표 52개(`ra_tables`), `validate_ra_mcu`(핀·스택·클록·BSP 검사), 속도·카운트 계산(`ra_spi_bitrate`, `ra_sci_spi_bitrate`, `ra_iic_clock`, `ra_agt_counts`, `ra_gpt_counts`, `ra_can_timing`, `ra_clock_hz`), 이름 검사, OFS0, 워치독 시간, LPM 마스크, ELC 이벤트, PSEL.
- `ra-config.js`는 같은 export로 Rust를 부르는 층이다. `isRaFamily`·`raFamily`는 표를 읽는 한 줄이라 JavaScript에 남겼다(실행 중 자주 불림).
- **`rustExact`(src/rust-core.js)**: JSON은 NaN·Infinity·undefined를 실어 나르지 못해 null과 구별이 안 된다. RA 설정 검사는 "숫자가 아닌 값은 거절, 없는 값은 기본값"으로 갈리므로 이 값들을 `{"\u0001nf": "NaN"}` 꼴로 보내고 받는다(`sealed`가 싸고 Rust의 `raconfig::NF`가 읽는다). 값이 undefined인 속성은 없는 속성으로 보되, undefined인 핀·스택 항목은 목록에 남겨 거절한다(옮기기 전 동작).
- 이름·숫자만 받는 함수(`raPinName`, `raPortBit`, `raPsel`, `raDsPin`, `raIrqName`, `raElcEventName`, `raNameProblem`)는 `rustPure`로 한 번만 묻는다. 답이 객체면 얼어 있다(`raPortBit`의 답을 고치면 안 됨).
- `lib.rs`에 `recursion_limit = "512"`(표를 만드는 json! 매크로가 깊다).
- WebAssembly 크기: 약 1.42 MB → 1.62 MB.

## 1.63.8 기능 목록 62번: Rust 마이그레이션 3단계 — .ioc 내보내기, 빌드 환경

- **옮긴 것**(JavaScript 파일은 같은 export로 Rust를 부르는 층으로 남음):
  - Rust `iocout.rs` ← `ioc-export.js`: `export_ioc`, `unexported_pins`. 키를 처음 넣은 순서로 모으고(같은 키를 다시 넣으면 자리는 그대로) 글자 순으로 정렬해 Java-properties 방식으로 이스케이프한다.
  - Rust `buildenv.rs` ← `build-environment.js`: `prefix_of`, `startup_of`, `hal_modules`, `linker_name`, `linker_script`, `main_header`, `build_environment`. 주석과 `#if 0` 블록을 뺀 소스에서 사용자가 정의한 핸들러를 찾는 것(`strip_c`, `live_lines`, `defines`)을 정규식 없이 손으로 썼다.
- `build-environment.js`의 JavaScript 층은 프로젝트에서 main.c 글, 파일 이름·글, Pinout 설정만 Rust로 넘긴다(회로 등 나머지는 넘기지 않음).
- 옮기기 전 코드의 특이 동작을 그대로 둔 것: CRLF로 끝나는 `#if 0` 줄은 지시문으로 보지 않는다(JavaScript 정규식의 `.`이 CR에서 멈추던 것).
- 그대로 두지 않은 것: 계열 이름이 `constructor`·`toString` 같은 객체 기본 속성 이름일 때 표 조회가 함수를 돌려주던 동작(실제 설정에는 없는 값).
- `ioc-circuit.js`와 `firmware-import.js`는 4단계(프로젝트·회로)로 옮겼다.
- WebAssembly 크기: 약 1.27 MB → 1.42 MB.

## 1.63.7 기능 목록 62번: Rust 마이그레이션 3단계 — 주변장치별 파일, generateHal, .ioc 가져오기

- **옮긴 것**(JavaScript 파일은 같은 export로 Rust를 부르는 층으로 남음):
  - Rust `pfiles.rs` ← `peripheral-files.js`와 `mcu-config.js`의 `generateHal`: `split_main`, `peripheral_files`, `generate_split_main`, `generated_sources`, `generate_hal`(검사 → 문제 목록 → 생성 → 설정에 따라 나누기를 Rust 안에서 한 번에).
  - Rust `ioc.rs` ← `mcu-config.js`의 `importIoc`·`evalIocNumber`·`userPins`·`consoleUart`. .ioc의 숫자 읽기와 알림 순서를 Rust 안에서 처리한다(`filled`가 `mcu::NUMBER` 자리를 키 순서대로 채움).
- `mcu-config.js`는 이제 전부 Rust를 부르는 층이다. `halFiles`·`userPins`·`consoleUart`는 받은 객체의 파일·핀·주변장치 객체를 그대로 쓰도록 JavaScript 층이 Rust의 답(생성 파일·이름·순서)을 적용한다.
- serde_json의 순서 보존 Map에서 키를 지울 때는 `shift_remove`를 쓴다(`remove`는 마지막 키를 그 자리로 옮겨 순서가 바뀐다).
- WebAssembly 크기: 약 1.14 MB → 1.27 MB.

## 1.63.6 기능 목록 62번: Rust 마이그레이션 3단계 시작 — HAL 생성기, Pinout 설정 검사

- **옮긴 것**(JavaScript 파일은 같은 export로 Rust를 부르는 층으로 남음):
  - Rust `halgen.rs` ← `hal-generator.js`: `generate_main`(핸들, `main`, `SystemClock_Config`, `MX_GPIO_Init`, `MX_DMA_Init`, 주변장치별 `MX_*_Init`, 인터럽트 핸들러, 콜백, printf 연결), `stdio_uart`, `clock_plan`·`clock_plan_f1`, `adc_sampling_macro`.
  - Rust `mcuconfig.rs` ← `mcu-config.js`의 표와 `validateMcu`·`configProblems`·`pinFunctions`·`irqForPin`·`dmaPeripheral`·`dmaDirection`·`defaultMcu`. RTC·DAC·워치독·ADC 그룹·클록 트리 검사는 Rust 안에서 바로 부른다.
- **값을 글자로**: 생성기는 설정 값을 JavaScript 템플릿이 쓰던 대로 글자로 바꾼다(`mcu::js_display`, `js_number`). 없는 값은 전처럼 `undefined`로 찍힌다.
- **아직 JavaScript인 것**: `mcu-config.js`의 `importIoc`·`evalIocNumber`·`userPins`·`consoleUart`·`generateHal`. 옮긴 함수 위에서 돌고, 결과가 전과 같은 것을 비교로 확인했다. 다음에 옮긴다.
- **달라진 점**: 검사되지 않은 설정(구역이 없거나 값의 종류가 다른 것)에서 JavaScript가 TypeError로 멈추던 곳은 오류로 멈추되 문구가 다르다. 계열에 없는 주변장치가 켜진 설정으로 main.c를 만들면 "…에 없는 주변장치입니다" 오류가 난다. 타이머 클록이 숫자가 아닌 글자면 전에는 숫자로 바꿔 계산했고 지금은 오류다(검사를 거친 설정에는 없는 값).
- WebAssembly 크기: 약 0.92 MB → 1.14 MB.

## 1.63.5 기능 목록 62번: Rust 마이그레이션 2단계 — C 소스 도구

- **옮긴 모듈**(JavaScript 파일은 같은 export로 Rust를 부르는 층으로 남음):
  - Rust `cformat.rs` ← `c-format.js`: `scan`, `format_c`, `split_statements`, `format_code`, `reindent_c`, `block_range`.
  - Rust `csymbols.rs` ← `c-symbols.js`, `c-struct-fields.js`: `c_symbols`(개요·정의로 이동), `outline_label`, `pick_definitions`, `struct_fields`, `inline_struct_fields`, `declared_type`, `access_chain`.
  - Rust `csedit.rs` ← `c-source-edit.js`의 `maskC`·`cFunctions`·`insertMainHooks`·`replaceIdentifiers`·`checksum`, `source-files.js`(이름 규칙, include 해석, 파일 추가·이름 변경·삭제), `irq-handlers.js`(`irq_handlers`, `handler_text`).
- **JavaScript처럼 동작하게 하는 도우미** `jsre.rs`:
  - 정규식은 `regex-lite`(Cargo 의존성 추가). `\w`·`\d`·`\b`가 ASCII라 JavaScript(u 플래그 없음)와 같고, `\s`만 달라 JavaScript의 공백 집합으로 바꿔 컴파일한다(`re`, `js_re!`). 앞을 내다보는 `(?=…)`는 없어서, 그 글자를 묶음으로 잡고 다음 탐색을 그 앞에서 잇는다.
  - `Text`: 문자열을 UTF-16 단위로 다룬다. 단위마다 ASCII 한 바이트인 대역 문자열(`proxy`)에서 찾고(바이트 오프셋 = JavaScript 오프셋), 실제 글자는 원문에서 꺼낸다(`slice`). 편집기에 돌려주는 줄·열과 `cFunctions`의 `start`·`end`·`open`이 JavaScript 때와 같다.
- **`cFunctions`의 두 가지 동작**: JavaScript의 정규식은 `#if (X == 1)` 줄 바로 아래의 함수를 `if (…) … name(…) {` 한 덩어리로 잡고 건너뛴다. 예전부터 Rust에 있던 `csource::c_functions`(다시 생성 `regen.rs`가 씀, 1.61.1~)는 그 함수를 찾는다. JavaScript였던 호출 쪽은 전과 같아야 하므로 `c_functions_as_javascript`를 따로 두었고, `regen.rs`가 쓰는 쪽은 그대로다.
- **그대로 둔 것**: `SOURCE_PATH`는 전처럼 RegExp다(패턴 글자는 Rust에서 온다). `sourceFiles(project)`는 파일 객체를 그대로 돌려주는 접근자라 JavaScript 층에 있다.
- **달라진 점**: `replaceIdentifiers`가 mapping에 없는 `constructor`·`toString` 같은 이름을 그대로 둔다(전에는 JavaScript 내장 함수의 글자로 바뀌는 오류가 있었다). 문자열이 아닌 값을 소스로 넘기면 나는 TypeError의 문구가 다르다.
- **뒤로 미룬 것**: `parser`, `c-types`, `c-expression-type`, `hal-source`, `c-inline`, `irq-duplicates`는 인터프리터의 앞 단계다. 실행 중 연산마다 불리므로(`arithmetic`, `convert`) 인터프리터(6단계)와 함께 옮긴다.
- WebAssembly 크기: 약 0.72 MB → 0.92 MB.

## 1.63.4 기능 목록 62번: Rust 마이그레이션 1단계 완료 — 핀·주변장치 설정 계산

- **옮긴 모듈**(JavaScript 파일은 같은 export로 Rust를 부르는 층으로 남음):
  - Rust `periph.rs` ← `timer-config.js`, `serial-config.js`, `bus-config.js`, `gpio-config.js`, `mcu-defaults.js`: 타이머(경로·IRQ 이름·AF·ARR 폭·기본값), UART(경로·핸들·AF, `assign_serial_pin`, `set_serial_enabled`), I2C/SPI(경로·AF·IRQ), GPIO 표(`gpio_mode`, `default_speed`, `signal_name`).
  - Rust `mcu.rs` ← `mcu-family.js`, `nvic-config.js`, `adc-config.js`, `dac-config.js`, `wdg-config.js`, `rtc-config.js`: 두 계열의 프로필, `remap_for`, NVIC(`irq_available`, `nvic_problems` 등), ADC 정규 그룹, DAC, IWDG·WWDG, RTC — 검사, 문제 문구, `MX_*_Init` 줄, .ioc 읽기.
- **호출 방식** `rust-core.js`: 옮긴 모듈의 함수는 인수를 순서대로 넘긴다 — `rustFn(name, ...args)`. dispatch가 모르는 이름이고 인수가 배열이면 `periph::call` → `mcu::call`이 받는다(JSON 객체를 받는 기존 dispatch 이름은 그대로).
  - `rustPure(name)`: 인수만으로 답이 정해지는 함수(이름·표 조회)는 한 번 물은 답을 기억한다. 생성과 실행 중에 핀마다 불리기 때문이다. 답이 객체면 얼린다.
  - `rustTable(name)`: 표를 모듈을 읽을 때 한 번 받아 얼린다.
  - `withNumbers(value, number)`: .ioc의 숫자는 부르는 쪽의 읽기 함수가 읽는다(읽지 못한 값의 경고 순서 유지). Rust가 `{"\u0001number": [raw, fallback]}`로 자리를 표시해 돌려주고, 키 순서대로 채운다.
- **키 순서**: serde_json의 `preserve_order`를 켰다(Cargo.toml) — JSON 객체가 키를 넣은 순서를 지킨다. 프로젝트 파일과 생성 코드가 그 순서를 따른다.
- **그대로 둔 것**: 받은 설정을 그 자리에서 바꾸는 함수(`assignSerialPin`, `validateAdcGroup`, `adcGroupFromIoc`)는 JavaScript 층이 Rust의 답을 받은 객체에 반영한다(바뀌지 않은 핀의 객체는 그대로). 프로필의 `timerMax`·`clock.valid`는 전처럼 함수다. 필드 하나를 읽는 접근자(`nvicGroup`, `tickPriority`, `adcConversions`, `pinSpeed`)는 JavaScript 층에 있다.
- **달라진 점**: 표와 프로필이 얼린 객체다. 지원하지 않는 MCU 계열을 넘기면 TypeError 대신 "지원하지 않는 MCU입니다" 오류가 난다. 검증 전 값에서 계산이 NaN이 되는 경우 일부는 경계(JSON)에서 null을 거쳐 NaN으로 되돌린다(`orNaN`).
- **비교 시험**: `tests/unit/moved-to-rust.test.js`가 `tests/fixtures/moved/*.json`(옮기기 전 JavaScript의 답)과 지금 답을 값·키 순서·오류 문구·바뀐 인수·숫자 읽기 순서까지 비교한다. 다음 묶음부터 기록 파일만 더하면 된다.
- WebAssembly 크기: 약 0.43 MB → 0.72 MB.

## 1.63.3 기능 목록 62번: Rust 마이그레이션 시작 — 클록 트리(1단계)

- **결정**(사용자, 2026-11-26): 화면과 Electron은 그대로 두고 화면이 아닌 로직을 모두 Rust(`rust/stm-core`, WebAssembly)로 옮긴다. 모듈별로 옮기며 계속 게시한다. 순서(9단계)와 상태는 [docs/RUST-MIGRATION-PLAN.md](docs/RUST-MIGRATION-PLAN.md).
- **옮기는 방법**: 옮긴 모듈의 JavaScript 파일은 같은 이름의 export로 Rust를 부르는 얇은 파일로 남긴다(부르는 쪽과 시험은 그대로).
- **이번에 옮긴 것**: Clock Configuration 계산 `src/clock-tree.js` → Rust `clock.rs` — `tables`(HSI·HSE·분주 목록·CubeMX 한계), `default_tree`, `tree_from_timer_hz`, `frequencies`, `flash_latency`·`needs_over_drive`, `problems`·`adc_problem`(붉은 표시의 문구), `validate`, `tree_from_ioc`. dispatch `clock_tables`·`clock_default_tree`·`clock_tree_from_timer_hz`·`clock_frequencies`·`clock_flash`·`clock_problems`·`clock_validate`·`clock_tree_from_ioc`.
- **JavaScript 쪽** `clock-tree.js`: export 이름은 그대로다(`HSI_HZ`·`LIMITS` 등 표는 모듈을 읽을 때 Rust에서 받아 얼린다). Rust가 정렬된 키로 답하므로 트리의 키 순서를 프로젝트 파일의 순서로 되돌리고(`ordered`), 인터프리터가 같은 트리의 주파수를 반복해 묻는 것은 계열·트리별로 기억한다(256개까지).
- **비교 시험**: `tests/unit/clock-tree-recorded.test.js`가 1.63.2의 JavaScript가 낸 답 755건(`tests/fixtures/clock-tree-1.63.2.json`)과 지금 답을 값·키 순서·오류 문구까지 비교한다(기능 목록 63번 ③, 기준과 점검표는 [docs/REGRESSION-CHECKS.md](docs/REGRESSION-CHECKS.md)).
- **달라진 점**: 검증하지 않은 트리(예: PLLM 0)의 주파수가 NaN·Infinity 대신 null로 온다(JSON). 검증된 트리의 값과 오류·경고 문구는 같다. 표(`LIMITS` 등)는 얼린 객체다.
- 작업 트리: 임시 폴더의 작업 트리가 Windows 정리로 지워져(`.git` 파일과 스크립트), 구현 세션의 작업 트리를 `%LOCALAPPDATA%\STM-Simulator-Tools\wt-rust`로 옮겼다(`node_modules`는 주 체크아웃의 것을 정션으로).

## 1.63.2 기능 목록 58번: 의존성 업데이트(Dependabot PR #7과 같은 변경)

- dompurify 3.4.17 → 3.4.18, electron 45.2.1 → 45.4.1(Chromium·V8 등 보안 수정 백포트), eslint 10.14.0 → 10.15.0, globals 17.13.0 → 17.14.0, playwright 1.64.1 → 1.65.1. 바뀐 파일은 `package.json`·`package-lock.json`(PR #7의 잠금 파일과 같음 — 프로젝트 버전 줄만 다름)과 버전 표기(`THIRD_PARTY_NOTICES.md`의 Electron·DOMPurify, 이 문서의 도구 버전 줄)다. 앱 소스는 바뀌지 않았다.
- 앱에 들어가는 것은 Electron(실행 환경)과 DOMPurify(편집기 번들에 연결, `scripts/build-editor.mjs`)이고, eslint·globals·playwright는 개발·검사 도구다.
- 공개 이력을 moonsyu 커밋으로 유지하려고 Dependabot 커밋을 합치지 않고 같은 변경을 직접 커밋한 뒤 PR #7을 닫았다(1.12.1의 PR #4와 같은 방식).

## 1.63.1 기능 목록 57번: 코드로 빠르게 토글하는 GPIO 출력을 듀티로 표시

- **오류**: 버튼 EXTI 플래그를 기다리는 반복문에서 PA5를 0/1로 쉬지 않고 쓰는 프로그램이 LD2를 무작위로 깜빡이게 보였다. 원인은 화면에 넘기는 결과가 프레임을 그리는 순간의 핀 값으로 푼 회로였기 때문이다 — LED 전류를 듀티로 계산하는 것은 타이머 PWM 핀(`gpio[pin].pwm`)뿐이었다(`engine.js` `solveCircuit`).
- **고침**: 프로그램이 출력 핀에 쓸 때마다 핀별로 "프레임 안에서 HIGH였던 시간"을 잰다 — Rust `duty.rs` `Tracker`(`level(now, high)`, `frame(now)` → 듀티 또는 -1). 한 프레임(두 `tick` 사이)에 변화가 2번 이상이고 주파수가 `FAST_HZ`(30 Hz) 이상일 때만 "빠른 핀"이다. 핀 쓰기마다 불리므로 JSON 요청이 아니라 모듈의 숫자 export(`stm_duty_slot`·`stm_duty_level`·`stm_duty_frame`·`stm_duty_frequency`·`stm_duty_reset`, `rust-core.js` `duty`)다.
- **연결** `src/pin-duty.js`: `PinDuty`(핀별 슬롯, `level`·`clear`·`frame(gpio, us)` → 빠른 핀을 `{value: 평균 전압, pwm:{duty, frequency}}`로 바꾼 GPIO 사본 또는 null), `shownResult(result, averaged)`. 두 세션의 `tick`이 끝날 때 빠른 핀이 있으면 그 사본으로 회로를 한 번 더 풀어(`circuit.hold`, 기존 타이머 PWM과 같은 경로 — LED는 HIGH/LOW 두 상태의 전류를 듀티로 섞음) 화면에 넘긴다: 인터프리터 `session.js`(`runtime.output` → `api.level`; STM32 HAL과 FSP 해석기 공통), 에뮬레이터 `firmware-session.js`(`pinChanged`; ARM GCC 빌드의 STM32·FPB-RA6E1). 보드 LED(LD2, LED1·LED2)는 그 결과의 핀 전압으로 그리므로 함께 어두워진다.
- **그대로인 것**: 프로그램이 읽는 회로(`session.result`)는 순간값 그대로다 — 평균은 `tick`이 돌려주는 화면용 결과에만 들어간다. 화면용 결과에서 평균으로 바뀌는 것은 전압(`voltage()`)과 각 부품의 voltage·current·power, LED(와 LED로 된 부품)의 on·channels뿐이고, 서보 각도·LCD 내용 같은 장치 상태는 세션이 만든 그대로다. 타이머 PWM 핀, 30 Hz보다 느린 깜빡임(HAL_Delay 500 ms, 100 ms, 25 ms), 디버그 일시정지 중에는 평균하지 않는다.
- **한계**: 다른 STM32 보드(회로 위의 추가 보드)의 프로그램이 빠르게 토글하는 핀은 평균하지 않는다(그 세션은 주 세션 회로의 뷰에서 돈다). 소프트웨어 PWM의 주기가 프레임 길이에 가까우면(수 ms) 프레임마다 듀티가 조금씩 다르게 잡힌다. 인터프리터는 문장 실행에 시간이 들지 않아, 지연 없이 0/1을 연달아 쓰면 듀티가 0 또는 1로 잡힌다(그때는 전처럼 순간값) — 에뮬레이터(ARM GCC)는 명령 시간대로 잡힌다.
- 시험: cargo 시험(duty), `tests/unit/pin-duty.test.js`(STM32 HAL·FSP 해석기, 느린 깜빡임 유지, 프로그램이 읽는 값), `tests/toolchain/pin-duty.test.mjs`(신고된 프로그램을 F103RB ARM GCC 빌드로 에뮬레이터에서, FPB-RA6E1 LED1).

## 1.63.0 기능 목록 56번: 탐색기 — 프로젝트 전체를 한 트리로, 모든 파일을 바로 고침

- **한 트리**: "소스 파일" 아래 목록(`#file-tree`)이 프로젝트 전체 트리다. 접힌 "프로젝트 구조 (CubeIDE)" 구역(`#build-files`, 부제)은 없앴다. HAL·FSP 프로젝트(`wholeTree()`)는 `ide-ui.js` `buildFilesView`가 `#file-tree` 안의 `#build-file-list`에 그리고, 그 밖의 프로젝트는 전처럼 파일 목록을 그린다. 프로젝트 파일 행은 `data-source`와 `data-tree-source`를 함께 갖는다(이름 변경·삭제·탭·포커스 복원이 쓰던 이름 유지). 폴더와 순서는 Rust `explorer.rs` `tree(paths, includes)`가 만든다: Includes(가상 노드 — STM32 빌드의 include 경로 다섯 개를 이름만) → 폴더(알파벳순) → 그 폴더의 파일(대소문자 구분 없이 알파벳순). Core·Core/Inc·Core/Src·Core/Startup은 열려 있고 Includes·Drivers는 접혀 있다.
- **CubeIDE에 있던 파일**: `build-environment.js`가 `Core/Inc/stm32xxxx_it.h`(it.c 핸들러들의 프로토타입, Rust `it_header`)와 `Core/Src/stm32xxxx_hal_msp.c`(Rust `hal_msp`)를 더 내놓는다. hal_msp.c의 `HAL_MspInit`은 USER CODE 구역만 있다 — 이 앱의 생성기는 클록·핀 설정을 `MX_*_Init` 안에서 하므로 고치기 전에는 HAL의 weak 기본과 같고(빌드에 넣지 않음), 고치면 프로젝트 파일이 되어 컴파일된다. 프로젝트에 같은 이름의 파일이 있으면 내놓지 않는다.
- **모든 파일을 연다·고친다**: STM32 프로젝트는 45번부터 생성·SDK 파일을 바로 고칠 수 있었다(고친 파일만 프로젝트에 저장). 이번에 `.ioc`를 누르면 Pinout 설정 창이 열리게 했다 — CubeIDE가 .ioc를 Device Configuration Tool로 여는 것과 같고, 설정은 거기서 고친다(읽기 전용 텍스트 보기는 없앰).
- **표시·문구 삭제**: 트리 행의 툴팁(title), 생성 파일 기울임, "수정됨" ● 표시, 부제, 파일을 처음 고쳤을 때의 출력 로그, 편집기 경로 줄의 "고치면 이 파일만 프로젝트에 저장 · …" 문구, .ioc 머리의 읽기 전용 주석. 고친 생성·SDK 파일의 우클릭 "원본으로 되돌리기"는 그대로다(표시 없이 `data-tree-edited`).
- **생성 파일 머리말**: "STM Simulator가 … 만드는 코드" 주석 대신 CubeMX 머리말(`/* USER CODE BEGIN Header */ /** … @file … @brief … */ /* USER CODE END Header */`, Rust `cube_header` → `rust-core.js` `cubeHeader`). 대상: it.c·it.h·hal_msp.c·syscalls.c·sysmem.c·main.h·링커 스크립트(`build-environment.js`), 주변장치별 .c/.h(`peripheral-files.js`). 빌드가 컴파일하는 `__stm_environment.c`의 내용은 그대로다.
- **FPB-RA6E1(FSP)**: 같은 한 트리로 보인다(src · ra_gen · ra_cfg · ra …, e² studio 배치, Includes 노드 없음, 표시·툴팁 없음). ra_gen·ra_cfg·ra 아래 파일은 계속 읽기 전용이다 — FSP 빌드(`desktop/ra-build.cjs`)가 생성물을 프로젝트의 고친 사본으로 바꿔 쓰는 경로가 없어서, 고치게 하려면 빌드와 다시 생성 규칙을 함께 만들어야 한다(이번 범위에 넣지 않음, 기능 목록 56번 비고).
- dispatch 추가: `explorer_tree`, `cube_header`, `it_header`, `hal_msp`. 시험: cargo 시험(explorer), `tests/unit/explorer-tree.test.js`, `build-environment.test.js`·`project-structure.test.js`, E2E `project-structure`·`copy-to-project`·`tabs`·`definition`·`peripheral-files`·`folder-import`와 RA 쪽 트리 시험.

## 1.62.2 기능 목록 55번: HAL 코드 생성 확인 창의 설명 문구 삭제

- `index.html` `#hal-replace-dialog`에서 `<p>` 설명을 통째로 지웠다(빈 문단 없음): 제목 "HAL 초기화 코드를 생성할까요?" 바로 아래에 취소 · 코드 생성 버튼이 온다. 창이 뜨는 조건(`pinout-ui.js`: main.c가 비어 있지 않을 때)과 생성 동작, 되돌리기는 그대로다. 텍스트만 바뀌어 Rust로 옮길 코드는 없다.
- 시험: `tests/e2e/copy-to-project.e2e.test.mjs`(창의 자식이 제목과 버튼 줄뿐).

## 1.62.1 기능 목록 54번: 편집 → 설정의 "빌드 수준" 탭

- **화면**: 설정 창(`shell.js` `setupSettingsDialog`)의 탭이 화면 · 편집기 / 단축키 / **빌드 수준** / 업데이트 / 레이아웃이 됐다. 빌드 수준 탭에는 "Debug · Optimization level"과 "Release · Optimization level" 선택 칸(`#build-level-Debug`·`#build-level-Release`, `data-build-level`)이 있고 선택지는 CubeIDE의 MCU GCC Compiler → Optimization → Optimization level 이름 그대로다: None (-O0), Optimize for Debug (-Og), Optimize (-O1), Optimize more (-O2), Optimize most (-O3), Optimize for size (-Os), Optimize for speed (-Ofast). 툴바의 Debug/Release 선택 칸과 `-g3`은 그대로다.
- **저장**: 프로젝트의 `ide.native.optimization = {Debug?, Release?}`(프로젝트마다, 구성마다). 기본값 -O0은 저장하지 않는다 — 값이 없는 프로젝트(예전 프로젝트 포함)는 두 구성 모두 -O0이다(전에는 Release가 -Os). `project.js` `validateProject`가 `buildLevelSettings`로 확인하고 목록에 없는 값은 "빌드 수준 설정을 확인하세요."로 거부한다.
- **Rust** `build_level.rs`: `LEVELS`(플래그·이름), `DEFAULT`, `CONFIGURATIONS`, `settings(value)`(저장 형태로 정리·검증), `flag(stored, configuration)`. dispatch `build_levels`·`build_level_settings`·`build_level_flag` → `src/build-level.js`(`BUILD_LEVELS`, `buildLevelSettings`, `buildLevelFlag`, `withBuildLevel`).
- **적용**: `native-ide-ui.js`가 선택을 프로젝트에 넣는다(되돌리기 가능, 빌드·디버그 중에는 바꿀 수 없음; 실행 대상·구성을 바꿔도 수준은 유지). 빌드는 `desktop/native-build.cjs` `prepareBuild`의 `optimizationFlag(project, configuration)`이 받은 프로젝트에서 읽는다 — STM32(F446RE·F103RB)와 FPB-RA6E1의 ARM GCC 빌드(시뮬레이터의 ARM GCC 실행, 펌웨어 에뮬레이터, 실물 보드)와 Windows C/C++ 빌드에 같은 플래그가 들어간다. 메인 프로세스는 목록의 플래그만 컴파일러에 넘긴다(정규식 허용 목록; `tests/unit/build-level.test.js`가 Rust 목록과 같은지 본다). 캐시된 ELF의 키(`app.js` `firmwareKey`)에 수준이 들어간다.
- **이 세션이 정한 것**(사용자 지시 "일일히 묻지 말고 전부 다 구현 해"): 탭 이름 "빌드 수준", 탭 위치(단축키 다음), 안내 문구, 칸 이름 "<구성> · Optimization level". 확인하지 못한 것: 실제 CubeIDE 목록과의 대조(웹 검색으로는 None (-O0), Optimize for Debug (-Og), Optimize for size (-Os)만 확인) — 최신 CubeIDE에 다른 항목이 있으면 `LEVELS`와 `native-build.cjs`의 허용 목록에 더한다.
- 시험: cargo 시험(build_level), `tests/unit/build-level.test.js`, `tests/toolchain/build-level.test.mjs`(세 보드의 기본 -O0, 구성별 플래그, 모든 수준의 빌드, -Os 빌드의 에뮬레이터 실행), `tests/e2e/build-level.e2e.test.mjs`(탭, 선택지, 저장, 다시 열기, 되돌리기).

## 1.62.0 기능 목록 51번: STM32 "주변장치별 .c/.h로 생성"을 기본값으로

- **무엇이 달라지나**: 새로 만드는 STM32 프로젝트(`blankProject` — 보드 선택, 새 회로, 보드 구성 초기화, 빈 템플릿)는 `mcu.coupleFiles:true`로 시작한다. main.c는 `usart.h`·`gpio.h`를 include하고 `MX_GPIO_Init`·`MX_USART2_UART_Init`·`huart2`는 생성 파일(gpio.c·usart.c, 프로젝트에 저장하지 않음)에 있다. 예제(HAL 예제 전체, 강의 예제의 주 보드와 다른 STM32 보드)도 켜진 채, 코드가 나뉜 상태로 열린다(사용자 선택 "코드도 나눠서 시작"). 저장된 프로젝트는 그대로다: 꺼짐은 지금처럼 키 없음이고, `defaultMcu`(키 없음)는 바꾸지 않았으므로 예전 프로젝트와 `mcu`가 없는 프로젝트는 한 파일로 남는다. CubeMX `.ioc` 가져오기는 파일의 `ProjectManager.CoupleFile`을 따른다(없으면 한 파일로 다시 생성).
- **새 프로젝트 설정** — Rust `family.rs` `new_project_mcu(family)`(계열 기본 타이머 클록 `default_timer_clock_hz`, 핀 없음, coupleFiles 켬) → `rust-core.js` `newProjectMcu` → `project.js` `blankProject`.
- **부품 Docs 적용**(사용자 선택 "gpio.c 등 해당 파일에") — Docs 영역 설치·제거(`installDeviceRegions`·`removeDeviceRegions`·`moduleNeeds`)를 Rust `docs_regions.rs`로 옮겼다(`device-code-insertion.js`의 같은 이름 함수는 `rustCall` 래퍼; `docsRegions`·`regionBody`·`looseFind`·`cutLoose`와 0.26 이전 형식 처리는 JS 그대로). 다른 장치 목록(`others`)은 공유 영역을 넘겨야 할 때만 필요하므로 Rust가 `needOthers`로 요청하면 JS가 계산해 다시 부른다. 한 파일 main.c에서의 동작은 전과 같다(기존 시험 그대로 통과).
  - 주변장치별 파일 프로젝트: `deviceModule`이 `coupled`(`docs_coupling` — 어느 쌍이 어떤 init 함수·핸들을 정의하는지, `before`: F103 ADC 클록, `inPair`, `stored`)를 붙인다. 설치기는 쌍이 정의하고 main.c가 직접 정의하지 않는 함수·핸들에 대해 정의·프로토타입·핸들 영역을 만들지 않고, 공유 영역 `INC_<쌍>`(`#include "i2c.h"`, `#include "main.h"` 바로 아래)과 `MX_<X>_Init_CALL`(호출이 없을 때)만 쓴다. 초기화 코드 자체는 Docs가 바꾼 Pinout 설정으로 생성기가 그 파일에 쓴다(HAL 예제의 init 본문은 원래 `generateHal(장치 설정)`에서 잘라 온 것이라 같다). F103의 ADC 클록(`HAL_RCCEx_PeriphCLKConfig`)은 `SystemClock_Config`를 다시 쓰지 않으므로 호출 영역 안, `MX_ADC1_Init();` 앞에 넣는다.
  - main.c가 그 함수를 아직 직접 정의하면(칸만 켜고 생성하지 않은 상태) 전처럼 그 함수 안에 영역을 넣는다. 쌍이 만들지 않는 주변장치의 핸들(CAN·I2S 예제의 `hcan`·`hi2s`)은 전처럼 main.c에 둔다.
  - 레지스터 예제(F446RE)와 프로젝트가 저장하고 있는 쌍(예제의 손으로 쓴 init, 사용자가 고친 파일): 그 본문은 생성기가 쓰지 않으므로 `fileRegions`로 돌려받아 `syncPairFiles`가 그 파일의 init 함수 끝에 Docs 영역으로 넣는다(`setFileFunctionRegion`; 파일이 없으면 `Core/Src/<쌍>.c`를 `origin:'gen'`으로 만들어 저장). 적용이 끝난 장치의 영역은 빼고, 생성본과 같아진 파일은 저장하지 않는다. 함수가 이미 `HAL_<X>_Init(&handle)`을 부르면 본문을 다시 넣지 않는다.
- **예제 나누기** — Rust `couple.rs` `couple_example(main, pairs)`: 예제 설정의 쌍이 정의하는 `MX_*_Init` 정의·프로토타입·핸들을 main.c에서 빼고 쌍의 헤더를 `main.h` 아래에 CubeMX 순서로 include한다. 예제가 생성기와 다르게 쓴 init 본문(공백 무시 비교)은 그 쌍의 소스에 본문을 넣어 돌려주고 `hal-examples.js` `coupleExample`이 `Core/Src/<쌍>.c`(`origin:'gen'`, `base`: 생성본)로 저장한다 — 지금 예제 260개(두 보드) 중 F446RE의 `ref_servo_feedback_4`·`ref_rgb_common_anode_4`·`ref_sevenseg_common_anode_10`(gpio.c)와 두 보드의 `adc_dma_scan`(adc.c)만 해당. 안전하게 나눌 수 없으면(다른 형태의 시그니처, 핸들을 다른 식으로 정의, main.h 없음, 나눈 뒤 해석기 빌드 실패) 한 파일로 둔다(지금은 없음). 순서: 정리(`tidyExampleSource`, 시험용으로 export) → 나누기 → UART 콘솔.
  - UART 콘솔(`consoleExample`)의 텍스트 수정을 Rust `couple.rs` `add_console`로 옮겼다. 나뉜 형태에서는 `_write`·`_read`와 호출, `#include "usart.h"`만 main.c에 넣고(함수·프로토타입·핸들은 usart.c), 예제가 gpio.c를 저장하고 있으면 콘솔 핀 설정을 그 `MX_GPIO_Init` 끝에 블록으로 덧붙인다. 한 파일 형태는 전과 같다.
- **dispatch 추가**: `new_project_mcu`, `docs_install`, `docs_remove`, `docs_module_needs`, `docs_file_function`, `docs_coupling`, `couple_example`, `add_console`.
- **그대로인 것·한계**: "설정으로 HAL 코드 생성"은 저장된 쌍의 USER CODE 구역 밖을 생성본으로 다시 쓴다(기존 규칙) — 그 파일 안의 Docs 영역과 예제의 손으로 쓴 본문도 그때 생성본이 된다(한 파일 main.c에서 생성기 이름의 함수가 다시 생성되는 것과 같음). Docs 레시피(`recipeFor`)와 미리보기의 예제 원문은 한 파일 그대로다. RA(FSP) 프로젝트는 해당 없음.
- 시험: cargo 시험(docs_regions·couple·family), `tests/unit/docs-couple.test.js`(새 프로젝트, Docs 적용: GPIO·I2C·F103 ADC·레지스터 예제·전체 레시피가 한 파일 프로젝트와 같은 출력), `tests/unit/examples-couple.test.js`(전체 예제가 나뉘어 열리고 빌드됨, 저장되는 파일 목록, 강의 예제, 저장된 gpio.c에 Docs 적용, .ioc), 한 파일 형태를 보는 기존 시험은 `tests/unit/helpers/one-file.js`(`oneFileBlank`: 새 프로젝트에서 칸을 끄고 다시 생성한 것, `oneFileHal`)로 그 형태를 계속 본다.

## 1.61.1 기능 목록 50·52·53번, Rust 코어(rust/stm-core)

- **작업 방식(2026-11-25 사용자 지시)**: 구현 세션이 기획·구현·테스트를 직접 하고 서브 에이전트를 쓰지 않는다. 새로 만들거나 고치는 기능은 Rust로 쓰고, 고치는 기능이 기존 JS이면 그 기능을 Rust로 옮긴다(AGENTS.md). 1.61.0(40번)과 50번은 지시 전에 끝난 JS 작업이라 그대로 게시했다(사용자 답).
- **Rust 코어**: 크레이트 `rust/stm-core`(cdylib + rlib, 의존성 `serde_json`; release: opt-level "s"·lto·panic=abort·strip), 툴체인 고정 `rust/rust-toolchain.toml`(1.100.0, 타깃 wasm32-unknown-unknown, clippy·rustfmt). WebAssembly로 빌드해 렌더러와 Node 시험이 같은 모듈을 쓴다. 진입점은 하나: `stm_call(ptr,len) -> u64`(주소<<32 | 길이; 입력·출력 모두 JSON `{name,args}` → `{ok,value|error}`)와 `stm_alloc`·`stm_free`. `dispatch(name,args)`가 함수를 고른다: `family_gpio_pins`, `families`, `regenerate_main`, `keep_user_code`, `adopt_outside_code`, `drop_shadowed_handlers`, `top_level_items`.
- **빌드와 커밋되는 산출물**: `npm run build:rust`(`scripts/build-rust.mjs`)가 `src/rust/stm-core.wasm.js`(`SOURCE_HASH`, `WASM_BASE64`)를 만든다. 이 파일은 저장소에 커밋한다 — 앱 빌드(`npm run build`)와 Rust가 없는 PC의 시험이 Rust 없이 돌게 하려는 것. `scripts/rust-source-hash.mjs`의 `rustSourceHash()`(줄바꿈을 LF로 맞춘 Rust 소스의 해시)와 `SOURCE_HASH`가 다르면 `tests/unit/rust-core.test.js`가 실패한다(Rust를 고치고 다시 빌드하지 않은 것을 잡음). `npm run test:rust` = `cargo fmt --check` + `cargo clippy -D warnings` + `cargo test` + wasm 빌드. CI checks 작업의 묶음 1이 Rust 1.100.0을 설치해 이것을 돌린다.
- **JS 쪽** `src/rust-core.js`: 모듈을 동기식으로 올린다(`new WebAssembly.Module`/`Instance`, base64 내장). `rustCall(name,args)`(오류는 throw), `familyGpioPins(family)`(얼린 배열). `index.html` CSP의 script-src에 `'wasm-unsafe-eval'`을 더했다(WebAssembly 컴파일만 허용; `unsafe-eval`은 아님). 이 PC의 Rust 위치: `%LOCALAPPDATA%\Programs\rust`(`RUSTUP_HOME`·`CARGO_HOME`; 빌드 스크립트가 PATH에 없으면 여기서 찾음), MSVC 호스트.
- **53번(FPB-RA6E1에서 보드를 바꾸지 못함)** — 원인: `pins.js` `setActiveBoard`가 공유 배열 `GPIO_PINS`를 제자리에서 바꾸는데(`splice`), F446RE 계열 프로필이 그 배열 자체를 핀 목록으로 썼다(`gpioPins:GPIO_PINS`). FPB-RA6E1이 화면에 있는 동안 F446RE의 핀 목록이 RA 핀이 되어, 보드를 고를 때 `blankProject()`의 기본 MCU 검증이 "PA2: STM32F446RE에서 지원하지 않는 핀 기능입니다."로 던졌고 보드 선택 클릭에서 잡히지 않았다. 고침: 계열의 GPIO 핀 목록을 Rust `family.rs`(`gpio_pins`; F446RE 50핀, F103RB는 PH 제외·PB11·PD0·PD1 추가)로 옮기고 `mcu-family.js`가 `familyGpioPins()`를 쓴다 — 화면에 놓인 보드와 무관한 고정 목록.
- **52번(한 파일 → 주변장치별 .c/.h에서 MX_ 코드가 USER CODE로 남음)** — 원인: 칸을 켜고 "설정 적용"만 한 뒤 나중에 생성하면, 비교 기준인 "이전 설정이 만드는 main.c"가 이미 주변장치별 형태라 한 파일 main.c의 `MX_*_Init`·`huart2`·프로토타입이 사용자가 쓴 코드로 판단되어 USER CODE 구역으로 옮겨졌다. 고침: 다시 생성 기능(`keepUserCode`·`dropShadowedHandlers`·`topLevelItems`·`adoptOutsideCode`·`regenerateMain`)을 Rust `regen.rs`·`csource.rs`로 옮기고(`src/c-source-edit.js`의 같은 이름 함수는 `rustCall` 래퍼; `maskC`·`cFunctions`·`insertMainHooks`·`replaceIdentifiers`·`checksum`은 JS 그대로), `regenerateMain`에 5번째 인자 `generator`를 더했다: 생성기가 만드는 다른 텍스트들에 있는 함수·변수는 생성기의 것이라 사용자 코드로 옮기지 않는다. `project-overrides.js` `generatorTexts(...mcus)`가 이전·새 설정 각각의 한 파일 main.c와 주변장치별 파일 텍스트를 모아 주고, `pinout-ui.js` `plan()`과 `firmware-import.js`가 넘긴다. 생성기가 쓰지 않는 이름의 사용자 함수(`MX_Mine_Init` 등)는 전과 같이 USER CODE로 옮겨 유지한다.
- **50번(다시 생성 뒤 "고친 줄을 지웠습니다" 문구)**: `app.js` 핀 설정 적용의 로그와 `pinout-ui.js` `commit`의 `report` 전달, `firmware-import.js`의 같은 문구 경고를 없앴다. 고친 줄을 지우는 동작(`regenerateOverrides`)과 되돌리기, "USER CODE 구역 밖에 있던 코드를 구역 안으로 옮겨 유지했습니다" 로그는 그대로다(아래 1.57.2 절의 "생성한 뒤 출력 탭 로그는 남겼다"는 이 버전부터 해당 없음).
- 1.61.0에 같이 들어간 수정: RA 설정 카드의 값 변환 사슬이 CAN ID Mode 처리로 끊겨 RTC Clock Source·LPM 등 문자열 설정이 NaN이 되던 회귀(40번 리뷰 수정 중 생김, 게시 전 E2E에서 발견).
- 시험: `rust/stm-core` cargo 시험 16건, `tests/unit/rust-core.test.js`, `tests/unit/regenerate-couple.test.js`, `tests/unit/project.test.js`(50), `tests/e2e/board-switch.e2e.test.mjs`, `tests/e2e/peripheral-files.e2e.test.mjs`(52), `tests/e2e/copy-to-project.e2e.test.mjs`(50).

## 1.61.0 기능 목록 40번: RA CAN(r_can)

- **범위**: RA6E1에는 CAN FD가 없고 클래식 CAN 1채널(R_CAN0, `r_can`)이다. 내부 루프백 실습과 직렬 모니터의 가상 CAN 노드까지(사용자 선택). 보드끼리 CAN·트랜시버 부품 연동·Pins 탭의 CAN 핀(CRX0·CTX0 배치가 확인되지 않음)·FIFO 모드·버스 오류와 에러 카운터·송신 중단·원샷은 없다.
- **설정** `ra-config.js`: `peripherals.CAN0 {enabled, bitrate 125|250|500|1000, idMode STANDARD|EXTENDED, mailboxes[4]{type TRANSMIT|RECEIVE, id}, mask, priority, callback}`(`validateCan` — 잘못된 값과 만들 수 없는 비트레이트는 공통 문구 "CAN: 설정을 확인하세요."), `RA_CAN_DEFAULTS`(500 kbps, MB0 송신 0x000, MB1~3 수신 0x100·0x101·0x102, mask 0x7FF), `raCanTiming(pclkb, bitrate)`: PCLKB / (BRP × (1 + TSEG1 + TSEG2))가 정확히 맞고 TQ 8~25·TSEG1 > TSEG2 ≥ SJW, 샘플 포인트 80 %에 가장 가까운 조합(PCLKB 50 MHz: 125/250/500 kbps는 BRP 20/10/5·TSEG1 15·TSEG2 4·SJW 4, 1000 kbps는 BRP 5·TSEG1 7·TSEG2 2·SJW 2). 클록 설정에 따라 정확한 비트레이트가 없으면 검증이 거부한다.
- **생성** `ra-generator.js` `canOf`·`canDecl`·`canInstance` → `g_can0`(클록 PCLKB — 보드에 메인 크리스털이 없어 CANMCLK는 쓰지 않음, OVERWRITE 모드, FIFO 없음), 메일박스 배열 32개(r_can.c Open이 32개 항목을 읽으므로; 4~31은 송신·ID 0)와 마스크 8개(1~7은 0x1FFFFFFF), 벡터 CAN0_ERROR·CAN0_MAILBOX_RX·CAN0_MAILBOX_TX는 USB 뒤 맨 끝, `r_can_cfg.h`는 스택이 있을 때만. CAN 스택이 없는 프로젝트의 생성물은 이전과 같다.
- **에뮬레이터** `src/emu/ra6e1/can.js`: `Can`(0x400A8000, MSTPCRB b2; MB0~31·MKR·MKIVLR·MIER·MCTL·CTLR·STR·BCR·EIER·EIFR·ECSR·CSSR·MSSR/MSMR·TSR·TCR, 그 밖은 값 보관)과 `CanNode`(가상 노드: 항상 버스에 있어 ACK), `parseCanLine`·`formatCanFrame`. 프레임 시간은 표준 47 + 8×DLC, 확장 67 + 8×DLC 비트(스터핑 무시). 테스트 모드: 내부 루프백(자기 프레임만, 버스와 분리), 외부 루프백(노드에도 보내고 자기도 받음), Listen-only(받기만). 덮어쓰기 모드의 메시지 유실은 MSGLOST·NMLST만 서고 오류 인터럽트는 내지 않는다(r_can.c 주석: overrun 모드에서만). "assumed" 주석: 모드 전이가 즉시, 리셋 직후 sleep + reset, reset 모드가 MCTL·대기 송신·EIFR을 지우고 TCR은 유지, 루프백에서 수신 인터럽트가 송신보다 먼저.
- **해석기** `src/fsp-can.js`: r_can.c를 같은 `Can` 모델 위로 옮긴 것(`CAN_METHODS`, `CAN_TYPES`). R_CAN_Open·Close·Write·Read(항상 `FSP_ERR_UNSUPPORTED`)·ModeTransition·InfoGet·CallbackSet. 함께 대기 중인 CAN 인터럽트는 NVIC처럼 오류 → 수신 → 송신 순서로 처리한다(다른 주변장치와는 도착 순 — 기존 한계). Close는 대기 중인 CAN 인터럽트를 지운다.
- **가상 노드·모니터**: 두 세션의 `inject(text,'can:node')`와 `canOutput`(줄 배열, 최대 1000줄). 대상 `can:node`("CAN 가상 노드", CAN 스택이 있을 때만, USB 대상 뒤). 입력 한 번 = 프레임 하나: `123 01 02 03`(16진수 ID와 데이터 0~8바이트; ID가 4자리 이상이거나 0x7FF보다 크면 확장), 원격 프레임 `123 R 4`. 출력은 보드가 보낸 프레임마다 `123 [3] 01 02 03`. 형식이 틀리면 "프레임 형식을 확인하세요. 예: 123 01 02 03 (ID와 데이터 바이트, 16진수)"(사용자 승인 문구). 보드가 버스를 듣지 않을 때(Open 전, HALT, 내부 루프백) 보낸 프레임은 버려진다. 출력 탭에 CAN 로그 줄은 없다.
- **남은 차이·한계**: 드라이버가 채우지 않는 콜백 멤버는 에뮬레이터에서 쓰레기값·해석기에서 0, `g_can0.p_api`는 해석기에서 NULL, `g_can0_mailbox` 등 보조 객체 이름은 해석기에서만 보인다(hal_data.h에 extern 없음), `R_CAN0->…` 직접 접근과 `NVIC_SetPendingIRQ`는 해석기 미지원, 이름 `g_can<n>…`·`can_(error|rx|tx)_isr`은 CAN 스택이 없어도 콜백·핀 이름으로 쓸 수 없다.
- UI `ra-pinout-ui.js`(Connectivity의 CAN (r_can), 카드 g_can0: Bit Rate·ID Mode·MB0~MB3·Mask·Interrupt Priority·Callback; ID Mode를 바꾸면 Mask를 새 모드의 전체 비교값으로), `ra-assistance.js`, `ide-ui.js`. 예제 `ra_can_loopback`. 시험: `tests/unit/ra-can.test.js`, `fsp-prelude-values.test.js`, `tests/toolchain/ra-can.test.mjs`, parity `ra_can_loopback`, 픽스처, `tests/e2e/ra-can.e2e.test.mjs`.

## 1.60.0 기능 목록 41번: RA USB PCDC 가상 COM(r_usb_basic · r_usb_pcdc)

- **범위**: 베어메탈·주변장치(PERI) 모드·Full-Speed·클래스 PCDC. 실제 r_usb_basic·r_usb_pcdc가 에뮬레이터의 USBFS 모델 위에서 그대로 돌고, 앱이 PC 역할(가상 호스트)을 한다. 호스트 모드, 다른 클래스, DMA·DTC 전송, 서스펜드·재개·분리·리모트 웨이크업, NRDY, VBUS 핀 설정은 없다(VBUS가 어느 핀인지 확인되지 않아 넣지 않았고, 실행하면 PC에 연결된 것으로 동작).
- **설정·생성**: `mcu.peripherals.USB {enabled, callback, priority, resumePriority}`(`validateUsb` — 잘못된 값은 공통 문구 "USB: 설정을 확인하세요."). `ra-generator.js` `usbOf`·`usbDecl`·`usbInstance` → `g_basic0`, 벡터 USBFS_INT·USBFS_RESUME은 맨 뒤, `raUsbClock`이 PLL2(소스 HOCO) → UCLK 48 MHz를 정한다(HOCO 16: /2 ×30 /5, 18: /2 ×16 /3, 20: /2 ×24 /5; Clocks 탭 화면은 그대로). `r_usb_basic_cfg.h`·`r_usb_pcdc_cfg.h`는 스택이 있을 때만 생성(FSP에 없는 파일; `USB_CFG_MODE USB_CFG_PERI`, `USB_CFG_PCDC_USE`, BC·DCP·DMA·DTC·COMPLIANCE·ELECTRICAL·REQUEST는 DISABLE, `USB_CFG_DBLB DBLBON`·`USB_CFG_CNTMD CNTMDOFF`는 RASC와 대조하지 못한 값). USB 스택이 없는 프로젝트의 생성물은 이전과 같다.
- **빌드** `desktop/ra-build.cjs`: r_usb_basic의 하위 폴더 .c와 r_usb_pcdc/src/*.c까지 컴파일(r_usb_pcdc는 `r_usb_pcdc_api.h` include로 감지). USB 스택이 없으면 프로젝트에 남아 있는 `r_usb_pcdc_descriptor.c`를 컴파일하지 않는다.
- **디스크립터** `src/ra-usb-descriptor.js`: FSP 템플릿 원문과 `addUsbDescriptor` — 스택을 추가할 때(설정 창, 예제 적용) 사용자 소스 `r_usb_pcdc_descriptor.c`가 없으면 넣고, 있으면 건드리지 않으며, 스택을 지워도 파일은 남긴다. 예제는 `files` 속성으로 이 파일을 싣는다(`applyRaExample`, 새 프로젝트 템플릿).
- **에뮬레이터** `src/emu/ra6e1/usbfs.js`: `UsbFs`(0x40090000; SYSCFG·SYSSTS0·DVSTCTR0·CFIFO/D0FIFO/D1FIFO와 FIFOSEL·FIFOCTR·INTENB0·BRDY/NRDY/BEMP ENB·STS·INTSTS0·FRMNUM·USBADDR·USBREQ/VAL/INDX/LENG·DCPCFG/MAXP/CTR·PIPESEL/CFG/MAXP/PERI·PIPEnCTR·PIPEnTRE/TRN, 그 밖은 쓴 값 보관; 이벤트 0x6D는 레벨 방식, MSTPCRB b11)와 `UsbHost`(가상 호스트). `soc.js`의 USBCKCR(REQ를 쓰면 RDY가 따라감). 호스트 순서: 풀업 1 ms 뒤 리셋 → 10 ms 뒤 GET_DESCRIPTOR(Device 18) → SET_ADDRESS(1) → GET_DESCRIPTOR(Device 18) → GET_DESCRIPTOR(Configuration 9) → GET_DESCRIPTOR(Configuration 전체) → SET_CONFIGURATION → SET_LINE_CODING(115200 8N1) → SET_CONTROL_LINE_STATE(DTR·RTS), 요청 사이 1 ms. 열거 뒤의 클래스 요청은 STALL이면 바로, 응답이 없으면 100 ms 뒤 포기하고 벌크 통신으로 넘어간다. 추측으로 정한 하드웨어 동작(주석 "assumed"): SET_ADDRESS는 하드웨어가 처리하고 CTRT를 내지 않음, INTSTS0 요약 비트는 상태 AND 허용의 OR, 버퍼가 준비되면 BRDY, SHTNAK·전송 카운터 0에서 PID가 NAK, 전원이 켜질 때 VBINT 래치, BCLR·버스 리셋이 DCP 버퍼를 비움.
- **해석기** `src/fsp-usb.js`: 드라이버 로직을 같은 USBFS 모델 위로 옮긴 것(`USB_METHODS`, 프렐류드 `USB_TYPES`는 두 공개 헤더의 매크로·enum·typedef — 함수 타입 typedef·비트필드 구조체·`uint8_t **`는 파서 한계로 대체 표현). 지원 API: R_USB_Open·Close·EventGet·Callback·Read·Write·Stop·InfoGet·PeriControlDataGet·PeriControlDataSet·PeriControlStatusSet·PullUp(그 밖의 R_USB_*는 "지원하지 않는 FSP API"). `R_USB_EventGet`은 폴링 호출로 세어 시간이 흐른다. 사용자 `r_usb_pcdc_descriptor.c`는 해석기 컴파일에서 제외하고 템플릿 값으로 동작한다. Stacks에 적은 콜백을 프로그램이 정의하지 않으면 실행 오류("정의되지 않은 이름")로 멈춘다.
- **사용자 프로그램이 받는 이벤트(두 엔진 같음)**: DEFAULT → CONFIGURED → REQUEST(SET_LINE_CODING) → REQUEST_COMPLETE → REQUEST(SET_CONTROL_LINE_STATE) → 패킷마다 READ_COMPLETE/WRITE_COMPLETE. 짧은 패킷의 READ_COMPLETE는 status `FSP_ERR_USB_SIZE_SHORT`. POWERED·ADDRESS 이벤트는 없다. 콜백은 `R_USB_EventGet` 안에서 불린다.
- **세션·모니터**: 두 세션의 `inject(text,'usb:pcdc')`와 `usbOutput`. 직렬 모니터 대상 `usb:pcdc`("USB 가상 COM (PCDC)", USB 스택이 있을 때만; `app-editor.js`, `monitor.js`). 출력 탭에 USB 로그 줄은 없다(사용자 결정). 설정 적용에서 USB 유무가 바뀌면 `syncEditor()`로 대상 목록을 다시 그린다.
- **남은 차이·한계**: 드라이버가 채우지 않는 이벤트 멤버는 에뮬레이터에서 쓰레기값·해석기에서 0, 구조체 버퍼의 패딩 바이트는 해석기에서 0, `R_USB_Write`는 해석기에서 호출 시점에 복사, `g_basic0.p_api`는 해석기에서 NULL, 모니터 입력은 한 번에 256바이트(기존 한계), 해석기 파서는 `(uint8_t const *)` 캐스트를 받지 못함, 해석기는 사용자가 고친 디스크립터를 읽지 않음, 에뮬레이터는 UCLK가 48 MHz인지 검사하지 않음, NVIC 리셋 뒤 해석기의 호스트 기록은 새로 시작(동작은 같음).
- UI `ra-pinout-ui.js`(Connectivity의 USB PCDC, 카드 g_basic0: USBI·USBR 우선순위와 콜백, 안내 한 문장), `ra-assistance.js`, `ide-ui.js`. 예제 `ra_usb_cdc_echo`. 시험: `tests/unit/ra-usb.test.js`, `tests/unit/fsp-prelude-values.test.js`(헤더 대조), `tests/toolchain/ra-usb.test.mjs`(10개, 묶음 1·2·5), parity `ra_usb_cdc_echo`, 픽스처, `tests/e2e/ra-usb.e2e.test.mjs`.

## 1.59.0 기능 목록 49번: ESP32·라즈베리파이 지원 삭제(STM32와 FPB-RA6E1만)

- **지운 것**: 보드 모델 `esp32-nodemcu-32s`·`esp32-devkit-wroom32`·`rpi5`와 그림(`devboards.js`), 실행기 `src/esp32-sketch.js`·`src/rpi-python.js`·`src/fixed-run.js`, ESP32 실물 빌드·업로드(`desktop/esp32-build.cjs`, IPC `esp32-ports`·`esp32-build`·`esp32-run`, 실행 대상 `ESP32 (COMn)`, 개발 도구의 arduino-cli), CI의 `esp32` 작업(행렬 3개 → CI 작업 18개), 강의 실습·과제 예제 18개 전부, 무선 예제 BT-02·WF-02·BT-03·WF-03, RA 예제 `ra_iic_slave`와 픽스처, 예제 패널의 보드 종류 필터 단추(사용자 승인). ESP32 전용이던 코드도 호출처가 없어져 지웠다: `parser.js`의 ESP32 include·클래스, `runtime.js`의 `libraryInvoke`·`constructs`, `wireless.js`의 `Esp32Bluetooth`·`Esp32Wifi`·`WebServer.request`·Broker `attached`·`radios`, `Stm32Driver.i2cSlave*`·`attachHost`, STM32 I2C 에뮬레이터의 `slaveInfo`.
- **남긴 것**: ESP-01(`esp01-wifi-8`)·HC-05/06 부품과 예제 BT-01·WF-01·WIRE-01·WIRE-02, 스마트폰·공유기·MQTT·웹 서버 경로, 두 번째 STM32 보드(`type:'devboard'`, kind `stm32`, `stm32-boards.js` — `DEVBOARD_MODELS`에는 이제 STM32 모델만), STM32 GPIO 스케치 모드, RA I2C 슬레이브 기능(r_iic_slave; `ra6e1/iic.js`의 `slaveInfo`와 `fsp-interp`의 `i2cSlave*`는 테스트용 마스터 시험이 써서 유지). 앱 안에는 RA 슬레이브를 부를 마스터가 없다(RA 프로젝트에 STM32 보드를 둘 수 없음).
- **예전 프로젝트 열기** `src/project.js` `stripUnsupportedBoards(data)` → `{data, removed}`: 남은 모델에 없는 devboard, 그 보드 핀이 끝점인 배선, 그 보드 핀에 꽂힌 부품의 부착을 빼고 실행 대상 `esp32`는 `simulator`로. `validateProject`가 첫 단계에서 거친다(형식 버전 그대로). 여는 경로(`app-files.js` `openProjectData`: 파일·끌어 놓기·폴더, localStorage 복원은 `state.restoreRemoved`)가 `noticeRemovedBoards`로 출력 로그(warning)와 `#removed-boards-dialog`를 띄운다(문구 `removedBoardsMessage`; 뺀 보드가 없으면 띄우지 않음). 폴더 프로젝트의 `board-<id>-sketch.ino`·`main.py`는 디스크에 그대로 둔다.
- 1.55.0 이전 항목들의 ESP32·라즈베리파이 설명은 그때의 기록이다.

## 1.58.0 기능 목록 36번: RA ELC·DTC·DMAC(r_elc, r_dtc, r_dmac)

- **설정** `ra-config.js`: `peripherals.ELC {enabled}`, `peripherals.TRANSFERn {driver:'DTC'|'DMAC', channel, activation, mode, size, srcMode, destMode, repeatArea, irq, length, blocks, callback, priority}`(이름 `g_transferN`), ADC0 `trigger:'ELC'`·`elcEvent`, SCIn `transferTx/transferRx:'TRANSFERn'`(그 전송의 활성화 소스는 검증이 `SCIn_TXI/RXI`로 정함). `validateElc`·`validateTransfer`·`checkTransfers`, `RA_ELC_EVENTS`·`RA_ELC_PERIPHERALS`·`RA_ADC_ELC_EVENTS`·`raTransferEvents`·`raEventHasVector`. DTC는 벡터가 있는 이벤트에서만(실제 FSP가 `VECTOR_NUMBER_*`를 요구), DTC_COMPLETE와 (DTC의) ELC 소프트웨어 이벤트는 목록에 없다.
- **생성** `ra-generator.js`: `elcOf`·`elcLinks`·`elcData` → `g_elc`와 `ra_gen/elc_data.c`(`desktop/ra-build.cjs`가 있을 때만 컴파일), `transfersOf`·`transferDecl`·`transferInstance` → `g_transferN`, DMAC 콜백이 있으면 `DMACn_INT` 벡터를 맨 뒤에(기존 벡터 번호 유지), `r_dtc/r_dmac/r_elc_cfg.h`, `SCI_UART_CFG_DTC_SUPPORTED`, `fsp.ld`의 `.fsp_dtc_vector_table`(1 KB 정렬 NOLOAD). 전송이 없는 기존 프로젝트에도 cfg 헤더 3개와 링커 섹션은 생긴다(ELF의 심볼·섹션은 같음).
- **에뮬레이터** `src/emu/ra6e1/elc.js`·`dtc.js`·`dmac.js`: `soc.raiseEvent`는 ICU(그 슬롯의 DTC) → DMAC → ELC 순서. RA6E1에서 DMAC의 DELSR은 ICU 0x280, flat 프로젝트(보안 빌드)의 r_dtc는 `DTCCR_SEC`/`DTCVBR_SEC`를 쓴다(같은 레지스터로 처리). 링크가 바뀌면 `listenersChanged`가 GPT·AGT 일정을 다시 잡는다. 모델에 없는 것(Repeat-Block, 8바이트 전송, ADC0 외의 ELC 연결)은 안내 없이 아무 일도 하지 않고, DMAC 소프트웨어 시작은 아무것도 옮기지 못하면 끝난다.
- **해석기** `src/fsp-transfer.js`(`TRANSFER_METHODS`, `fspEvent(r, event, own)`: DTC → 주변장치 자신의 인터럽트 → DMAC → ELC), `fsp-interp.js`의 UART DTC 송수신. R_ELC_*·R_DTC_*·R_DMAC_*, `R_ADC_InfoGet`과 `R_ADC0->ADDR`, ADC ELC 트리거. IRQ 기능 핀은 ICU Open 전에도 하강 엣지마다 이벤트를 내고, UART 이벤트(`uartEvent`를 지나는 것)도 ELC·DMAC로 간다. 지원하지 않는 코드(원소 크기가 다른 전송, ADC ADDR 외 레지스터 src/dest, DMAC 오프셋 모드, Repeat-Block, DTC 송신 중 다시 Write)는 기존 방식대로 오류로 멈춘다.
- **사용자 결정(2026-11-18)**: 처음 구현에 들어 있던 미지원 안내 로그 5종([ELC]/[DTC]/[DMAC])과 해석기의 `.a.b = 값` 지정 초기화 지원은 뺐고 예제만 남겼다. 해석기에서 `transfer_info_t`를 직접 초기화할 때는 `.transfer_settings_word_b = { … }` 형태를 쓴다.
- **지원하지 않음**: UART + DMAC(검증이 거부), Repeat-Block(검증이 거부), ADC0 이외의 ELC 연결, GPT의 GTADTR로 ADC 시작, Snooze 중 DTC, ADC ACE. 남은 차이: 수신 중 바이트별 RXI·송신 중 바이트별 TXI는 해석기에서 ELC·DMAC로 가지 않는다, `RA_ELC_EVENTS`에 없는 이벤트 이름(예: ELC_EVENT_RTC_PERIOD)은 해석기가 모른다, Software Standby 중 이벤트 처리(에뮬레이터는 미룸).
- UI `ra-pinout-ui.js`: New Stack의 Transfer 묶음(`transferCard`), Monitoring · System의 ELC 카드, Pins 탭의 ADC Start Trigger와 UART Transmit/Receive 선택. 예제 `ra_elc_adc_dtc`. 시험: `tests/unit/ra-transfer.test.js`, `tests/firmware/firmware-ra6e1.test.js`(픽스처 ra_elc_adc_dtc), `tests/toolchain/ra-transfer.test.mjs`(묶음 4, 리뷰 프로그램은 묶음 1·2; `tests/fixtures/ra-transfer-programs.js`·`ra-transfer-review.js`), parity `ra_elc_adc_dtc`(묶음 6), `tests/e2e/ra-transfer.e2e.test.mjs`.

## 1.57.3 기능 목록 48번: RA RTC 시작 시각의 기본값을 PC 시각으로

- 원칙: `start`가 없으면 `HOST_TIME`, `'SIMULATION'`이라고 적혀 있을 때만 2000-01-01·Open이 RTC를 멈춤. `ra-config.js` `RA_RTC_DEFAULTS.start='HOST_TIME'`, `emu/ra6e1/rtc.js` `rtcPowerOn`, `fsp-interp.js` `R_RTC_Open`, `ra-generator.js`의 `RTC_CFG_OPEN_SET_CLOCK_SOURCE`(RTC 스택이 있고 SIMULATION이 아니면 0, 그 밖에는 1) 네 곳의 조건을 같은 방향으로 맞췄다.
- 이미 `start:'SIMULATION'`으로 저장된 프로젝트는 변환하지 않는다(검증이 `start`를 채워 저장하므로 기존 RTC 프로젝트는 대부분 SIMULATION으로 남는다). 선택 칸의 항목·순서·문구는 그대로다.
- 예제 `ra_rtc_clock`은 `start:'SIMULATION'`을 명시한 채 유지(스스로 23:59:55로 맞추는 결정적 예제, 픽스처·parity가 그 설정). PC 시각으로 돌려도 출력·알람은 같고, 에뮬레이터에서 각 줄이 약 0.2 ms 이르다(Open이 클록 소스 설정·정지를 건너뛰어서로 추정).
- 부수 효과: RTC 스택이 없는 RA 프로젝트의 에뮬레이터 RTC 카운터도 PC 시각으로 켜진다(`rtcStart`가 undefined). RTC 이벤트는 IELSR이 들을 때만 생겨 동작에는 드러나지 않는다.

## 1.57.2 기능 목록 47번: 생성 전 "지워질 줄" 목록과 "ARM GCC 빌드에서만 반영" 안내 제거

- **CI 감사 범위**: "Reject vulnerable locked dependencies"는 `npm audit --omit=dev --audit-level=low` — 앱에 들어가는 의존성만 막는다(빌드 도구의 권고는 릴리스를 막지 않음, 2026-11-18 사용자 결정). 1.57.1은 이 단계 실패로 게시되지 않았고 46번은 1.57.2에 실렸다.

- 1.51.0(45번 ④·⑤)이 넣은 두 가지를 지웠다. ① HAL 코드 생성 확인 창의 목록: `pinout-ui.js`의 `showLoss`와 호출, `index.html`의 `#hal-replace-loss`, `ide.css`의 `.hal-replace-loss`. 확인 창은 예전처럼 main.c에 코드가 있을 때만 뜬다(코드가 비어 있으면 바로 생성). ② 해석기 안내 문구: `app-run.js`의 실행 시 경고 로그(`armNoted`), `ide-ui.js`의 저장 안내 끝 문장과 파일 경로 줄의 " · ARM GCC 빌드에서만 쓰임".
- 그대로 둔 것: 다시 생성 규칙(`generationPlan`·`regenerateOverrides`, USER CODE 유지 병합), `armOnly`(`hal-source.js`에서 해석기가 그 파일을 빼는 동작), 그리고 `report`·`lostLines` — 생성한 **뒤** 출력 로그의 "다시 생성하며 USER CODE 구역 밖에서 고친 줄을 지웠습니다(Ctrl+Z로 되돌리기)"(`app.js` apply)가 쓰고 있어 남겼다. 이 로그도 뺄지는 사용자 결정이 필요하다.

## 1.57.1 기능 목록 46번: 편집기의 USER CODE 구역 밖 흐림 표시 제거

- 1.51.0(45번 ③)이 넣은 "구역 밖 줄을 55% 투명도로" 표시를 대체 표시 없이 지웠다: `code-editor.js`의 `faded` 데코레이션·`fade`/`fadeSoon`·호버 문구와 옵션 `isRegenerated`·`outsideRanges`, `ide.css`의 `.outside-user-code-text`, `project-overrides.js`의 `outsideRanges`, `ide-ui.js`가 넘기던 두 옵션(다른 곳에서는 쓰지 않았다).
- 45번의 나머지(바로 고치기, 고친 파일만 저장, 생성 전 경고, 해석기 안내, 트리 ●, 원본으로 되돌리기)와 파일 경로 줄의 "다시 생성하면 USER CODE 구역 밖은 새로 써짐" 안내는 그대로다.

## 1.57.0 기능 목록 39번: RA 데이터 플래시(r_flash_hp)

- **결정**: 데이터 플래시 내용은 다시 실행해도 남긴다. 실행이 끝날 때(정지, 오류로 멈춤, 프로젝트 교체, 창 닫기 전) 프로젝트 최상위 `dataFlash`에 쓴 4바이트 단위만 `[{at, hex}]`로 저장한다(RA 프로젝트만, `mcu` 밖이라 저장해도 재빌드하지 않음, 붙어 있는 run은 불러올 때 합침, null은 없는 것). 실행 취소·다시 실행은 현재 `dataFlash`를 유지하고, "데이터 플래시 지우기"와 예제 적용 단계만 내용을 함께 되돌린다.
- **내용 모델** `src/ra-data-flash.js`: `RaDataFlash`(bytes, blank, `erase`·`program`·`load`·`encode`·`apply`·`changed`), `validateDataFlash`, `RA_DF_BASE/SIZE/BLOCK/UNIT`(0x08000000, 8 KB, 64바이트 블록, 4바이트 단위), `RA_DF_TIME_US`(FSP 최대값의 1/10).
- **에뮬레이터** `src/emu/ra6e1/flash.js` `Faci`: 플래시 시퀀서 레지스터·명령 영역(0x407FE000·0x407E0000), 이벤트 FCU_FIFERR 0x30·FCU_FRDYI 0x31. `bus.js`: `dataFlashStore`·`onDataFlashRead`, 대입은 한 번 안내하고 무시(`flashWriteHook`), 데이터 플래시 주변 64 KB에서 끝을 넘는 접근은 안내 뒤 폴트, 디버거 메모리 편집(`poke`)은 그 단위를 쓴 것으로 표시. `soc.js`: FWEPROR 리셋 값 0x02, C 캐시 CCAFCT 즉시 완료.
- **설정·생성**: `mcu.peripherals.FLASH {bgo, callback, readyPriority, errorPriority}`(`validateFlash`). `ra-generator.js` `flashOf`·`flashDecl`·`flashInstance` → g_flash0, r_flash_hp_cfg.h(코드 플래시 프로그래밍은 끔), BGO일 때만 벡터 FCU_FRDYI·FCU_FIFERR를 맨 뒤에 추가.
- **해석기** `src/fsp-flash.js`: r_flash_hp.c를 함수 단위로 옮겨 에뮬레이터와 같은 FACI 모델 위에서 돌린다(`FLASH_METHODS`를 `FspAdapter.prototype`에 붙임). 데이터 플래시 주소 캐스트는 `runtime.js`의 `api.memory` 훅이 주소를 가진 읽기 전용 뷰 포인터를 돌려주고, 다른 포인터 형으로 캐스트·대입하면 그 형으로 다시 읽으며 정수 캐스트·비교·빼기는 주소로 한다. 플래시에서 읽는 char는 부호 없음(ARM과 같음).
- **모든 해석기에 적용된 변화**(`runtime.js`·`parser`·`hal-stdio.js`): `&p[i]`가 포인터의 시작 위치를 더한다(이전에는 `p = buf + 4; &p[1]`이 `buf[1]`), 사용자 enum은 ARM GCC처럼 값에 맞춘 1·2·4바이트(`sizeof(형)`, 구조체 배치, 구조체↔바이트 memcpy·memcmp; `sizeof(enum 변수)`는 그대로 4), `signed char`는 `int8_t`로 읽는다.
- **지원하지 않음**: 코드 플래시 프로그래밍(`FSP_ERR_INVALID_ADDRESS`·`FSP_ERR_UNSUPPORTED`), ID 코드, 액세스 윈도, 스타트업 영역, P/E 중단·재개, 해석기의 `uint8_t const *` 선언·비트필드·`flash_cfg_t.p_callback` 직접 선언. 남은 차이: 범위 밖 읽기는 두 엔진이 같은 안내를 내지만 에뮬레이터는 HardFault에서 일시정지, 해석기는 오류로 멈춘다.
- UI `ra-pinout-ui.js`: New Stack → Storage → Flash (r_flash_hp), 카드의 "데이터 플래시 지우기"(`[data-ra-flash-clear]`). 예제 `ra_flash_counter`. 시험: `tests/unit/ra-flash.test.js`, `tests/interp/c-idioms-9.test.js`, `tests/firmware/firmware-ra6e1.test.js`(픽스처 ra_flash_counter), `tests/toolchain/ra-flash.test.mjs`(묶음 3), parity `ra_flash_counter`(묶음 6), `tests/e2e/ra-flash.e2e.test.mjs`.

## 1.56.0 기능 목록 37번: RA 저전력 모드(r_lpm)와 IRQn-DS로 깨우기

- **설정·생성**: `ra-config.js`의 `mcu.peripherals.LPM {enabled, mode SLEEP|STANDBY|DEEP, wake[], ioKeep, power DEEPCUT0|1|3, cancel[], cancelRising[]}`(`validateLpm`, `RA_LPM_WAKE`·`RA_LPM_CANCEL` 비트, `raDsPin`, `raLpmMask`; 꺼진 스택은 내용으로 거부하지 않음). `ra-generator.js`: `lpmOf`·`lpmDecl`·`lpmInstance` → g_lpm0, r_lpm_cfg.h. UI: New Stack → Power → Low Power Modes(Standby·Deep 카드에 "스택 없음 / PCLKB로 셈" 안내).
- **에뮬레이터** `src/emu/ra6e1/lpm.js`(LowPower): SBYCR·DPSBYCR·DPSIER·DPSIFR·DPSIEGR, WFI일 때만 모드 진입(WFE는 Sleep만), 주변장치 freeze/thaw(Standby·Deep 동안 SysTick도 정지), 깨우기 소스(WUPEN)와 해제 소스(DPSIER, IRQn-DS 핀 엣지) → Deep 해제는 `systemReset('DEEP_STANDBY')`와 RSTSR0.DPSRSTF. PIN 리셋을 포함해 모드가 끝나면 멈춘 LOCO RTC를 다시 시작. 깨운 인터럽트 이름은 `FirmwareSession`이 넘긴 `raVectors` 이름(`options.vectorNames`). `machine.step()`(STM32와 공용)은 자는 동안 대기 중인 리셋을 처리한다.
- **해석기** `src/fsp-interp.js`: R_LPM_Open·Close·LowPowerReconfigure·LowPowerModeEnter·IoKeepClear, `__WFI`·`__WFE`(예외마다 다음 WFE 한 번은 지나감), RSTSR0 읽기와 0 쓰기로 지우기, DPSIFR0~3 읽기·지우기, `R_BSP_RegisterProtectEnable/Disable`(아무 일도 하지 않음), `inheritReset(old, runtime)`. 콜백 안의 LowPowerModeEnter도 그 자리에서 진입하고(Deep은 해제 리셋까지, Sleep·Standby는 더 높은 우선순위 요청까지), 대기 중인 요청이 있으면 진입하지 않는다. IOKEEP 유지 중에는 핀 설정과 GPT PWM을 미뤘다가 IoKeepClear 때 적용.
- **동작 변화**: 정지 제어를 켠 워치독은 맨 `__WFI` 슬립에서도 멈춘다. 로그 문구는 `src/ra-lpm.js`.
- **지원하지 않음**: Snooze, LVD·USBFS·IIC0·AGT 비교 일치 소스, 해석기의 64비트 깨우기 마스크. 남은 차이: 해석기의 DPSIFR은 모드를 해제한 소스만 세움, RSTSR1은 읽기만.
- 예제 `ra_lpm_deep`. 시험: `tests/unit/ra-lpm.test.js`·`ra6e1-lpm.test.js`·`ra-lpm-interp.test.js`, `tests/toolchain/ra-lpm.test.mjs`(18개: 처음 4개는 묶음 5, 검토 프로그램은 묶음 1·4·7), parity `ra_lpm_deep`(묶음 2), `tests/e2e/ra-lpm.e2e.test.mjs`.

## 1.55.0 기능 목록 33번: RA I2C 슬레이브(r_iic_slave)와 ESP32 Wire 마스터

- **설정·생성**: IIC0·IIC1 카드에 Master/Slave 모드(`ra-config.js`: 슬레이브 주소, 콜백, 우선순위; 마스터 채널과 같은 콜백 이름은 인자 형식이 달라 거부). New Stack → Connectivity의 I2C Slave, Summary. `ra-generator.js`: g_i2c_slaveN(hal_data), 벡터는 기존 번호 뒤에 추가, r_iic_slave_cfg.h, raInstances. clock_settings는 마스터와 같은 CKS/BRL에 필터 0단(RASC 계산식은 대조하지 못함).
- **에뮬레이터** `src/emu/ra6e1/iic.js`: 슬레이브 주소 일치·RDRF/TDRE·ACKBT·TEND·NACKF·STOP·타임아웃, 내부 리셋(IICRST+ICE)은 설정을 유지, 모듈 스톱(MSTPCRB IIC0 b9·IIC1 b8, R_IIC_SLAVE_Close 뒤)이면 주소에 응답하지 않음. 다른 보드 마스터용 인터페이스 `soc.i2cs`(slaveListens·slaveAddress·slaveWrite·slaveRead·slaveStop·slaveInfo).
- **해석기** `src/fsp-interp.js`: R_IIC_SLAVE_Open·Read·Write·CallbackSet·Close — r_iic_slave.c의 ISR 순서대로 콜백 이벤트(RX/TX REQUEST·MORE_REQUEST·COMPLETE·ABORTED)와 바이트 수. Read 없는 쓰기는 그 바이트까지 ACK, 콜백 안에서 Close하면 남은 이벤트 없음. 슬레이브는 한 번에 한 채널만 Open(두 번째는 안내 오류).
- **ESP32 Wire 마스터** `src/esp32-sketch.js`: `Wire.begin()`·`Wire.begin(sda, scl)`는 마스터, 인자 1개는 슬레이브. `endTransmission`·`requestFrom`은 `runtime.js`의 `libraryInvoke` 훅으로 도는 대기 제너레이터 — 에뮬레이터에서는 바이트마다 슬레이브가 가져가기를 기다린 뒤 ACK를 읽고 NACK이면 멈춘다(읽기는 클록 스트레칭 대기). 닿는 범위: 주 보드 슬레이브(RA 두 엔진, STM32 해석기, STM32 에뮬레이터는 `slaveInfo`만 넣고 실행 확인 못 함), 보조 ESP32, 보조 STM32(시뮬레이터 세션). 에뮬레이터로 도는 보조 STM32와 I2C 부품에는 닿지 않는다.
- `src/buses.js`: 0바이트 쓰기(주소+STOP)를 보드 슬레이브에 선택 훅 `i2cProbe`로 알림.
- STM32 NUCLEO 마스터 ↔ RA 슬레이브 예제는 없다: RA 프로젝트에 STM32 보조 보드를 둘 수 없다(`app-circuit.js`).
- 예제 `ra_iic_slave`(ESP32 마스터 ↔ RA 슬레이브). 시험: `tests/unit/ra-iic-slave.test.js`(+ helpers), `tests/toolchain/ra-iic-slave.test.mjs`(묶음 2), parity `ra_iic_slave`(묶음 5), `tests/e2e/ra-iic-slave.e2e.test.mjs`.

## 1.54.0 기능 목록 34·35번: RA RTC(r_rtc)·워치독(r_wdt·r_iwdt)과 리셋 기반(G3)

- **리셋 기반(G3)**: 코어의 리셋 요청(SYSRESETREQ, 워치독)이 `soc.prepareReset`을 거쳐 실행 로그 "MCU 리셋"과 원인을 남긴다(`machine.onResetRequest`, STM32와 같음). RSTSR0(PORF)·RSTSR1(IWDTRF b0·WDTRF b1·SWRF b2)·RSTSR2(CWSF)는 실제 레지스터(리셋을 지나도 남고 0을 써서 지움). 옵션 설정 메모리 0x0100A100~(OFS0)는 ELF가 쓴 대로 읽는다(`bus.optionBytes`). `soc.raiseEvent`/`soc.listens`가 주변장치의 ICU 이벤트를 한곳으로 모은다(36번 ELC·DTC·DMAC가 여기에 붙는다). `cpu.run`은 슬립 중에도 대기 중인 stop(리셋)을 돌려준다 — WFI로 자는 동안의 워치독 리셋(STM32 IWDG 공용 경로).
- **워치독(35번)**: 설정 `mcu.peripherals.WDT`/`IWDT` {startMode, timeout, clockDiv, windowStart, windowEnd, reset RESET|NMI, stopInSleep, callback}(`ra-config.js` `validateWdt`·`raWdtTiming`·`raOfs0`). IWDT는 RA6E1에서 OFS0 자동 시작만(레지스터 시작 없음 — 꺼진 IWDT는 IWDTRR을 무시). Reset 출력이면 콜백 이름은 비운다(FSP Open이 p_callback NULL을 요구). 생성: g_wdt0/g_iwdt0, r_wdt_cfg.h·r_iwdt_cfg.h, bsp_mcu_ofs_cfg.h의 OFS0. 에뮬레이터 `src/emu/ra6e1/wdt.js`(WDTRR 0x00→0xFF, WDTCR(CKS는 4비트 b7:4)/SR/RCR/CSTPR, 언더플로·창 밖 새로 고침 → 리셋 또는 NMI; NMIER가 꺼진 동안 세워진 NMISR은 켤 때 걸림). 해석기 `fsp-interp.js` R_WDT_*/R_IWDT_*(리셋은 `yield {kind:'reset'}`로 프로그램을 처음부터, 10번 반복되면 멈춤). `R_SYSTEM->RSTSR1` 읽기만 해석기에서 허용(쓰기는 안내 오류). 창 끝 경계는 두 엔진이 같다(끝 위치 값은 창 안).
- **RTC(34번)**: 설정 `mcu.peripherals.RTC` {clockSource LOCO|SUBCLOCK, start SIMULATION|HOST_TIME, freqCompare, callback, alarmPriority·periodicPriority·carryPriority}. FPB-RA6E1은 서브 클록이 돌지 않아(E25/E26 열림) 기본은 LOCO. SIMULATION은 2000-01-01 00:00:00에서 멈춘 채 시작(프로그램이 CalendarTimeSet), HOST_TIME은 PC 시각으로 돌고 있는 RTC. 생성: g_rtc0, 벡터 RTC_ALARM·RTC_PERIOD·RTC_CARRY(맨 뒤에 추가), r_rtc_cfg.h. 에뮬레이터 `src/emu/ra6e1/rtc.js`(BCD 달력, RCR1·RCR2·알람 레지스터, 이벤트 0x54~0x56; MCU 리셋에도 시각이 남음; 인터럽트 대기는 소스당 1비트, 같은 순간이면 알람이 주기보다 먼저). 해석기 R_RTC_* 11개(달력은 에뮬레이터 모델을 그대로 씀).
- 설정 창: New Stack에 Monitoring · System(Watchdog, Independent Watchdog, Realtime Clock), Clocks 탭의 저속 클록 표. 예제 `ra_wdt_reset`, `ra_rtc_clock`.
- 시험: `tests/unit/ra-wdt.test.js`·`ra-rtc.test.js`·`ra6e1-reset.test.js`, `tests/toolchain/ra-wdt-rtc.test.mjs`, `tests/e2e/ra-wdt-rtc.e2e.test.mjs`, 픽스처 `ra_wdt_reset`·`ra_rtc_clock`.

## 1.53.1 부품 검색에 다른 보드

- 부품 목록 끝에 "다른 보드" 카드(ESP32 2종, Raspberry Pi 5, STM32 보드)를 넣고 같은 검색창으로 거른다: `src/part-library.js` `boardLibrary`·`searchBoards`(이름·칩·모듈·한글 낱말), `src/app-examples.js` `filterParts`·`BOARD_LIBRARY`, `src/app.js`(카드와 클릭 연결 — `[data-devboard-add]`가 부품 보기와 보드 보기 두 곳에 있다). "보드와 핀 → 다른 보드 추가"는 그대로.
- 시험에서 `[data-devboard-add=…]`를 누를 때는 `#devboard-options` 또는 `#part-list`로 한정한다.

## 1.53.0 기능 목록 32번: RA SPI(r_spi·r_sci_spi)

- **설정·생성**: `src/ra-config.js`(SPI1·SCI9 SPI 옵션, `raUartChannels`, 콜백 인자 형식 충돌·FSP ISR/API 객체 이름 검사), `src/ra-generator.js`(g_spi1·g_sci_spi9, `raInstances`의 spis·sciSpis), `src/ra-pinout-ui.js`, `src/ra-assistance.js`, 예제 ra_spi_memory.
- **에뮬레이터**: `src/emu/ra6e1/spi.js`(RSPI, 마스터 + SCKASE면 SPRF=1 동안 RSPCK 정지), `sci.js` 동기 모드, `soc.js` 배선.
- **해석기**: `src/fsp-interp.js` R_SPI_*·R_SCI_SPI_*. 바이트 교환은 에뮬레이터 `exchangeFrame` 규칙, 파형은 `src/signals.js` `encodeSpiFrames`와 `SignalRecorder.span`(전송 구간별 폭·비트 순서, 4분의 1씩 잘라냄), 노이즈는 STM32와 같은 NoiseModel.
- 시험: 단위 ra-spi·ra-names·fsp-interp(SPI)·emu ra6e1-rspi, 툴체인 ra-spi(50/25/12.5 MHz 포함)·fsp-interp-parity(ra_spi_memory, 6묶음), E2E ra-spi.

## 1.52.0 기능 목록 42번: RA 프로젝트를 내장 해석기로, FSP 모듈 준비

- **해석기(`src/fsp-interp.js`)**: FspAdapter(HalAdapter와 같은 인터페이스). 프렐류드 헤더 `hal_data.h`·`common_data.h`·`bsp_pin_cfg.h`·`vector_data.h`(`hal-source.js`가 프로젝트에 같은 이름 헤더가 없을 때만 씀). `session.js`가 FSP 프로젝트에 FspAdapter와 합성 main(R_BSP_WarmStart → hal_entry)을 쓴다. `runtime.js` 반복문 시간 규칙은 `program.fsp`일 때만 바뀐다(STM32는 그대로).
- **UI(`native-ide-ui.js`)**: FSP 프로젝트도 실행 방식 선택, 도구가 없으면 `fspFallback`(도구·프로젝트·대상이 바뀌면 다시 확인).
- **FSP 모듈 준비(G1)**: `desktop/tool-manifest-fsp.json`에 32~41번 드라이버(renesas/fsp 같은 v6.6.0 커밋, BSD-3-Clause), 설치 확인 파일을 `r_spi.c`로 바꿔 예전 설치가 다시 받게, `ra-build.cjs`는 없는 모듈을 한국어로 알림. FreeRTOS 커널은 renesas/fsp에 없어 38번 때 따로.
- 시험: 단위 `fsp-interp`·`fsp-prelude-values`(설치된 FSP 헤더와 ARM GCC `_Static_assert`로 값 대조), 툴체인 `fsp-interp-parity`(5개로 나눠 펌웨어 1~5묶음), E2E `ra-interpreter`. E2E 하네스 기본 엔진이 해석기라 에뮬레이터를 보는 `ra6e1`·`build-failure`는 `launch({simEngine:'gcc'})`.

## 1.51.0 기능 목록 45번: 프로젝트 구조의 모든 파일을 바로 고치기, 새 프로젝트 기본값 UART

- **새 프로젝트 기본값(2026-11-12 사용자 결정 "기본값도 UART로")**: `blankProject`가 `consoleUart`로 USART2(PA2/PA3, 115200)를 켜고 생성기의 UART 인사말 없이 main.c를 만든다(`_write`/`_read` 포함). `exampleProject`는 콘솔 없이(예제는 적용 때 `consoleExample`). 코드 초기화(`code-reset.js`)는 USART2가 켜져 있으면 생성된 `_write`/`_read`를 남긴다. 장치 Docs의 NeoPixel 클록 검사는 콘솔 핀을 사용자 핀으로 보지 않는다(`mcu-config.js` `userPins`).
- **에뮬레이터**: USART RTS 핀은 CR3 RTSE일 때만 출력(`emu/stm32f446/usart.js`, F103 공용). 전에는 USART2가 켜지면 F103의 PA1(TIM2_CH2)을 가렸다.
- **45번 데이터**: `firmware.files`의 항목에 `origin`('gen' | 'sdk'), `of`(SDK 경로), `base`(다시 생성되는 gen 파일이 고쳐지기 시작한 생성 원본 — 다시 생성할 때의 기준). 검증·한도는 `project.js`(SDK 파일 4 MB 따로), 프로젝트 파일 12 MB(`workspace.cjs`·`main.cjs`·`native-ide.cjs`·`app-files.js`), 작업 폴더의 소스 파일 하나 4.5 MB.
- **편집(`code-editor.js`)**: 외부 모델(생성 보기·SDK 파일)이 `canEdit`이면 편집 가능, 첫 변경에서 `adopt` → `onExternalEdit`(`ide-ui.js` `adoptExternal`: 이름은 트리 경로, 같은 이름 파일 거부, 검증 뒤 저장) → 프로젝트 파일로 이어서 편집. 흐림 표시는 1.57.1에서 뺐다(기능 목록 46번). RA·.ioc는 `readOnlyMessage`.
- **규칙(`project-overrides.js`)**: `regenerated`/`fileKind`, `armOnly`, `regenerateOverrides`(gen/sdk 출처의 다시 생성 파일만, `keepUserCode`, 같으면 저장 안 함), `generationPlan`·`lostLines`(생성 전 경고), `outsideRanges`. 생성기 쪽: it.c·main.h 보기(`build-environment.js`)와 주변장치 쌍(`peripheral-files.js`)에 CubeMX의 USER CODE 구역.
- **생성(`pinout-ui.js` `plan`, `app.js` apply의 `files`·`report`, `firmware-import.js`; 확인 창의 목록 `showLoss`는 1.57.2에서 뺐다)**, **트리(`ide-ui.js` `projectRows`의 `edited`, `treeMenu`, `revertToOriginal`)**, **해석기 안내(`app-run.js`, 1.57.2에서 뺐다)**.
- **빌드(`native-build.cjs`)**: 고친 SDK 헤더가 있는 폴더에는 그 SDK 폴더의 다른 헤더를 복사해 넣는다(SDK 헤더끼리의 `#include "…"`가 고친 헤더를 보게). 고친 hal_conf.h가 템플릿의 HSE 가드를 가지면 `-DHSE_VALUE=8000000U`.

## 1.50.0 기능 목록 44번: printf·입력을 UART(USART2)로

- **해석기(`hal.js`)**: `invoke`가 `printf`·`puts`·`putchar`를 `stdout()`으로 보낸다 — 프로그램에 `_write`가 있거나 ITM이 아닌 `__io_putchar`가 있을 때(`stdoutHook`; 생성된 ITM `__io_putchar`는 전처럼 콘솔로 바로). `stdoutText`에 모았다가 줄 끝·1024자·`fflush`·비버퍼(`setvbuf … _IONBF`)에서 `flushStdout`이 UTF-8 바이트를 128바이트씩 `_write(1, ptr, len)`로 넘긴다. `scanf`·`getchar`는 `stdin()` — `stdinChar`가 `_read(0, buf, 1)`(또는 `__io_getchar`)를 불러 한 글자씩 받고, `scanf`는 Enter까지 한 줄을 모아 `sscanf`로 값을 넣는다. `blocking`의 `HAL_UART_Transmit`은 인터럽트 콜백 안에서도 된다(시간은 흐르지 않음). 상수 `stdin`·`stdout`·`stderr`·`_IONBF`·`EOF`, `ITM_SendChar`(줄 단위로 콘솔).
- **생성기(`hal-generator.js`)**: `stdioUart(config)` — USART2가 비동기이고 송신 가능하면 `_write`(와 수신 가능하면 `_read`), 아니면 ITM `__io_putchar`. 재생성 때 사용자 구역의 `_write`·`_read`·`__io_getchar`가 생성분을 대신한다(`c-source-edit.js` `dropShadowedCallbacks`).
- **예제(`hal-examples.js` `consoleExample`, `mcu-config.js` `consoleUart`)**: `applyHalExample`과 `applyLectureExample`이 예제를 프로젝트로 만들 때 부른다. USART2·PA2·PA3이 비어 있으면 Pinout에 켜고, 생성기가 USART2만으로 만든 조각(핸들, 핀 설정을 넣은 `MX_USART2_UART_Init`, `_write`, `_read`)을 코드에 끼우고 ITM `__io_putchar`를 뺀다. 재생성하지 않는 이유: 몇몇 예제가 Pinout에 없는 값으로 초기화 코드를 손본다(재생성하면 ADC 스캔 설정 등이 사라졌다). `recipeFor`(Docs 병합 견본)와 `halExampleFor`는 그대로다. `applyHalExample(project, kind, {console:false})`는 콘솔 없이.
- **표시(`uart-text.js`)**: `uartLineText(bytes)`(출력 창·추가 보드 로그: UTF-8 글자는 글자로, 나머지는 `\xNN`), `uartMonitorText(codes)`(직렬 모니터).
- 시험 도우미 `tests/unit/helpers/console.js` `consoleSink(out)`: 콘솔 줄과 USART2 송신 줄을 같은 배열에 모은다(printf 출력을 읽는 시험들이 쓴다).
- 그대로 둔 것: `dma_uart_echo`·`noise_errors`(ITM), 주 보드가 숨겨진 강의 예제, 빈 새 프로젝트(USART2 꺼짐).

## 1.49.0 기능 목록 43번: STM32 주변장치별 .c/.h 분리 생성

- **`src/peripheral-files.js`**: `splitMain(text)`가 한 파일짜리 생성 `main.c`에서 핸들 줄·`static void MX_*_Init` 원형·정의를 잘라 `{main, files}`로 나눈다(파일 이름은 CubeMX처럼 종류별: usart·i2c·spi·tim·adc·dac·dma·rtc·iwdg·wwdg·sdio·dcmi·gpio). DMA 핸들은 `dma.c`에 두고 그것을 쓰는 쌍이 `dma.h`를 포함한다. `generatedSources(project)`는 빌드가 더할 쌍 — 프로젝트 소스가 그 헤더를 포함할 때만, 같은 이름의 프로젝트 파일이 없을 때만, 프로젝트가 그 `MX_*_Init`을 정의하지 않을 때만(`.c`). `halFiles(project)` = 프로젝트 파일 + 그 쌍.
- **쓰는 곳**: 해석기 `compileHal` 호출(`session.js`, `app.js` 문법 검사, `ide-ui.js` 빌드), ARM 빌드(`desktop/native-build.cjs`가 파일 목록에 더해 빌드 폴더에 쓰고 컴파일), 프로젝트 구조(`ide-ui.js` 환경 파일 목록에 `Core/Inc`·`Core/Src`로).
- **옵션**: `mcu.coupleFiles`(true일 때만 저장, `validateMcu`), `generateHal`이 켜져 있으면 `splitMain(...).main`을 돌려준다(`minimal` 생성은 한 파일 그대로). Pinout 창 `#pinout-couple`. `.ioc`: `ProjectManager.CoupleFile`.
- **오류 안내(`hal-source.js`)**: 쌍의 헤더 이름인데 파일이 없으면 "Pinout에서 해당 주변장치를 켜면…"을 붙인다.
- 쌍은 프로젝트에 저장하지 않는다(읽기 전용 생성 파일). 고치려면 프로젝트 구조에서 복사.
- 시험: 단위 `peripheral-files`, 툴체인 `peripheral-files`(묶음 6), E2E `peripheral-files`, 공용 강의 프로젝트 `tests/fixtures/lecture-ds3231.js`.

## 1.48.0 기능 목록 29번: MCU 보드 회전

- **기하(`geometry.js`)**: 표면(주 보드)은 원점(돌리기 전의 왼쪽 위 모서리)에서 `translate(origin) rotate(r) scale translate(-base)`로 그린다. `surfacePoint`·`surfaceTransform`이 `surfaces.board.rotation`을 쓰고, 돌린 보드의 원점은 보이는 상자의 왼쪽 위가 아니므로 상자가 필요한 곳은 `surfaceBounds`·`surfaceCentre`를 쓴다(화면 맞춤, 새 보드 놓을 자리, 예제 배치). `matrixOf`는 90° 배수에서 cos·sin을 정확히 0·±1로 둔다(네 번 돌리면 정확히 제자리).
- **회전(`surface-move.js`)**: `rotateBoard(project,delta)` — 중심을 지키도록 원점을 다시 잡고, `resizeObject`에 `rotation`을 넘겨 `board:` 핀에만 꽂힌 부품을 같은 변환으로 옮긴다. 보드 핀(과 그 부품)끼리 이은 배선의 꺾임점도 같은 변환. `rotateDevboard(project,id,delta)` — 부품 보드(ESP32·라즈베리파이·추가 STM32)를 중심으로 돌리고 그 핀에만 꽂힌 부품·꺾임점을 함께 돌린다.
- **`resize.js` `resizeObject`**: 표면을 `{...fields,...destination}`로 덮어써 이름·ST-LINK 시리얼이 지워지던 것을 고쳤다(다른 필드 유지).
- **UI**: `app-circuit.js` `rotateSelected`가 선택 `{type:'surface',id:'board'}`를 처리(끄는 중·실행 중·숨긴 보드는 제외). `inspector.js`의 주 보드·추가 STM32 보드 화면에 방향(`#board-rotation`)과 `#rotate-part`. 인스펙터 키에 표면의 회전값을 넣어 돌릴 때 다시 그린다. `render.js` `stm32DevboardSvg`가 `rotate(p.rotation)`.
- **교체(`stm32-boards.js` `swapStm32`)**: 표면의 중심·회전 ↔ 부품의 x/y·rotation을 서로 옮긴다.
- **검증(`project.js`)**: `surfaces.board.rotation`과 STM32 보드 부품의 `rotation`은 0·90·180·270.
- 시험: 단위 `board-rotation`(8개), E2E `board-rotation`.
- **CI 동시 작업 20개(1.48.0 뒤)**: 검사 2 + 펌웨어 7 + ESP32 3 + E2E 7 + 패키지 1. 21개였을 때 한 작업이 러너를 70초 기다렸다. 묶음을 늘릴 때는 다른 묶음을 줄여 20개를 넘지 않게 한다(단위 `toolchain-shards`가 센다). 전체 3.8분.
- **CI 수정**: 1.47.0은 펌웨어 묶음 1이 끝나지 않아 게시되지 않았다(파일 없는 `node --test`가 모든 시험을 실행). `toolchain-shard.mjs` `shardRuns`가 통째 파일이 없는 묶음에는 그 실행을 만들지 않는다. 1.47.0의 변경은 1.48.0 Release에 들어 있다.

## 1.47.0 기능 목록 25~28·30·31번: 탭 닫기, 소스 파일 트리, 트리 들여쓰기, FPB-RA6E1 회로도, 빌드 실패 단추

- **25·26번 열린 탭(`ide-ui.js`)**: `closedTabs`(닫은 탭 이름)와 `emptyTabs`(마지막 탭까지 닫음). `tabsView`는 닫지 않은 프로젝트 파일·보드 프로그램과 읽기 전용 탭(`sdk:<file>`)을 `<span data-tab-id>`로 그리고 끝에 `#tabs-more`. `closeTabs(ids)`는 읽기 전용 탭을 먼저 닫고(닫을 때마다 줄을 다시 그리며 화면의 파일에 탭을 돌려주므로) 이름을 닫은 뒤, 화면의 탭이 닫혔으면 오른쪽 → 왼쪽 순으로 가까운 탭을 연다. `select()`는 닫힌 탭을 다시 연다. 메뉴는 `#tab-menu`, 빈 화면 안내는 `#editor-empty`(`#code-panel.no-tabs`). 명령 `editor.closeAll`(Ctrl+K W) → `ide.closeAllTabs`. `reset()`이 상태를 지운다.
- **28번 소스 파일 트리(`ide-ui.js` `sync`)**: 파일 이름의 폴더로 트리를 만들어 `<details class="tree-folder" data-src-folder>`로 그린다. 접은 폴더는 `sourceFolded`.
- **27번(`ide.css`, `shell.css`)**: `#build-file-list`·`#ra-assist-list`가 같은 규칙(목록 `padding-left:24px`, `.tree-children`이 5+1+6 = 12 px와 안내선, 파일 단추 `padding-left:14px`). `#file-tree`는 셸 테마에서 같은 간격.
- **30번(`engine.js`, `pins.js`, `ra-pinout-ui.js`)**: FPB 분기에 P205·P014 10 kΩ 풀업, LED 직렬 10 kΩ. 헤더 J2-3의 신호가 `P014`.
- **31번(`app-run.js` `startRun`)**: 빌드 분기 `finally`에서 `refresh()`.
- **CI**: 펌웨어 7묶음(`ra-course`의 "모든 FSP 예제 + 채터링" 시험이 한 묶음, 나머지 `ra-course`는 이름을 나열한 패턴으로 다른 묶음 — 부정 전방탐색 패턴은 `--test-name-pattern`에서 걸러지지 않았다).
- 시험: E2E `tabs`·`build-failure`·`project-structure`(들여쓰기, 소스 트리)·`folder-import`, 단위 `fpb-ra6e1-board`.
- 남은 것: 29번(MCU 보드 회전).

## 1.46.6 강의 화면 대조, 오류 케이스 시험, CI 작업 분할

- **FSP 디버그 시작(`firmware-session.js` `debugStep('entry')`)**: RA(`this.ra`)는 main에 임시 중단점을 건 채 리셋 위치에서 `pause()`한다. 계속 → main에서 정지(`afterRun`이 임시 중단점 제거) → 계속 → 실행. STM32는 전처럼 main까지 달린 뒤 한 번 멈춘다.
- **템플릿(`ra-generator.js` `raHalEntry`)**: 두 번째 `#if BSP_TZ_SECURE_BUILD` 구간에서 `FSP_CPP_HEADER/FOOTER`를 뺐다(강의 화면, FSP 5.5). `raDefaultMcu`의 LED는 `drive:'HIGH'`.
- **예제의 Reserved 핀(`catalog-hardware-examples.js` `signal`, `advanced-examples.js`)**: `[F4 이름, F1 이름]`으로 `pins[pin].signal`을 넣는다.
- **CI**: 검사 3개, 펌웨어 6개(`npm ci --ignore-scripts`), ESP32 3개, E2E 7개, 게시 작업은 `scripts`만 체크아웃. `ra-course`가 길어져(강의 화면 시험, 모든 예제 + 채터링) 혼자 한 묶음이다.
- 시험: 펌웨어 `firmware-ra6e1`(디버그 시작 순서)·`firmware-system`(STM32는 main만), 툴체인 `ra-course`(강의 형태 hal_entry, 모든 예제 + 채터링 20 ms), 단위 `import-cases`, E2E `shell`(꺼낸 사이드바의 세 가지 복귀, 더블클릭이 열지 않는 경우)·`ra-new-project`(보드 전환, 템플릿 12개).

## 1.46.5 남은 한계 수정, 폴더 가져오기의 .s/.ld, ESP32 캐시

- **가져오기(`firmware-import.js`, `desktop/main.cjs`, `file-drop.js`)**: 폴더 가져오기가 `.s`(어느 폴더든, `startup` 폴더를 건너뛰지 않음)와 루트의 `.ld`를 읽어 넘기고, `importFirmware`가 이 보드 MCU의 것만 `firmware.files`에 넣는다(시작 파일 하나, 링커 스크립트 하나, `_RAM.ld` 제외). 나머지는 경고로 이름을 알린다. main.c 없이 `.s`/`.ld`만 고르면 거절.
- **Reserved 핀의 신호(`mcu-config.js`, `ioc-export.js`)**: `pins[pin].signal`(Reserved 핀에만, 이름 형식 검사). `importIoc`가 넣고 `exportIoc`가 `.Signal`로 쓴다. `unexportedPins(config)`는 신호도 시스템 신호도 없는 Reserved 핀.
- **float 리터럴(`c-types.js` `numberLiteral`)**: `f` 접미사 값에 `Math.fround`.
- **멤버 완성(`c-struct-fields.js` `inlineStructFields`)**: 형 이름을 못 찾은 한 단계 접근에서 `} name` 선언의 본문을 읽는다.
- **CI ESP32 캐시(`build-windows.yml`)**: 설치 뒤 `packages/esp32/tools/esp32?*-libs/<버전>/`의 내용을 지운다(폴더는 남겨 Arduino CLI가 도구를 설치된 것으로 봄). 캐시 키 `…-esp32only2-…`. 1,705 MB → 1,169 MB.
- 시험: 단위 `import-startup`·`ioc-reserved`·`c-struct-fields`, 해석기 `printf-formats`, E2E `completion`.

## 1.46.4 1·2·7번 오류 탐색 수정, E2E 분배

- **멤버 완성(`src/c-struct-fields.js`, `code-editor.js`, `desktop/sdk-index.cjs` `members`)**: `accessChain(커서 앞 글자)` → `declaredType(프로젝트 소스, 변수)` → `structFields(소스, 형)`. 형의 필드는 프로젝트 파일에서 먼저 찾고 없으면 IPC `sdk-members`(SDK 색인이 그 typedef가 있는 헤더를 읽어 파싱, 색인과 함께 캐시). 완성 제공자의 트리거 문자에 `.`·`>`를 넣었고, 멤버 접근이 아닌 `.`·`>`(1.5, a > b)에서는 목록을 열지 않는다. clangd가 켜져 있으면 이 제공자는 쓰이지 않는다.
- **RA 이름 검사(`ra-config.js` `raNameProblem`)**: C 예약어·표준 이름, `R_`·`BSP_`·`FSP_`·`IOPORT_`·`__` 접두사, 생성 인스턴스 이름(`g_ioport`, `g_uart9_cfg` …)을 핀 심볼·콜백에서 거절. 콜백이 핀 심볼과 같아도 거절.
- **ADC(`hal.js`)**: `s.eoc`(Start가 세우고 단일 모드의 Poll이 가져감). 없을 때 Poll은 3(HAL_TIMEOUT)과 한 번의 안내. 정지 상태 안내 문구는 연속/단일을 가린다.
- **CI E2E(`scripts/e2e-shard.mjs`)**: `dealE2e(files, jobs)`가 측정 시간 표(`E2E_SECONDS`, 없는 파일은 5초)로 느린 파일부터 가벼운 작업에 넣는다. 워크플로는 `node scripts/e2e-shard.mjs n/6`.
- 시험: 단위 `c-struct-fields`·`ra-names`·`adc-edge`·`e2e-shards`, E2E `completion`(멤버).

## 1.46.3 1~13번 오류 탐색 수정 3건, 패키지 빌드 시간, CI 작업 분할

- **`.ioc` 왕복(`mcu-config.js` `importIoc`, `ioc-export.js`)**: 파일의 키는 글자순이라 가져온 핀 순서가 PA10 → PA5였다. `importIoc`가 끝에서 `Mcu.PinN` 번호로 `config.pins`를 다시 줄 세우고(목록에 없는 핀은 뒤), 내보내기는 `Mcu.PinN`을 설정의 순서대로 쓴다. 순서는 설정의 일부다: `generateHal`이 그 순서로 초기화 코드를 쓰고 새 main 루프는 첫 출력 핀을 토글한다.
- **printf(`hal-stdio.js` `cFixed`, `cExponential`)**: double을 정확한 분수(가수/2^n, BigInt)로 보고 정수 연산으로 반올림한다(동률은 짝수). `toFixed`/`toExponential`은 동률에서 큰 쪽을 고른다. 정밀도 한계 17.
- **드롭(`file-drop.js`)**: `SOURCE`에 `.s`·`.ld`.
- **빌드(`scripts/build-package.cjs`, `scripts/clean-build.cjs`)**: `build:package`가 electron-builder API로 포터블 EXE를 만들며 `ELECTRON_BUILDER_COMPRESSION_LEVEL`을 5로 둔다(호출한 쪽이 정하면 그 값). 정리 스크립트의 허용 목록에 Electron 45의 `electron_wer.dll`.
- **CI**: 검사 2개(`--test-shard`, lint·audit·update-helper는 첫 작업), 펌웨어 5개, ESP32 3개, E2E 6개. 묶음은 `scripts/toolchain-shard.mjs`(같은 CPU에서 잰 시간으로 나눔; 각 작업이 `runner: <CPU> · benchmark: …` 한 줄을 출력하고, `node scripts/toolchain-shard.mjs benchmark`는 그 줄만 낸다). 전체 4.7분 → 3.3~3.6분(같은 커밋 세 번, [VERIFICATION](docs/VERIFICATION.md)).
- 시험: 단위 `examples-sweep`(예제 124개 × 보드 2개 = 247개 프로젝트: `.ioc` 왕복, 재생성, 핸들러 중복, 회로 생성, 드롭 이름), 해석기 `printf-formats`.

## 1.46.2 수정: 채터링 2 ms, CI 시간

- **채터링(`button-bounce.js`)**: 뒤집힘 횟수가 `floor((ms-1)/2)*2`라 2 ms에서 0이었다. `floor(ms/2)*2`로 바꿔 마지막 뒤집힘(새 상태)이 bounceMs 안에 온다.
- **CI(`scripts/toolchain-shard.mjs`, `.github/workflows/build-windows.yml`)**: 묶음 항목이 `[파일, 시험 이름 패턴]`일 수 있다 — 그 항목은 `--test-name-pattern`을 준 별도 실행으로 돈다. `arm-examples`의 보드별 시험 둘(68초·59초)을 묶음 1·2에 나눠 185/122/123초를 146/146/136초로 맞췄다. `tests/unit/toolchain-shards.test.js`가 나눈 파일의 모든 시험이 패턴 하나에만 걸리는지 확인한다. ESP32 스케치는 `dealSketches`(빌드 시간 표, 느린 것부터 가벼운 작업에)로 나눈다. ESP32 작업은 `npm ci --ignore-scripts`(Electron 내려받기·편집기 빌드 생략; 펌웨어 작업에도 넣었다가 되돌림), 패키지 작업은 `npm run build:package`(편집기는 `npm ci`의 postinstall이 이미 빌드). **실측으로는 CI 전체 시간이 줄지 않았다**(4.7분 → 4.9~6.2분, 러너마다 0.6~1.8배 차이) — [VERIFICATION](docs/VERIFICATION.md) "네 번 측정한 결론".

## 1.46.1 수정: 설정 적용 뒤 탐색기 갱신, Developer Assistance 드롭

- **적용 뒤 갱신(`ide-ui.js` `invalidate()`)**: Pinout·RA Configuration을 적용하면 앱이 `ide.invalidate()`만 부르는데, 여기서 트리(`buildFilesView`)·Developer Assistance(`assistView`)·열린 생성 파일(`editor.refreshGenerated`)을 다시 그리지 않아 이전 Stack이 남아 있었다. `invalidate()`가 셋을 함께 부른다(STM32 트리의 HAL 모듈 목록도 같은 경로).
- **드롭(`ide-ui.js` `insertAssist`, `code-editor.js` `insert(text, point)`)**: 항목은 `text/plain`이 아니라 `application/x-ra-assistance`로 코드를 싣는다. `document`의 캡처 단계 `dragover`/`drop`이 `#group-code` 위의 그 형식만 받아 `editor.getTargetAtClientPoint`의 위치에 넣는다. Monaco의 기본 글자 드롭은 끝에 `$0`를 글자로 남겼다.
- **TZ 템플릿(`ra-generator.js` `raHalEntry`)**: e² studio 템플릿의 두 번째 `#if BSP_TZ_SECURE_BUILD`(`template_nonsecure_callable`)를 넣었다(1.46.0에 포함).
- 시험: E2E `ra-rasc`(적용 뒤 Developer Assistance가 g_external_irq6), `ra-assistance`(마우스로 끌어 놓기, `$0` 없음), 툴체인 `ra-course`(BSP 스택·힙 크기로 실제 빌드, 힙 크기에 따른 malloc 실패).

## 1.46.0 기능 목록 20·21·22번: e² studio 프로젝트 구조, Developer Assistance, RASC 이름·흐름

- **20번 FSP 프로젝트 트리(`ide-ui.js` `raRows(p)`)**: `firmware.mode==='fsp'`이면 탐색기 트리가 `src/hal_entry.c`(프로젝트의 main.c 소스, `tree-own`), `ra_gen`·`ra_cfg`·`script`(`generateRaFiles` 결과, 읽기 전용), `ra/fsp/src/bsp`·`ra/fsp/src/r_*`(켜진 Stack만)·`ra/fsp/inc`·`ra/board/ra6e1_fpb`(SDK 파일, 읽기 전용 탭)로 그려진다. 제목은 "프로젝트 구조 (e² studio)".
- **21번 Developer Assistance(`src/ra-assistance.js`)**: `raAssistance(mcu)` → `[{name,title,items:[{label,code}]}]`. `ide-ui.js` `assistView()`가 `#ra-assist`(FSP 프로젝트에서만 보임)에 그리고, 누르면 `editor.insert(text)`(`code-editor.js`: 프로젝트 파일을 보이고 선택 자리에 넣음, 뒤 줄은 커서 줄의 들여쓰기). 실행 중·읽기 전용 파일이 열려 있을 때는 넣지 않고 출력 탭에 알린다. 항목은 `draggable`이고 `text/plain`으로 코드를 싣는다.
- **22번 RASC 이름·흐름(`ra-pinout-ui.js`, `ra-config.js`)**: 탭 `summary`·`bsp`·`clocks`·`pins`·`stacks`(열면 Pins). `RA_IRQ_DS`·`raIrqName(pin)`(IRQ1-DS), `RA_BSP_DEFAULTS`·`mcu.bsp={stackBytes,heapBytes}`(없으면 저장하지 않음, 생성기 `bspCfg(mcu)`). External IRQ Stack은 `irqCard`/`irqChange`: 채널이나 핀을 바꾸면 핀 항목을 옮기고 기본 콜백 이름을 새 채널로 바꾼다. 데이터 모델은 그대로(`pins[pin].function==='IRQ'`)라 이전 프로젝트가 그대로 열린다. Pins 탭의 IRQ 핀은 요약과 "Stacks: … Properties" 단추만 보인다.
- 시험: 단위 `ra-assistance`·`ra-rasc`, E2E `project-structure`(RA 트리)·`ra-assistance`·`ra-rasc`.
- 남은 것: `RA_IRQ_DS` 표를 RA6E1 하드웨어 매뉴얼 Table 1.16과 대조(P205만 확인). FSP 버전은 Summary에 번호로 나오지 않는다.

## 1.45.0 기능 목록 18·19·23·24번: RA6E1 강의 실습, 템플릿, 버튼 채터링

- **23번 버튼 채터링(`src/button-bounce.js`)**: `ButtonBounce(ms)` — `press(current, target, nowMs)`가 바뀐 버튼마다 +1 ms부터 1 ms 간격의 뒤집힘을 큐에 넣고(반대·목표·반대·…, 목표 상태로 끝남), `nextAt()`/`apply(pressed, nowMs)`로 꺼낸다. 사용자의 의도(`target`)와 흔들리는 현재 상태를 따로 둔다. `SimulationSession.tick`은 다음 뒤집힘 시각까지 프로그램을 돌리고 입력을 바꾼 뒤 `pollInterrupts`, `FirmwareSession`은 실행 조각을 그 시각에서 끊고 `changed`·`inputsUpdated`. 설정은 `project.simulation.bounceMs`(0이면 저장하지 않음), UI는 파형 탭 `#button-bounce`. 뗄 때도 흔들리므로 "누른 뒤 100 ms 대기"만으로는 다시 걸린다(시험이 이를 확인한다).
- **19번 RA 템플릿(`ide-ui.js`)**: 새 프로젝트 창의 템플릿 `<option data-ra>`(ra-minimal, ra-blinky, `RA_EXAMPLES`)는 RA 보드에서만 보이고 HAL 템플릿은 숨는다. 생성은 `blankProject(RA)`에 `raHalEntry({blink})` 또는 예제의 `mcu()`·`code`·`circuit()`. 이전 코드는 RA 가족에 `familyProfile`을 불러 예외가 났다.
- **18·24번 예제(`ra-examples.js`)**: `ra_button_poll`(P205를 GPIO_Input·풀업, `R_IOPORT_PinRead`, 누름·뗌 디바운스), `ra_button_irq_rising`(Rising·`irq_callback`·WarmStart에서 Open·`p_args->channel`), `ra_led4_switch2`(회로 포함: 부품 단자와 보드 헤더를 직접 잇는 배선).
- **RA 생성기**: `BSP_ICU_VECTOR_NUM_ENTRIES`를 최소 1로(IRQ가 없을 때 FSP의 기본 표가 0칸 배열이 되어 경고).
- 시험: 해석기 `button-bounce`, 툴체인 `button-bounce`·`ra-course`(둘 다 `scripts/toolchain-shard.mjs` 묶음에 추가), E2E `ra-new-project`.

## 1.44.0 기능 목록 14~17번: CubeIDE식 프로젝트 구조, 셸 오류 2건, 더블클릭 속성

- **14번 프로젝트 구조 트리(`ide-ui.js`)**: `projectRows(p)`가 `{kind:'own'|'gen'|'sdk', file, label}` 목록을 만든다. `file`은 여는 대상(프로젝트 소스 이름, 생성 보기, SDK 루트 기준 경로), `label`은 CubeIDE에서의 경로다. 폴더 없는 프로젝트 파일은 CubeIDE 자리(`.c` → Core/Src, `.h` → Core/Inc, `.s` → Core/Startup)에 보인다. `buildFilesView`가 중첩 `<details data-tree-folder>`로 그리고, 연 폴더는 `treeOpen`에 남겨 다시 그려도 유지한다(Core는 열림, Drivers는 접힘). `#build-files`·`#build-file-list [data-build-file]`는 그대로라 기존 동작(읽기 전용 열기)과 호환된다. 프로젝트 파일은 `[data-tree-source]`.
  - **공유 빌드 정보(`build-environment.js`)**: `HAL_MODULES`(빌드가 컴파일하는 HAL 모듈), `linkerScript(family)`·`linkerName(family)`(CubeIDE식 이름 `STM32F446RETX_FLASH.ld`), `mainHeader(project)`. `native-build.cjs`도 여기서 가져온다. `buildEnvironment().files`에 `Core/Inc/main.h`와 링커 스크립트 보기가 추가됐다(프로젝트에 같은 파일이 있으면 빠진다). `.ioc` 보기는 `ide-ui.js`가 `exportIoc`로 만든다(읽기 전용, Pinout에서 수정).
  - **수정이 빌드에 쓰이는 방식**: `SOURCE_PATH`가 `.s`·`.ld`를 받는다. `native-build.cjs`는 프로젝트의 `.s`를 어셈블하고 `startup_*.s`가 있으면 SDK 시작 파일을 빼며, 프로젝트의 `.ld`가 있으면 그것으로 링크한다. 해석기는 `.s`·`.ld`를 건너뛴다(`hal-source.js` `armOnly`). "프로젝트로 복사해 수정"은 트리의 경로를 이름으로 쓴다(`treeLabels`).
  - **다시 생성 정책**: 프로젝트 파일은 다시 생성하지 않는다. `main.c`만 USER CODE·구역 밖 사용자 코드를 유지하며 다시 생성된다. 복사하지 않은 파일의 보기는 현재 설정을 따른다.
- **15번(`shell.js`)**: `setupDock`이 `layout.popout={has,focus,close}`를 건다. `showView(view,{toggle:true})`(활동 바)는 사이드바가 새 창에 있으면 닫아 본 창으로 되돌리고, `showUnit`은 새 창에 있는 단위를 앞으로 가져온다.
- **16번**: 활동 바 단추가 열린 보기를 다시 눌러도 사이드바를 접지 않는다.
- **17번(`app-canvas.js`)**: `onSvgPointerdown`의 `lastPress` — 같은 부품을 450 ms·6 px 안에 두 번 누르면 `inspectTab({force:true})`. `reveal('inspect',{force})`는 사용자가 닫아 둔 패널도 연다.
- 시험: 단위 `project-structure`(4개), 툴체인 `copied-files`(+1), E2E `project-structure`·`shell`(+2, 1개 수정).

## 1.43.0 실제 CubeMX .ioc로 검증한 가져오기, SPI 송신 전용

검증에 쓴 파일: CubeMX 6.18.1로 만든 NUCLEO-F103RB 프로젝트 2개(보드 템플릿)와 공개 저장소의 `.ioc` 188개(F446RE 97·F103RB 91, CubeMX 4.8~6.17). 파일은 저장소에 넣지 않았고, 시험(`tests/unit/ioc-real-files.test.js`)의 예는 각 사례에 필요한 키만 남긴 것이다.

- **해석기 `HAL_GPIO_Init` 검사(`hal.js`)**: F1의 AF 입력(USART RX·SPI MISO·캡처 채널)은 `GPIO_MODE_INPUT`뿐 아니라 `GPIO_MODE_AF_PP`도 받는다. 보드 템플릿 `.ioc`는 PA2·PA3을 함께 `AF_PP`로 두고 CubeMX가 그대로 `HAL_UART_MspInit`에 쓴다.
- **`importIoc`(`mcu-config.js`)**
  - 공유 신호: `S_TIMn_…`은 `SH.<신호>.0`의 첫 항목으로 읽는다(`S_TIM2_CH1_ETR` → `TIM2_CH1`).
  - 라벨: 첫 단어에서 C 이름에 못 쓰는 글자를 `_`로(CubeMX가 매크로 이름을 만드는 방식). 같은 라벨의 두 번째 핀과 HAL 이름처럼 읽히는 라벨(`GPIO_…`)은 경고와 함께 비운다.
  - 설정 오류로 남던 것을 경고와 함께 뺀다: 주변장치를 가져오지 않은 NVIC 줄(HAL 타임베이스용 TIM 등)과 DMA 요청(끝의 반복문이 `configProblems` 문구로 찾는다), ADC 내부 채널 Rank(`adcGroupFromIoc`가 빼고 이름을 돌려준다. 남은 입력 핀이 없으면 ADC1을 끈다).
  - 클록: `RCC.HSE_VALUE`가 8 MHz가 아니고 트리가 HSE를 쓰면 트리를 가져오지 않고 보드 기본 클록을 둔다(경고). `clockTreeFromIoc`는 `RCC.PLLSourceVirtual`이 없을 때 파일의 `RCC.SYSCLKFreq_VALUE`와 맞는 PLL 소스를 고른다(CubeMX는 기본값인 줄을 생략하는데 실제 파일에 HSE인데 줄이 없는 것이 있다). 대조 결과 177개 중 174개가 파일의 SYSCLK·HCLK·PCLK와 일치(나머지는 파일 안의 값끼리 맞지 않는 옛 파일).
- **SPI `direction: 'TX_ONLY'`(`SPI_PARAMS`)**: MISO 핀을 요구하지 않는다. 생성 코드는 CubeMX처럼 `SPI_DIRECTION_2LINES`. 해석기는 `SPI.setPins`에 MISO 없이 넘기고(`buses.spi.txOnly`) 수신은 0xFF. `.ioc`에서 SCK·MOSI만 있으면 TX_ONLY로 읽고, `SPI_DIRECTION_1LINE`(반이중)은 경고를 붙인다. Pinout의 SPI `Mode` 선택.
- **`exportIoc`**: `Reserved` 핀 중 SWD(PA13·PA14·PB3)와 오실레이터(PC14·PC15, PD0·PD1 또는 PH0·PH1)를 시스템 신호로 쓴다.
- **줄 끝(`source-files.js` `normalizeText`)**: 가져오기·끌어다 놓기·프로젝트 읽기에서 BOM을 떼고 CRLF를 LF로.
- 모델에 없어 경고로 남는 것(실제 파일 190개 기준): F446의 TIM9~14(23개 파일), ADC2·ADC3(18), CAN(32), USB(27), FreeRTOS(20), I2S·SAI·QUADSPI 등. UART 반이중(RX 핀 없음), SDIO 1비트 외 구성, 엔코더 Prescaler는 Pinout에서 고쳐야 하는 문제로 표시된다.
- 시험: 단위 `ioc-real-files`(9개), 해석기 `spi-tx-only`(3개).

## 1.42.0 해석기 union

- **union(`parser.js` `program.unions`, `runtime.js` `unionField`)**: `typedef union { … } Name;`·`union Tag { … };`를 구조체 정의로 읽고(토큰 `union`을 `struct`로 바꿔 같은 분기 사용) `program.unions[이름]`으로 표시한다. 멤버는 숫자형과 그 배열만(구조체·포인터 멤버, 구조체 안에 직접 쓴 이름 없는 union은 안내 오류). 크기는 가장 큰 멤버(`typeLayout`).
  - 해석기에서 멤버는 서로 다른 셀이라, 바이트를 **멤버를 바꿔 접근할 때** 맞춘다: 값에 `last`(마지막으로 쓴 멤버)와 `bytes`를 두고, `reference()`가 다른 멤버에 닿으면 `last` 멤버의 셀을 바이트로 쓰고 요청한 멤버의 셀을 바이트에서 읽는다(리틀 엔디언, float는 IEEE 754 비트 — `hal-stdio.js` `numberBytes`/`bytesNumber`). 같은 멤버를 계속 쓰는 동안은 아무것도 하지 않는다.
  - 초기값은 채운 멤버를 `last`로 둔다(첫 멤버, 또는 `.b = {…}`). `clone`이 `last`·`bytes`를 복사한다.
- **다시 생성**: `declaredName`이 `(*const name[])`에서 `const`를 건너뛴다.
- 실습 프로그램 통째 실행 시험 `tests/interp/course-programs.test.js`(1.41.0 뒤에 추가).
- 이제 내장 해석기에서 실행되지 않는 문법: goto, 3차원 이상 배열, `uint64_t`, 레지스터 직접 접근, Update 외의 플래그 매크로, 구조체 안의 이름 없는 union.
- 시험: 해석기 `c-idioms-8`.

## 1.41.0 타이머 Update 플래그 폴링, 핸들러 중복 안내 보완

- **타이머 Update 플래그(`hal-timers.js`)**: `updates(s, us)` — 플래그를 마지막으로 지운 뒤 카운터가 끝을 지난 횟수(center-aligned는 양 끝). `freeze()`가 기준 시각을 옮길 때 `s.updates`에 누적하므로 설정을 바꿔도 이어진다. `__HAL_TIM_GET_FLAG`는 그 값이 0보다 큰지, `__HAL_TIM_CLEAR_FLAG`·`__HAL_TIM_CLEAR_IT`는 0으로. `TIM_FLAG_UPDATE`/`TIM_IT_UPDATE`만 받고 CC 플래그는 안내 오류(상수는 정의). 타이머가 돌지 않으면 플래그는 오르지 않는다.
- **핸들러 중복 안내(`irq-duplicates.js` `liveText`)**: 주석을 지울 때 문자열·문자 리터럴을 구분한다(이전에는 `"http://x"` 뒤나 `"/* …"` 뒤의 핸들러가 주석으로 지워져 안내가 빠졌다). 리터럴 내용도 공백으로 바꿔 문자열 속 핸들러 이름은 세지 않는다. 조건부 블록은 `0`/`1` 말고도 그 파일이 `#define`한 매크로만 쓰는 조건(`#if SIM == 1`, `#ifndef OWN`, `#elif`)을 `evalCondition`으로 따른다. 다른 헤더의 매크로에 달린 조건은 켜진 것으로 본다. `halCallbackFor`: RTC_Alarm·RTC_WKUP·RTC·WWDG·TIM6_DAC.
- 같이 확인한 것: 핀 과전압 경고(5번)의 핀 구조·아날로그 모드 한계는 코드로 읽어 확인했고 고칠 것이 없었다.
- 시험: 해석기 `tim-update-flag`, 단위 `irq-duplicates`(추가 2개).

## 1.40.0 해석기 2차원 배열, 지정 초기화, 함수 포인터

1.36.0에서 "내장 해석기에서 안 되는 것"으로 남긴 다섯 가지 중 셋을 넣었다(남은 것: union, goto).

- **2차원 배열(`parser.js` `d.size2`, `runtime.js` `matrix()`)**: 행마다 따로 배열인 "행의 배열"이다. 바깥 셀의 값이 행 배열이라 `name[i]`는 행(포인터를 받는 곳에 넘길 수 있다), `name[i][j]`는 요소다. 초기값은 행 묶음 `{ {…}, {…} }`·문자열 행 `{ "ab", "cd" }`·한 줄(행 순서로 채움), 행 수는 초기값에 맡길 수 있고 열 수는 필수. 바깥 셀은 const(행 통째 대입 금지). 변수 셀의 `cols`로 `expressionType`이 전체(행×열, `rowLength`)와 행의 크기를 준다. memset/memcpy/memcmp는 `hal-stdio.js` `flat()`이 행들을 이어 붙인 배열로 본다. 3차원 이상·구조체 필드의 2차원 배열은 안내 오류.
- **매개변수 배열**: `int a[]`·`int a[4]`·`int m[][3]`·`int m[2][3]` 모두 첫 요소(행) 포인터(크기 식은 읽고 버린다). 이전에는 `int a[4]`가 "']'가 필요합니다"였다.
- **지정 초기화**: `initializer()`가 `.필드 = 값`·`[번호] = 값`을 `{type:'designated'}`로, 런타임이 `{kind:'designated', key | index, value}`로 만든다. 구조체는 그 필드로 위치를 옮긴 뒤 이어 채우고(`initialize`), 배열은 `arrayValues()`가 번호 자리에 놓는다(빈 곳은 0, 크기 생략 시 가장 큰 번호+1).
- **함수 포인터**: `declarator()`가 `type (*name)(…)`·`type (*name[n])(…)`를 읽어 보통 4바이트 값(`type:'uint32_t'`, `fnptr`)으로 선언한다(매개변수 목록은 검사하지 않는다). 값은 `{kind:'function', name}`(함수 이름, `&함수`). 호출: 이름이 함수를 가진 변수면 그 함수(`invokeValue`), 그 밖의 호출 대상(`표[i]()`, `항목.필드()`, `p->필드()`, `(*fn)()`)은 값을 구해 부른다. 0이면 "NULL 함수 포인터를 호출했습니다". `typedef void (*Handler)(int);` 가능.
- 시험: 해석기 `c-idioms-5`(지정 초기화)·`c-idioms-6`(2차원 배열)·`c-idioms-7`(함수 포인터).

## 1.39.0 해석기 HAL 조회 함수

HAL·CMSIS 호출 45개를 해석기에서 돌려 "지원하지 않는 HAL API"로 멈추던 것 중 값만 돌려주면 되는 것을 넣었다(`hal.js` `call`).

- 클록: `HAL_RCC_GetHCLKFreq`·`GetSysClockFreq`·`GetPCLK2Freq`(Clock Configuration의 `clockFrequencies`, 없으면 `timerClockHz`), `SystemCoreClock`(세션 상수, `coreClockHz(config)`).
- `HAL_GetTickFreq`(1), `assert_param`(무시), `HAL_GetUIDw0~2`·`HAL_GetDEVID`(F446 0x421, F103 0x410)·`HAL_GetREVID`·`HAL_GetHalVersion`, `HAL_UART_GetState`(READY)·`HAL_ADC_GetState`(READY), `HAL_I2C_IsDeviceReady`(주소를 불러 ACK 여부).
- `__WFI`·`__WFE`·`HAL_PWR_EnterSLEEPMode`: SysTick이 1 ms 안에 깨우므로 1 ms 대기로 처리(`invoke` → `blocking('HAL_Delay',[1])`). 인터럽트 콜백 안에서는 오류.
- 남긴 것(안내 오류): 플래그 매크로(`__HAL_TIM_GET_FLAG`, `__HAL_UART_GET_FLAG`, `__HAL_UART_ENABLE_IT`), `HAL_UARTEx_ReceiveToIdle_IT`, `HAL_GPIO_LockPin` — 레지스터 비트 수준이라 ARM GCC 시뮬레이터로 실행한다.
- 같이 확인한 것: 손상된 .ioc 610개(줄 삭제·값 비움·쓰레기 값·BOM/CRLF·중복 키)는 모두 설정으로 읽히거나 한국어 안내로 끝났다(JS 오류 없음).
- 시험: 해석기 `hal-queries`.

## 1.38.0 해석기 문자열·메모리 관용구

관용구 45개(문자열 검색·숫자 변환·ctype·memset/memcpy·포인터 비교·printf 형식)를 돌려 찾은 것.

- **`hal-stdio.js` `stringCall`**: `strchr`·`strrchr`·`strstr`(글 안을 가리키는 포인터 또는 0), `strtol`·`strtoul`(진법 0·2~36, 끝 포인터), `atof`·`strtod`·`strtof`, `<ctype.h>`(`CTYPE` 표와 `toupper`·`tolower`). 반환형은 `c-expression-type.js`(atof는 double — int로 보면 `atof("2.5") * 2`가 4가 된다).
- **memset·memcpy·memmove·memcmp는 바이트 수**: 해석기의 버퍼는 요소(셀) 배열이라, 길이 n을 요소 크기(`elementSize`: char 1, uint16_t 2, 그 밖 4, double 8)로 나눈다. 이전에는 n을 요소 수로 써서 `memset(buf16, 0, sizeof(buf16))`이 배열 범위 오류였다. 숫자 버퍼의 복사·비교는 `readBytes`/`writeBytes`가 리틀 엔디언 바이트로 바꿔 하므로 요소 크기가 다른 버퍼 사이(uint8_t[4] → uint16_t[2], uint32_t → uint8_t[4], uint32_t 비트 → float)도 된다. 구조체는 같은 형끼리 통째로 복사하고, memset은 0만 받는다.
- **포인터**: 같은 배열을 가리키는 포인터의 `<`·`>`·`<=`·`>=`(위치 비교, 다른 배열이면 오류). `const char *p`의 const는 가리키는 글자의 것이라 변수 셀을 const로 만들지 않는다(`p++`). 문자열 리터럴을 포인터 매개변수로 받거나 `"text" + 1`을 하면 `runtime.literal()`이 리터럴마다 하나인 문자 배열로 바꾼다(이전에는 `s++`가 문자열 덧붙이기가 되어 끝나지 않았다).
- **출력**: printf `%e`·`%E`·`%g`·`%G`·`%F`와 길이 `ll`·`z`. `putchar`는 줄 끝까지 모았다가 한 줄로 낸다(`hal.putLine`).
- `sscanf`: `%d %i %u %x %f %s %c`, 폭, `%*`, 공백·글자 맞추기. 맞지 않는 곳에서 멈추고 저장한 개수를 돌려준다.
- 시험: 해석기 `c-idioms-4`.

## 1.37.0 해석기 C 문법 2차·HAL 관용구, 소스 이름 충돌, CI 묶음 균형

1.36.0 뒤의 오류 탐색(관용구 103개, RTC·DAC 무작위 설정 394개, .ioc 무작위 왕복 4,751개, 끌어다 놓기·이름 변경 경계 사례)에서 찾은 것을 고쳤다.

- **해석기 C 문법(`parser.js`·`hal-source.js`·`runtime.js`)**
  - 쉼표 연산자: `sequence()`가 식 문장과 for의 초기·증감식에서만 `{type:'sequence',exprs}`를 만든다(인자·초기값 목록의 쉼표는 그대로 구분자). 값은 마지막 식.
  - `#if` 식과 `#elif`: `hal-source.js` `evalCondition(text, definitions)` — `defined(X)`/`defined X`, 매크로 값(빈 매크로는 1, 모르는 이름은 0), 정수 리터럴과 정수 연산자(`?:` 포함). 건너뛰는 블록 안의 조건은 계산하지 않는다. 조건 스택의 `yes`는 "이 #if에서 이미 한 가지를 골랐다"는 뜻이다.
  - 구조체: 필드 다중 선언(`int x, y;`), 포인터 필드(`const char *name;` `uint8_t *buf;` `In *in;` — 셀 `dataType:'pointer'`, 크기 4). 포인터 배열 필드는 안내 오류.
  - `GPIO_TypeDef *`: 포트는 이름(문자열 `'GPIOA'`)이라 `spec()`이 `{type:'uint32_t', port:true}`를 돌려주고 `declarator`가 `*`(와 `*const`)를 삼켜 보통 4바이트 값으로 선언한다. 변수·표·매개변수·구조체 필드·반환형에 쓸 수 있고 `==`로 비교된다. `포트->레지스터`는 `reference()`가 "레지스터 직접 접근은 지원하지 않습니다"로 알린다.
  - 매크로: 본문이 `do`·`{`·`if`·`for`·`while`·`switch`·`return`으로 시작하면 괄호 없이 붙인다(문장형). 줄 끝 `\`는 다음 줄과 잇고, 이어진 줄은 빈 줄로 남겨 줄 번호를 지킨다.
  - `inline`(무시), `<stdlib.h>`(`atoi`·`atol`·`rand`·`srand` — `hal.js`), `__HAL_GPIO_EXTI_GET_IT/GET_FLAG/CLEAR_IT/CLEAR_FLAG`(`extiPending`), `HAL_DAC_IRQHandler`(`hal-dac.js` `invoke`, 하는 일 없음).
  - 고친 계산: 포인터 배열 `sizeof`(요소 4바이트 × 개수, `expressionType`의 `pointerElements`), 포인터와 배열의 `==`(배열을 첫 요소 포인터로), 포인터 값으로 둔 문자열 리터럴의 인덱싱(`cmds[i].name[1]` — `pointerCell`이 리터럴마다 문자 배열 하나를 둔다).
  - 여전히 안내 오류: 다차원 배열, union, goto, 함수 포인터, 지정 초기화, `uint64_t`/`int64_t`, 레지스터 직접 접근.
- **소스 이름 충돌(`source-files.js` `nameClash(names, name)`)**: `'main'`(어느 폴더·대소문자의 main.c), `'same'`(대소문자 무시), `'folder'`(파일 이름이 다른 소스의 폴더이기도 함). `changeSourceFile`·`planDrop`(겹치는 것은 `skipped`로)·`importFirmware`(경고)·`validateProject`가 같은 함수를 쓴다. 이름 변경·삭제는 `resolveInclude`로 그 파일을 가리키는 `#include`만 바꾸거나 센다(`Core/Inc/app.h`와 `Drivers/app.h`).
- **.ioc 내보내기**: 꺼 둔 NVIC 줄도 `false:우선순위:…`로 쓰고, F103RB RTC 요일을 쓴다.
- **CI**: 툴체인 시험을 `scripts/toolchain-shard.mjs <n>`의 3묶음으로 실행한다(1.36.0 측정 시간으로 균형: 162·159·150초. `--test-shard`는 196·99·182초였다). 새 툴체인 시험 파일은 이 목록에 넣어야 하며, 빠지면 `tests/unit/toolchain-shards.test.js`가 실패한다. 1.36.0 전체 5.0분(1.35.0 6.6분).
- 시험: 해석기 `c-idioms-2`·`c-idioms-3`·`probe-regressions`, 단위 `source-name-clash`·`toolchain-shards`.

## 1.36.0 .ioc 내보내기, 해석기 C 문법 보강, CI 추가 분할

- **.ioc 내보내기(`src/ioc-export.js` `exportIoc(mcu)`)**: `importIoc`의 역방향. Mcu.*·핀 Signal과 GPIO 속성(Label·PuPd·EXTI 모드·PinState·Speed·Open Drain)·주변장치 매개변수(UART·I2C·SPI·TIM 채널/모드/TRGO/One Pulse/Repetition/DeadTime·ADC Rank/트리거·IWDG·WWDG·RTC·DAC)·DMA·NVIC·RCC(클록 트리)를 CubeMX 키 이름으로 쓴다(키의 공백·`#`와 값의 `:`는 Java properties 방식으로 이스케이프). `desktop/main.cjs` `firmware:export-ioc`는 저장 전에 그 텍스트를 `importIoc`로 읽어 본다. Pinout `#pinout-export-ioc`. 검증: `importIoc(exportIoc(v)).config`가 `v`와 같은지(모든 종류를 넣은 설정 1건, 두 보드 무작위 유효 설정 120건). **CubeMX에서 실제로 여는 것은 확인하지 못했다**(빌드 PC에 CubeMX 없음): 핀 이름은 `PA0-WKUP` 같은 CubeMX 고유 표기 대신 `PA0`을 쓰고, Project Manager 구역과 계산된 `*Freq_Value`는 타이머 클록만 쓴다.
  - 가져오기 쪽: CubeMX는 Rank마다 채널을 늘 쓰므로, 기본 순서(ADC 핀 채널 오름차순)와 같은 `ranks`는 저장하지 않는다.
- **해석기 C 문법(관용구 25개 검사)**: `parser.js` `typedef struct { … } Name;`·`typedef struct Tag { … } Name;`·`typedef struct Tag Name;`(Tag와 Name이 같은 구조체). `hal-source.js` `expandMacros`: 함수형 매크로를 뒤따르는 줄에서 글자대로 전개(문자열·멤버 접근 `s.NAME(`는 건드리지 않음, 중첩 20회까지, `#`/`##`와 가변 인자는 오류 안내). `runtime.js` `MATH_FUNCTIONS`와 `c-expression-type.js`: `<math.h>` 함수와 `f` 접미 실수형, 반환형을 double/float로 인식(이전에는 모르는 함수를 int로 보아 `sqrtf(a)+fabsf(b)`가 정수로 잘렸다). 아직 안 되는 것(안내 오류): 다차원 배열, union, goto, 함수 포인터, 지정 초기화(`.x = 1`).
- **CI**: ESP32 스케치 빌드를 2조각으로(`ESP32_SHARD=n/m`, 스케치별 시간 출력). 1.33.0 8.0분 → 1.35.0 6.6분(가장 긴 작업 ESP32 5.8분, 컴파일 캐시는 시간을 줄이지 못함: 스케치마다 라이브러리를 다시 컴파일).
- 시험: 단위 `ioc-export`, 해석기 `c-idioms`, E2E `ioc-export`.

## 1.35.0 기능 목록 10~13번: 폴더 구조, 드래그 앤 드롭, 모든 파일 수정, .ioc로 회로 초안

- **10번 폴더 구조(`src/source-files.js`)**: 소스 이름 = 파일 이름 또는 폴더 여섯 단계까지의 경로(`SOURCE_PATH`, 점으로 시작하는 폴더·`..` 불가). `MAX_SOURCE_FILES` 120·`MAX_SOURCE_BYTES` 1 MB(이전 40개·300 KB). `resolveInclude(names, include, from)`: 같은 폴더 → 루트 기준 경로 → 경로 끝 일치 → 이름 순. `firmware.mainFolder`(가져온 main.c가 있던 폴더, 예 `Core/Src`)는 표시와 빌드 배치에 쓴다(내부 키는 그대로 `main.c`).
  - 가져오기(`desktop/main.cjs` firmware:import 폴더): 루트부터 6단계까지 걸으며 `.c/.h`(루트는 `.ioc`도)를 상대 경로로 읽는다. 제외: Drivers·Middlewares·Debug·Release·build·Startup·점 폴더, `syscalls.c`·`sysmem.c`·`system_stm32*.c`(앱이 넣음; 사용자가 원하면 11번의 복사로 가져온다). `firmware-import.js`가 `Core/Src/main.c`를 주 소스로 삼는다.
  - 빌드(`native-build.cjs`): 파일을 경로대로 쓰고 폴더마다 `-I`. `*_hal_conf.h`·`main.h`·`system_*.c` 유무는 파일 이름(basename)으로 본다. 컴파일러·GDB는 폴더 없는 이름을 돌려주므로 `native-ide-ui.js` `projectFileName`이 프로젝트 경로로 되돌린다. GDB 파일 목록은 basename으로 준다.
  - 해석기(`hal-source.js`): include를 `resolveInclude`로 찾고, ARM 전용 파일(`Drivers/`·`Middlewares/` 아래, syscalls·sysmem·system_stm32*)은 프로그램에서 뺀다.
- **12번 드래그 앤 드롭(`src/file-drop.js`)**: `readDropped`(DataTransfer, 폴더는 `webkitGetAsEntry`로 걸음)와 순수 함수 `planDrop(dropped, project)` → `open`(.stm32lab 하나) / `import`(.ioc나 main.c 포함: 한 폴더를 놓으면 그 폴더가 루트) / `add`(소스 추가, 같은 이름은 교체). 실행 중에는 받지 않는다. `app.js`가 처리기를 건다. 끄는 동안 `body.file-drop-target` 표시.
- **11번 모든 파일 수정**: 읽기 전용 보기(앱이 넣는 `Core/Src/stm32xxxx_it.c`·`syscalls.c`·`sysmem.c`, SDK 소스·헤더)의 경로 줄에 `#copy-to-project` 단추(`ide-ui.js` `copyToProject`). 복사본은 같은 경로의 프로젝트 파일이 된다. `buildEnvironment`는 사용자 소스에 있는 핸들러를 건너뛰고 시스템 호출은 weak이므로 복사본이 이긴다. SDK 소스 복사본이 있으면 `native-build.cjs`가 그 모듈의 SDK 파일을 빼고 복사본을 컴파일한다(헤더는 프로젝트 폴더 include가 앞). 빌드 파일 목록은 복사한 파일을 더 보여 주지 않는다. main.c의 이름 변경·삭제와 실행 중 편집 잠금은 그대로 둔다(주 소스 키, 실행 중인 프로그램과의 불일치 방지). 어셈블리(startup .s)와 링커 스크립트는 복사 대상이 아니다.
  - `code-editor.js`를 바꾸면 `npm run build:editor`로 번들을 다시 만들어야 앱에 반영된다.
- **13번 .ioc로 회로 초안(`src/ioc-circuit.js`·`ioc-circuit-ui.js`)**: `suggestCircuit(mcu)` → 제안 목록(출력→LED+330 Ω, 라벨 BUZZ→부저, 입력·EXTI→버튼(Pull-down이면 3.3 V 쪽), ADC→가변저항, PWM 채널→LED·라벨 SERVO→서보, I2C→메모리·라벨에 OLED가 있으면 OLED, SPI→메모리+라벨이 CS/NSS로 끝나는 출력, UART→터미널). 보드 내장(PA5 LD2·PC13 B1·PA2/PA3 ST-LINK)과 제어 핀(라벨이 CS·DC·RST 등으로 끝남)은 이유와 함께 목록에만 둔다. `buildCircuit(project, chosen)`은 모델 부품과 넷(부품 단자 배선)을 만들고 `physicalExample` + `arrangeExampleOnBreadboards`가 배치·배선한다. 회로가 없는 프로젝트에 .ioc를 가져오면 대화상자가 뜨고, Pinout의 `#pinout-circuit`으로 언제든 연다(기존 회로는 교체, Ctrl+Z).
- **오류 탐색에서 고친 것**: 무작위 Pinout 설정을 생성 → 해석기 실행(800개), ARM GCC 빌드 → 에뮬레이터 실행(220개) 검사. ① 워치독이 수 ms 안에 계속 리셋되면 "실행 한도" 오류 → 원인 안내(`hal-wdg.js` expire). ② CHxN 핀만 잡은 채널의 `ConfigChannel` 누락(`hal-generator.js`), 해석기의 CHxN 단독·`HAL_TIMEx_OCN_Start` 지원(`hal-timers.js` `mainPin`). ARM 쪽은 220개 모두 빌드·실행.
- **CI**: 툴체인 시험 3조각·E2E 4조각·ESP32 빌드 캐시(1.34.0 커밋). 1.33.0 8.0분 → 1.34.0은 ESP32 캐시를 새로 만드는 첫 실행이라 8.5분(나머지 작업은 4.7분 안), 1.35.0에서 효과를 확인.
- 시험: 단위 `source-paths`·`file-drop`, 해석기 `ioc-circuit`, 툴체인 `source-folders`·`copied-files`, E2E `folder-import`·`file-drop`·`copy-to-project`·`ioc-circuit`.

## 1.34.0 ADC 다채널·외부 트리거, 타이머 TRGO·One Pulse, NRST, 에뮬레이터 안내

- **ADC1 정규 그룹(`src/adc-config.js`)**: `ADC1.conversions`(Number Of Conversion 1~16, 2 이상이면 Scan), `ranks`(Rank별 채널, 없으면 ADC 핀 채널 오름차순), `trigger`(`T2_TRGO`·`T3_TRGO`·`T8_TRGO`, F103은 `T3_TRGO`). `adcRanks(config)`·`adcGroupProblems`(Rank 채널에 핀이 없음, 트리거 타이머가 꺼졌거나 TRGO가 Update가 아님)·`adcGroupFromIoc`. 생성: ScanConvMode·NbrOfConversion·Rank마다 `HAL_ADC_ConfigChannel`, 트리거면 `ExternalTrigConv`(+F4 `ExternalTrigConvEdge = RISING`). 해석기(`hal.js`): 트리거가 있으면 `HAL_ADC_Start_IT`가 그 타이머의 갱신 주기마다 그룹을 변환(콜백은 변환마다). 폴링 `HAL_ADC_Start`는 안내 오류.
- **타이머**: `trgo`를 모든 타이머에 허용(이전에는 TIM6/7만), `onePulse`(엔코더 제외) → `HAL_TIM_OnePulse_Init(&htimX, TIM_OPMODE_SINGLE)`. 해석기 `hal-timers.js` `onePulse()`: 다음 갱신에서 인터럽트를 한 번 내고 카운터를 0에서 멈춘다(PWM1 출력은 CNT<CCR 수준). .ioc: `TIMx.TIM_MasterOutputTrigger`, `VP_TIMx_VS_OPM.Mode`.
- **NRST**: `engine.js`가 NRST 헤더 핀에 배선이 있으면 내장 풀업(40 kΩ)을 넣고, 두 세션의 `checkNrst()`가 틱 끝에 `signal:NRST` 전압이 0.8 V 아래면 리셋한다(해석기 `runtime.restart()`·`resetCause=26`, 에뮬레이터 `soc.systemReset('PIN')`: CSR에 PINRSTF만). LOW인 동안은 틱마다 다시 리셋된다.
- **에뮬레이터 안내**: `machine.describeFault`가 `describeAddress`(SoC `addressHint`)로 주소 설명을 붙인다. `stm32f446/soc.js` `MISSING`(USB_OTG_FS/HS·FMPI2C1·SAI·SPDIFRX·CEC·QUADSPI·FMC·BKPSRAM), F103은 USB. `emu/bus.js` `BusF103`: 플래시 128 KB·RAM 20 KB 밖 접근은 BusFault(`firmware-session.js`가 F103 프로젝트에 사용).
- 시험: 해석기 `adc-group`·`timer-opm`·`nrst`, 툴체인 `adc-group`(스캔+TIM3 트리거, One Pulse, 두 보드)·`emu-accuracy`(없는 주변장치·F103 RAM 한도·NRST), E2E `adc-group`. 예제 271개 ARM 빌드·실행은 F103 메모리 한도를 넣은 뒤에도 통과.
- 남음: 버튼 채터링, STOP/Standby, FLASH Latency 검사, ADC 트리거의 폴링·DMA(해석기), Injected 채널.

## 1.33.0 다시 생성할 때 사용자 코드 유지(기능 9번), TIM1·TIM8

- **다시 생성(`src/c-source-edit.js`)**: `topLevelItems(source)`가 USER CODE 구역 밖의 최상위 항목(함수·선언·전처리 줄, 바로 위 주석과 같은 줄 뒤 주석 포함)을 나누고, `adoptOutsideCode(previous, generated, previousDefault)`가 생성기가 쓰지 않는 항목(같은 이름의 함수·같은 선언이 생성 코드에 없는 것)을 구역 안으로 옮긴다: `#include` → Includes, main 앞 선언·`#define`·타입 → PV, main 앞 함수 → 0, main 뒤 → 4. 생성기와 같은 이름의 콜백·핸들러라도 안에 USER CODE 구역이 없으면 사용자가 쓴 것으로 보고 옮기고, `dropShadowedCallbacks`가 생성된 쪽을 뺀다. `regenerateMain(previous, generated, previousDefault, others)` = 옮기기 + `keepUserCode` + 중복 핸들러·콜백 제거, `{code, moved}`를 돌려준다. Pinout 코드 버튼(`pinout-ui.js` commit → `app.js` apply가 `moved`를 경고로 기록)과 .ioc 가져오기(`firmware-import.js`)가 이것을 쓴다. PV·4 구역이 없는 직접 쓴 main.c는 건드리지 않는다.
- **예제**: `hal-examples.js`의 `tidyExampleSource`가 적용할 때 같은 함수로 예제의 보조 함수·전역을 구역 안에 넣는다(예제 260개를 다시 생성해도 함수 손실 0, 이전 69개).
- **Pinout 코드 생성**: `app.js` apply가 `firmware.files`를 비우던 것을 HAL 프로젝트면 유지하게 했다.
- **TIM1·TIM8(`timer-config.js`)**: `TIMER_ROUTES`에 TIM1(PA8~PA11, CHxN PA7/PB13·PB0/PB14·PB1/PB15, AF1)·TIM8(PC6~PC9, CHxN PA5/PA7·PB0/PB14·PB1/PB15, AF3). `isAdvancedTimer`, `timerIrq(id, f1)`(갱신: F4 `TIM1_UP_TIM10_IRQn`·`TIM8_UP_TIM13_IRQn`, F1 `TIM1_UP_IRQn`), `timerCcIrq(id)`(`TIMx_CC_IRQn`, 다른 타이머는 같은 줄), `timerOfIrq`는 세 이름 모두 인식. F103은 `F1_REMAPS.TIM1`(부분 리맵이 CHxN만 PA7/PB0/PB1로 옮김).
- 설정: 타이머에 `repetition`(RCR 0~255)·`deadTime`(DTG 0~255), 0이 아니면 저장. CHxN 핀은 PWM·출력 비교 모드에서만. 생성: `RepetitionCounter`, 채널의 `OCNPolarity`·`OCIdleState`·`OCNIdleState`, `HAL_TIMEx_ConfigBreakDeadTime`(Break 꺼짐), 예제 시작 줄에 `HAL_TIMEx_PWMN_Start`/`OCN_Start`. 채널 인터럽트 시작(`_IT`)은 `timerCcIrq` 줄이 켜졌을 때.
- 해석기(`hal-timers.js`): 갱신 인터럽트는 Repetition + 1 주기마다, 캡처/비교는 CC 줄 대기열. `HAL_TIM_IRQHandler`는 실행 중인 핸들러의 줄을 비운다. `HAL_TIMEx_PWMN_Start/Stop`은 CHxN 핀에 채널 PWM의 반전을 낸다(데드타임 구간은 그리지 않고 한 번 안내, Break 입력은 오류 안내). `hal-nvic.js`에 TIM1/TIM8 줄 번호와 빠져 있던 `I2C3_EV/ER_IRQn`(72·73)을 넣었다.
- 시험: 단위 `regenerate`·`tim-advanced`, 해석기 `timer-advanced`, 툴체인 `tim-advanced`(실제 HAL, 두 보드: RCR·BDTR MOE·데드타임·CC1E/CC1NE·듀티 25 %/75 %, TIM8 CC 인터럽트), E2E `tim-advanced`·`ioc-import`(구역 밖 함수 유지).
- 남음: Break 입력·데드타임 파형(해석기), TIM9~14, One Pulse, 채널별 OCN 극성 설정.

## 1.32.0 I2C2·SPI2 (두 보드), I2C3·SPI3 (F446RE)

- `src/bus-config.js`: `I2C_IDS`·`SPI_IDS`, `isI2c`·`isSpi`, `i2cOf`·`spiOf`(핀 기능 → 인스턴스), `busHandle`(hi2c2·hspi3), 보드 헤더에 있는 핀만 담은 경로 `F4_BUS_ROUTES`·`F1_BUS_ROUTES`, F446 AF `busAf(fn, pin)`(I2C AF4, SPI1·2 AF5, SPI3 AF6, 예외: PC1 SPI2_MOSI AF7 / SPI3_MOSI AF5, PB0·PB2 SPI3_MOSI AF7). ST 공개 핀 데이터(STM32_open_pin_data, GPIO-STM32F446_gpio_v1_0_Modes.xml)와 대조했다. F103의 I2C2(PB10/PB11)·SPI2(PB13~15)는 리맵이 없다.
- `I2C1`·`SPI1`로 고정돼 있던 곳을 인스턴스 공통으로 바꿨다: `mcu-config.js`(검사·필수 핀·.ioc), `hal-generator.js`(핸들·AF·Init), `irq-handlers.js`(I2Cx_EV/ER, SPIx), `gpio-config.js`(I2C는 AF_OD, F1 SPI MISO는 입력), `pinout-ui.js`(매개변수 입력에 `data-i2c`·`data-spi`로 인스턴스 표시).
- 해석기(`hal.js`): 회로 쪽 I2C·SPI 엔진은 하나라서, `requireHandle`이 I2C·SPI 핸들을 볼 때 `selectBus(type, id)`가 그 인스턴스의 핀·속도로 엔진을 옮긴다(`busState`, `activeBus`, 신호 채널 이름 `buses.i2cId`·`spiId`). 전송이 순서대로 일어나므로 인스턴스마다 자기 핀의 부품만 보인다. I2C 슬레이브는 I2C1만(다른 인스턴스는 안내 오류), SD 카드 SPI 모드도 SPI1 핀만.
- 에뮬레이터(`stm32f446/tables.js`): PC1의 SPI2_MOSI·SPI3_MOSI AF가 뒤바뀌어 있었고 PC12 I2C2_SDA(AF4)·PB0 SPI3_MOSI(AF7)가 없었다.
- 시험: 단위 `bus-config`, 해석기 `bus-instances`, 툴체인 `bus-instances`(실제 HAL로 6개 조합: F446 I2C2·I2C3·SPI2·SPI3, F103 I2C2·SPI2), E2E `bus-instances`.
- 남음: I2C2/3·SPI2/3의 DMA 요청, I2S, SPI 슬레이브 NSS 하드웨어 모드.

## 1.31.0 IWDG·WWDG (두 보드)

- 설정: `mcu.peripherals.IWDG = {enabled, prescaler(4~256), reload(0~4095)}`, `WWDG = {enabled, prescaler(1/2/4/8), window(64~127), counter(64~127), ewi?}`. 기본값은 CubeMX와 같다(IWDG 4 / 4095, WWDG 1 / 64 / 64). `src/wdg-config.js`가 검사·시간 계산(`iwdgTimeoutMs`, `wwdgTiming`, `pclk1Hz`, `lsiHz`: F446 32 kHz, F103 40 kHz)·생성 줄·.ioc 읽기를 맡는다. `mcu-family.js`의 두 보드 `extra`에 `IWDG:{}`·`WWDG:{}`, `irqExtra`에 `WWDG_IRQn`.
- Pinout: `src/wdg-ui.js`(`wdgFields`·`bindWdg`). 카드가 타임아웃(IWDG)과 Refresh 가능 구간·리셋 시점(WWDG)을 보여 주고, Early wakeup interrupt를 켜면 NVIC `WWDG_IRQn`도 켠다.
- 생성: `MX_IWDG_Init`에는 클록 켜기가 없다(LSI). `MX_WWDG_Init`은 `__HAL_RCC_WWDG_CLK_ENABLE` 뒤 Init. `irq-handlers.js`가 `WWDG_IRQHandler → HAL_WWDG_IRQHandler(&hwwdg)`. EWI + NVIC이면 `HAL_WWDG_EarlyWakeupCallback`(USER CODE 안에서 `HAL_WWDG_Refresh`). IWDG를 켠 새 예제 루프는 `HAL_IWDG_Refresh` 뒤 타임아웃의 절반(최대 500 ms)만 쉰다.
- 해석기: `src/hal-wdg.js`(`HalWdg`, 확장 목록 마지막). IWDG 타임아웃과 WWDG 0x40→0x3F는 예약 이벤트에서 `r.restart()`, 창 밖 `HAL_WWDG_Refresh`는 `invoke`가 `{kind:'reset'}`을 내 그 자리에서 멈춘다. EWI는 `WWDG_IRQn` 대기열 → `HAL_WWDG_IRQHandler`가 비운다. 리셋 원인은 `hal.resetFlags`(RCC_CSR 비트 번호 집합, 전원 켤 때 POR·PIN, F4는 BOR도)에 두고, 세션의 reset 훅이 새 HAL에 `inheritReset(old)`로 넘긴다(`resetCause` 없으면 SFT). `__HAL_RCC_GET_FLAG`·`__HAL_RCC_CLEAR_RESET_FLAGS`.
- 에뮬레이터에서 고친 것(`stm32f446/system.js`): `Wwdg`가 카운터 기준점을 `this.base`에 둬 SoC의 주소 필드와 겹쳤다(→ `anchor`). HAL은 CR을 쓴 뒤 CFR을 쓰는데 CFR 쓰기가 일정을 다시 잡지 않아 Prescaler·EWI가 반영되지 않았다. `Iwdg.periodUs`가 F103에서도 32 kHz였다(`soc.lsiHz` 40000). F103 리셋 때 이전 CSR 플래그를 0x74가 아닌 0x24에서 읽게 했다(`rcc.csrOffset`).
- 시험: 단위 `wdg-config`, 해석기 `wdg`, 툴체인 `wdg`(실제 HAL, 두 보드: IWDG 리셋·EWI 유지·WWDG 늦은/이른 Refresh 리셋·리셋 플래그), E2E `wdg`.
- 남음: IWDG Window(F4 HAL에 없음), STOP/Standby에서의 동작, DBGMCU 정지 설정 UI.

## 1.30.1 .ioc만 가져올 때 main.c도 생성

- 사용자 보고: CubeIDE 프로젝트(OLED, STM32F103RBT6)의 .ioc를 가져왔는데 적용이 안 되는 것 같다. 가져오기 자체는 맞았지만(SPI1·I2C1 리맵·USART2·HSE 72 MHz·핀 라벨) `firmware-import.js`가 .ioc만 있으면 `mcu`만 바꾸고 코드는 그대로 둬, main.c에 MX_*_Init이 하나도 없었다.
- 이제 C 소스 없이 .ioc만 가져오면 Pinout의 코드 버튼과 같은 `keepUserCode(현재 코드, 새 생성 코드, 이전 설정의 생성 코드)` + `dropShadowedHandlers`로 main.c를 다시 만든다(`regenerated`를 돌려주고 로그에 알림). 현재 main.c에 `/* USER CODE BEGIN` 구역이 없으면(직접 쓴 코드) 바꾸지 않고 경고로 안내한다. 생성이 안 되는 설정이면 이유를 경고로 남기고 코드는 둔다.
- 시험: 단위 `project`(USER CODE 유지·직접 쓴 코드 유지), E2E `ioc-import`(대화상자를 바꿔 .ioc 하나를 가져와 Pinout·main.c·USER CODE 확인).

## 1.30.0 DAC (NUCLEO-F446RE)

- 기능 목록 3번의 다음 항목. STM32F103RB(중밀도)에는 DAC가 없다.
- `src/dac-config.js`: 프로젝트 `mcu.peripherals.DAC.channels.OUT1|OUT2`(trigger, buffer false, wave NOISE|TRIANGLE, amplitude 0~11 = MAMP)와 `validateDac`, `dacProblems`(채널 핀 필요), `dacInitLines`, `dacFromIoc`(DAC.DAC_Trigger/DAC_Trigger2, 버퍼·파형 키). 채널은 핀 기능 `DAC_OUT1`(PA4)·`DAC_OUT2`(PA5)로 켠다(mcu-family F4 extra `DAC`). GPIO 모드는 ANALOG(gpio-config, 해석기 HAL_GPIO_Init 검사). .ioc 핀 신호는 CubeMX F4가 쓰는 `COMP_DAC1_group`. Pinout 카드 `src/dac-ui.js`.
- DMA: `DAC1`(DMA1 Stream5 CH7)·`DAC2`(Stream6 CH7), 폭 HALFWORD, `__HAL_LINKDMA(&hdac, DMA_Handle1/2, …)`. 생성 코드는 DMA 없는 채널만 `HAL_DAC_Start`(DMA는 사용자의 표로 `HAL_DAC_Start_DMA`). `TIM6_DAC_IRQn`은 TIM6과 DAC가 함께 쓰는 줄이라 핸들러가 둘 다 부르고(irq-handlers), DAC만 켜져 있어도 NVIC 검사가 통과한다.
- .ioc 가져오기 수정: CubeMX는 요청이 한 채널뿐이면 `Dma.<요청>.n.Channel`을 쓰지 않아 채널이 0으로 읽혔다(이제 요청 표에서 찾음). `Mcu.IPn=DMA`가 "실행 모델 미지원"으로 나오던 것도 고쳤다.
- 에뮬레이터 `src/emu/stm32f446/dac.js`: CR(EN·TEN·TSEL·WAVE·MAMP·DMAEN, 채널 2는 16비트 위), SWTRIGR, DHR12R/12L/8R(1·2·D), DOR, SR. 트리거는 `soc.trigger(name)`(타이머 TRGO가 이미 보내던 것)로 받고 `triggerWanted`로 타이머가 TRGO 이벤트를 계속 만들게 한다. 아날로그 모드 핀(`gpio.js` mode 3)은 `soc.analogOutput(pin)`이 있으면 그 전압의 OUTPUT으로 알린다. 빌드 모듈에 `hal_dac`·`hal_dac_ex`(native-build F4_MODULES)를 넣었다.
- 내장 해석기 `src/hal-dac.js`: 핀 전압 = DOR/4095 × 3.3 V(runtime.gpio OUTPUT). 트리거 없으면 SetValue 즉시, TRGO 트리거는 해당 타이머(TRGO Update, 동작 중)의 갱신마다, Start_DMA는 hal-dma의 `start`(itemUs = 타이머 주기)로 표를 내보내고 Half/Cplt 콜백. 회로 재계산 부담 때문에 갱신 5 kHz까지(넘으면 에뮬레이터 안내). TIM8·EXTI9 트리거는 해석기에서 미지원.
- 시험: 단위 `dac-config`(3), 해석기 `dac`(3: SetValue와 ADC 되읽기, TIM6 DMA 표·콜백·TIM7 삼각파, 오류), 툴체인 `dac`(실제 HAL·에뮬레이터: 2048 → 1.65 V, TIM6 1 kHz DMA 계단, TIM7 삼각파 0~15), E2E `dac`.
- 남음: DMA 언더런 플래그·인터럽트, 출력 버퍼의 부하 특성(지금은 40 Ω 전압원), 해석기의 TIM8·EXTI9 트리거, DAC 예제(사인파 표).

## 1.29.0 RTC (두 보드)

- 기능 목록 3번의 다음 항목. CubeMX Timers › RTC의 주요 설정을 두 보드에 넣었다.
- `src/rtc-config.js`: 프로젝트 `mcu.peripherals.RTC`(clockSource LSE|LSI, time, date, hourFormat 12(F4만), alarm{시·분·초, F4 마스크·date}, wakeUp{clock, counter}(F4만))의 검증 `validateRtc`, `rtcInitLines`(MX_RTC_Init), `rtcFromIoc`(RTC.Hours·WeekDay·Hours_A·AlarmMask*·WakeUpClock·WakeUpCounter, RCC.RTCClockSelection/RTCFreq_Value, VP_RTC_VS_*). 생성 코드는 CubeMX 기본 Data Format처럼 BCD 값과 `RTC_FORMAT_BCD`를 쓴다: F1 HAL은 BIN 형식의 월(RTC_MONTH_DECEMBER = 0x12)을 바꾸지 않아 날짜가 멈추기 때문이다(실제 HAL·에뮬레이터 시험에서 확인). MSP 부분(LSE/LSI 켜기, `HAL_RCCEx_PeriphCLKConfig` RTC, F1 PWR·BKP 클록과 백업 접근, `__HAL_RCC_RTC_ENABLE`)도 MX_RTC_Init 안에 쓴다. 프리스케일러: F4 LSE 127/255, LSI(32 kHz) 127/249, F1 `RTC_AUTO_1_SECOND`.
- 주변장치 목록(`mcu-family.js` extra `RTC:{}`)과 NVIC: F4 `RTC_Alarm_IRQn`·`RTC_WKUP_IRQn`, F1 `RTC_IRQn`·`RTC_Alarm_IRQn`. 핸들러는 `irq-handlers.js`(HAL_RTC_AlarmIRQHandler, HAL_RTCEx_WakeUpTimerIRQHandler, HAL_RTCEx_RTCIRQHandler). Pinout 카드는 `src/rtc-ui.js`(값이 틀리면 카드에 바로 표시).
- 내장 해석기 `src/hal-rtc.js`(`HalRtc`, extensions): 2000-01-01부터의 초로 달력을 세고, 프리스케일러가 1 Hz가 아니면 그 비율로 빠르거나 느리게 간다. F4 요일은 쓴 값에서 자정마다 1씩, F1 요일은 HAL처럼 날짜로 계산(일요일 0). F1에서 BIN 형식으로 10~12월 상수를 쓰면 실제처럼 멈추는 대신 이유를 알리는 오류를 낸다. `catalog-peripherals.js`의 F4 `HAL_RCCEx_PeriphCLKConfig`는 I2S 외 설정에 HAL_ERROR를 돌려줬는데, RTC 선택(`RCC_PERIPHCLK_RTC`)은 성공으로 둔다.
- 에뮬레이터: F446 `Rtc`에 알람 A/B(ALRMAR/ALRMBR, MSK1~4·WDSEL, 1 Hz 갱신마다 비교, ALRAF/ALRBF → EXTI 17)를 넣고, RTC_ISR[13:8]은 쓰기 보호 없이 지울 수 있게 했다(RM0390 22.6.4, HAL 핸들러가 잠금 없이 지움 — 전에는 WakeUp 플래그가 안 지워져 한 번만 울렸다). F103은 `src/emu/stm32f103/rtc.js`의 `RtcF1`(CRH/CRL/PRL/DIV/CNT/ALR, CNF 설정 모드, RSF, SECF/ALRF/OWF, RTCCLK = RCC_BDCR RTCSEL·RTCEN·LSERDY, PWR DBP 쓰기 보호, RTC_IRQn·EXTI 17)와 `BkpF1`(DR1~DR10, RTCCR, CR, CSR). 주의: SoC가 주변장치의 `base`를 레지스터 주소로 쓰므로 모델 안에서 그 이름을 쓰면 안 된다(처음에 카운터 기준점을 `base`로 둬서 모든 접근이 NaN 주소가 됐다).
- 시험: 단위 `rtc-config`(3), 해석기 `rtc`(3), 툴체인 `rtc`(두 보드 실제 HAL: 23:59:58 → 다음 날, 00:00:02 알람 A, F4 1 Hz WakeUp), E2E `rtc`(F103 카드·생성·실행 출력과 알람, F446 12시간·WakeUp 생성).
- 남음: RTC 출력 핀(AFO_ALARM·512 Hz), Tamper·Timestamp, Alarm B 화면, SubSeconds 마스크, Smooth calibration, 리셋 뒤 달력 유지(에뮬레이터는 리셋 때 지움), F446 에뮬레이터 달력이 프리스케일러·클록과 무관하게 1초씩 가는 점.

## 1.28.2 부품 목록 겹침

- 부품 목록(`#part-list`)은 세로 flex 목록인데 카드(`.part-card`, `shell.css`)가 기본값 `flex-shrink:1`이라, 목록이 길면 카드가 내용 높이보다 작게 눌려 접힌 이름·설명이 다음 카드 위로 넘쳤다(사용자 화면 캡처). 카드에 `flex:0 0 auto`를 줬다. `workflow.e2e`가 목록을 220px로 좁혀 넘치는 카드가 없는지 본다.
- CI: E2E·패키지 작업의 Electron 받기를 최대 4번 시도(221b3d8, 1.28.1 CI의 E2E 1/3이 GitHub 504로 시험 전에 실패).

## 1.28.1 ARM GCC 빌드 속도 · CI 분할·재시도

- 사용자가 릴리스가 너무 오래 걸린다고 해서 원인을 찾았다(2026-11-09).
- `desktop/native-build.cjs` `build`: 번역 단위를 `os.cpus()`(최대 8)개씩 동시에 컴파일한다. 각 단위의 출력은 모았다가 소스 순서대로 쓰고, 첫 실패 단위로 오류를 낸다(빌드 탭·진단 동일). DWARF 4용 `--strip-debug` libgcc.a를 빌드마다 만들던 것(10 MB, 3.3초)을 `os.tmpdir()/stm-simulator-dwarf4/<경로·크기·시각 해시>/libgcc.a`에 한 번 만들어 다시 쓴다(고유 이름으로 쓴 뒤 rename). 빌드 한 번 16초 → 2.8초(이 PC, 링크 포함).
- CI(`build-windows.yml`): E2E는 3묶음 `node --test --test-shard=i/3`(전에는 고정 목록이라 새 파일이 모두 2묶음에 들어가 5.4분 대 2.1분). 패키지 작업은 `~\AppData\Local\electron-builder\Cache`를 캐시하고 `npm run build`가 실패하면 한 번 다시 시도한다(1.28.0 CI는 NSIS 다운로드 504로 실패). `scripts/verify-release.ps1`은 게시한 파일 받기를 최대 4번(15·30·45초 간격) 시도한다(1.28.0 게시 확인이 504로 실패).
- 진행 방식: 버전 푸시 전 로컬 전체 검사(45~60분, 그중 59분이 모든 예제를 두 보드로 빌드하는 `arm-examples`)는 하지 않는다. 바뀐 부분의 시험과 패키지 검사만 돌리고 나머지는 CI가 한다.

## 1.28.0 TIM6/TIM7 기본 타이머 (NUCLEO-F446RE) · DS3231 모듈 다리·이름

- DS3231(사용자 요청, 5a21bf4·87e2617):
  - 이름: `app-circuit.js` `addPart`가 접두어+번호로 이름을 짓는데, 접두어(변형 ID 앞부분 대문자)가 숫자로 끝나면 DS32311처럼 붙어 버렸다. 숫자로 끝나는 접두어는 첫째를 접두어 그대로, 다음부터 `-2`, `-3`을 붙인다(MCP4725·ADS1115 등도 같음).
  - 다리: `ON_CONTACT_PINS` 단자를 사진의 헤더 구멍(x = -91) 위에서 기판 밖 두 칸(x = -119)으로 옮겼다. 다리는 `render.js`가 사진 패드(`part-art.js` PADS)에서 단자까지 그리므로, 단자가 패드와 같던 1.27.0에는 다리가 없었다.
  - 오른쪽 통과 핀 4개를 연결점에서 뺐다(카탈로그 핀 6개, `catalogTies`·PADS에서도 제거). 변형 ID `ds3231-zs042-10`은 저장 파일 호환을 위해 그대로 둔다. `project.js` `migrateZs042`가 1.27.0 파일의 p7~p10 배선·빵판 핀을 p3~p6으로 옮긴다(같은 선끼리 잇던 배선은 없앤다).

- 기능 목록 3번(CubeMX와 다른 점)의 다음 항목(801b15d). STM32F103RB(중밀도)에는 TIM6/7이 없어 F446RE만 해당한다. 펌웨어 에뮬레이터(`src/emu/stm32f446/timer.js`, `basic: true`)는 이미 있었고, 화면·생성·가져오기·해석기를 붙였다.
- `timer-config.js`: `TIMER_ROUTES`에 채널 없는 `TIM6:{}`·`TIM7:{}`, `isBasicTimer`, `CHANNEL_TIMER_IDS`(GPIO_AF 상수용), `timerIrq(id)`(TIM6 → `TIM6_DAC_IRQn`)·`timerOfIrq`, `TIM_TRGO`. IRQ 이름을 `id+'_IRQn'`으로 만들던 곳(mcu-family `irqNamesOf`, hal.js 드레인·PINOUT_IRQS, hal-timers 큐, hal-generator, irq-handlers, mcu-config NVIC 검사)은 이 함수로 바꿨다.
- 프로젝트 값: 기본 타이머는 `mode:'base'`만, Counter Mode·channels 불가, `trgo`('ENABLE'|'UPDATE', Reset은 저장 안 함)는 기본 타이머에서만. Pinout 카드는 동작 모드·Counter Mode 대신 Trigger Event Selection(`basicTimerField`, `data-timer-trgo`).
- 생성: Init에 ClockDivision을 쓰지 않고(CubeMX와 같음), `HAL_TIM_Base_Init` 뒤에 늘 `TIM_MasterConfigTypeDef sMasterConfig`와 `HAL_TIMEx_MasterConfigSynchronization`. 해석기는 TRGO Reset/Enable/Update·MasterSlaveMode DISABLE을 받아 두기만 한다(듣는 DAC·ADC 외부 트리거가 아직 없음). 기본 타이머의 채널·Down 카운트 호출은 오류. `hal-nvic` IRQ 번호 TIM6_DAC 54·TIM7 55.
- device-assistance의 타이머 바꾸기 후보에서 기본 타이머를 뺐고, `f1Unavailable`은 TIM6/7을 막는다.
- 시험: 단위 `tim-basic`(4), 해석기 `timer-basic`(3), 툴체인 `tim-basic`(실제 HAL·에뮬레이터, 빌드 환경의 TIM6_DAC_IRQHandler, CR2 MMS = Update), E2E `tim-basic`(F446RE로 바꾼 뒤 카드·생성·실행).
- 남음: SYS Timebase Source를 TIM으로(현재 SysTick 고정, `.ioc`의 `VP_SYS_VS_timN`은 읽지 않음), TRGO를 쓰는 DAC 트리거(DAC 없음), TIM9~14.

## 1.27.0 TIM Output Compare · Counter Mode · printf float 늘 켬 · DS3231 ZS-042 모듈

- printf float(사용자 요청): 1.25.0의 툴바 칸·실행 안내·예제 켜기와 `src/printf-float.js`를 지웠다(1a1a5c6). ARM 빌드 두 곳은 늘 `-u _printf_float`, 해석기는 늘 `%f`를 출력한다. 1.25.0~1.26.0이 저장한 `build` 칸은 `validateProject`가 버린다(`tests/unit/printf-float.test.js`).
- DS3231(사용자 요청, bc3d163):
  - 새 부품 `ds3231-zs042-10`(ZS-042: 38×22 mm 파란 기판, 왼쪽 6핀 32K·SQW·SCL·SDA·VCC·GND, 오른쪽 4핀 통과 SCL·SDA·VCC·GND). 사진은 Figma 생성(글자·로고 없음), 헤더 구멍은 `part-art.js` PADS, 핀은 `ON_CONTACT_PINS`, 오른쪽 4핀은 `catalogTies`로 왼쪽과 묶는다. 모델 단자는 `catalog-model.js`의 `[5,6,4,3,1,2]`(VCC, GND, SDA, SCL, 32K, SQW)와 `eepromAddress:0x57`.
  - 레지스터 모델 `src/ds3231.js`(기존 `ds3231-8`도 사용): 00h~06h는 쓴 값에 흐른 초를 더한다(실행 시작은 PC 지역 시각, 초를 쓰면 1초 분주 초기화). 12/24시간, 세기 비트, 요일은 자정마다 세는 카운터, 알람 1·2(마스크·DY/DT)는 상태 레지스터를 읽을 때 A1F/A2F를 세운다. 제어 CONV는 바로 끝, 상태의 OSF·A1F·A2F는 지우기만, 온도 11h·12h는 부품 속성 `temperature`(0.25 °C). 포인터는 12h 다음 00h. AT24C32: 12비트 주소, 32바이트 페이지 안에서 쓰기 순환.
  - 두 주소: `device-defs.js` `answersI2c`(인터프리터 `buses.js`·펌웨어 `firmware-session.js`), 주소를 `writeI2c/readI2c`에 넘긴다.
  - 남음: SQW/INT 핀 출력(알람 인터럽트·1 Hz 사각파)과 32K 출력은 없다.

[FEATURES.md](docs/FEATURES.md) 3번. 근거는 CubeMX 6.18 DB `TIM1_8-gptimer2_v2_x_Cube_Modes.xml`(CounterMode, OCMode_n, OCPolarity_n, Pulse, "Output Compare CHn" 모드)이다.
- 설정(`mcu-config.js`):
  - 타이머 모드에 `oc`가 있다(`timer-config.js` `TIMER_MODES`).
  - `TIM_OC_MODES`: TIMING(Frozen, CubeMX 기본)·ACTIVE·INACTIVE·TOGGLE·FORCED_ACTIVE·FORCED_INACTIVE. `timChannelParams(mode)`가 모드별 채널 값 목록이다(PWM은 PWM1/PWM2).
  - `TIM_COUNTER_MODES`: UP·DOWN·CENTERALIGNED1~3. `counterMode`는 Up이 아니면 저장한다. 엔코더 모드에서는 Up만 된다.
- 생성(`hal-generator.js`): `CounterMode`, `HAL_TIM_OC_Init`, 채널마다 OCMode·Polarity·Pulse를 다시 쓴 뒤 `HAL_TIM_OC_ConfigChannel`, `HAL_TIM_OC_Start`(NVIC가 켜지면 `_IT`와 `HAL_TIM_OC_DelayElapsedCallback` 틀).
- .ioc(`importIoc`):
  - 키의 Java properties 이스케이프(`\ `, `\#`)를 푼다(8f9cd39). 지금까지는 실제 CubeMX 파일의 `TIM2.Pulse-PWM\ Generation1\ CH1` 같은 키를 못 읽어 1.24.0의 PWM 채널별 설정이 빠졌다.
  - IPParameters의 "Output Compare n CHn"이면 `oc` 모드다. `OCMode_n`(없으면 Frozen), `OCPolarity_n`, `Pulse-Output Compare n CHn`, `CounterMode`를 읽는다.
- Pinout 화면(`src/timer-ui.js`): Counter Mode 칸, PWM Generation / Output Compare CHn 칸(Mode, Pulse, CH Polarity)과 핀 동작 안내(일치 주파수, 토글 사각파, 첫 일치 뒤 유지, 바로 고정). PWM과 OC를 바꾸면 채널 Mode는 지운다.
- 해석기(`hal-timers.js`):
  - 카운터를 한 주기 안의 위치(phase)로 둔다. Up CNT = u, Down CNT = ARR − u, Center CNT = u ≤ ARR ? u : 2·ARR − u. 주기는 Center면 2·ARR, 아니면 ARR + 1이다.
  - Center 모드는 갱신 인터럽트가 ARR 틱마다다. PWM은 타이머 클록 / 2·ARR, 듀티 CCR / ARR이다. `__HAL_TIM_IS_TIM_COUNTING_DOWN`, `__HAL_TIM_SET_COUNTER`가 방향을 따른다.
  - 출력 비교: `HAL_TIM_OC_ConfigChannel/Start/Stop(_IT)`, `__HAL_TIM_SET_COMPARE`. Toggle은 PWM처럼 그린 사각파(일치 횟수 / 2, 2000 Hz까지)이고, Active/Inactive는 다음 일치에서 핀을 바꾸며, `_IT`는 일치마다 `HAL_TIM_OC_DelayElapsedCallback`(htim->Channel)을 부른다.
- 에뮬레이터:
  - 타이머 `refreshOutputs`는 레벨뿐 아니라 채널 출력 켜기(CCxE)와 비교/캡처 전환(CCxS)이 바뀔 때도 핀 상태를 다시 알린다(1c247ff, F4·F1 공용). 앱의 생성 코드는 MX_GPIO_Init에서 타이머 핀을 AF로 둔 뒤 타이머 클록을 켜는데, 클록이 꺼진 동안 입력으로 알려진 채널 핀이 출력이 Low인 채로 켜지면 입력으로 남아 있었다. 처음 시도한 "RCC 클록 켜기 때 모든 핀 다시 알리기"는 리셋 상태(출력 비교)의 입력 캡처 핀을 Low 출력으로 알려 timer_capture·timer_encoder 펌웨어 시험을 깨뜨려 버렸다.
  - 중앙 정렬 Toggle 출력 주파수는 일치 횟수를 따른다. CCR = ARR일 때 일치를 두 번 세던 것을 한 번으로 고쳤다.
- 시험: 단위 `tests/unit/tim-oc.test.js`, 해석기 `tests/interp/timer-oc.test.js`, 툴체인(CI firmware 단계) `tests/toolchain/tim-oc.test.mjs`, E2E `tests/e2e/tim-oc.e2e.test.mjs`.

## 1.26.0 Clock Configuration(클록 트리) · ADC1 Sampling Time

[FEATURES.md](docs/FEATURES.md) 3번, [CLOCK-TREE-PLAN.md](docs/CLOCK-TREE-PLAN.md).
- 모델(`src/clock-tree.js`): 선택 항목 `mcu.clock`.
  - F446: `sysclkSource` HSI/HSE/PLLCLK, `pllSource`, `pllM/N/P/Q`.
  - F103: `pllSource`(HSI = HSI/2), `hsePrediv`, `pllMul`.
  - 공통: `ahb`, `apb1`, `apb2`, `adcPrescaler`.
  - `clockFrequencies`는 APB 분주가 1이 아니면 타이머 클록을 ×2로 계산한다.
  - `clockTreeProblems`의 한계는 CubeMX 6.18 DB 값이다(F446 VCO 입력 0.95~2.1, VCO 100~432, PLLCLK 24~180, APB1 45, APB2 90, ADC 36 MHz / F103 72·36·72, ADC 14 MHz).
  - `flashLatency`, `needsOverDrive`(HCLK > 168 MHz)도 여기서 계산한다.
  - HSE는 ST-LINK MCO 8 MHz BYPASS로 고정했다.
- 호환:
  - `clock`이 없으면 예전과 같다(`timerClockHz`, `clockPlan`/`clockPlanF1`, 생성 코드도 그대로).
  - `clock`이 있으면 `validateMcu`가 `timerClockHz`를 APB1 타이머 클록으로 맞춘다. 범위 검사(`f.clock.valid`)는 건너뛴다.
  - `treeFromTimerHz`는 예전 값이 뜻하는 HSI 트리다. Clock 탭을 켤 때 시작값으로 쓴다.
- 생성(`hal-generator.js` `treeClockLines`): 쓰는 발진기만 OscillatorType에 넣는다. HSE는 `RCC_HSE_BYPASS`(F1은 `HSEPredivValue`), PLLR = 2, Over-drive, latency, ADC `ClockPrescaler`(F4)·`AdcClockSelection`(F1)을 쓴다. 머리 주석에 각 클록이 들어간다.
- .ioc(`clockTreeFromIoc`): 설정 키(SYSCLKSource, PLLSourceVirtual, PLLM/N/P/Q, PLLMUL, HSEDivPLL, *CLKDivider, ADC1.ClockPrescaler, ADCPresc)가 있을 때만 트리를 읽는다. 생략된 키는 CubeMX 기본값(PLLM 16, PLLN 192, PLLP 2, PLLQ 2, PLLMUL 2)이다. 예전 값과 클록이 같으면(CubeMX 보드 기본 84 MHz HSI PLL 등) 트리를 두지 않는다.
- Pinout Clock 탭(`src/clock-ui.js`, `index.html` `#pinout-clock-panel`, `pinout-ui.js` `renderClock`/`syncTimerClock`):
  - 클록 트리 켜기·끄기, 프리셋(`CLOCK_PRESETS`: 보드 기본, 최대), 원본·PLL·분주 선택이 있다.
  - 주파수 표에 한계를 넘은 줄이 `clock-over`로 표시된다. 같은 오류가 `#pinout-errors`에도 나온다.
  - 트리를 쓰면 APB1 타이머 입력 클록 칸은 비활성이다.
- 해석기: `Hal.clocks`. `HAL_RCC_GetPCLK1Freq`, 타이머(TIM1/8/9/10/11은 APB2 타이머 클록), DMA HCLK, F1 ADC 시간이 트리 값을 쓴다.
- ADC1 Sampling Time(`mcu-config.js` `ADC_SAMPLING`, `adcSamplingMacro`, `peripherals.ADC1.samplingTime`):
  - 앱 기본값은 예전처럼 가장 긴 시간(480 / 239.5)이고 저장하지 않는다. CubeMX 기본은 가장 짧은 시간이다.
  - .ioc `ADC1.SamplingTime-0\#ChannelRegularConversion`을 읽고, 없으면 CubeMX 기본으로 둔다.
  - Pinout 카드는 한 번 변환 시간(샘플 + 12 / 12.5 클록 ÷ ADC 클록)을 보여 준다.
- 시험:
  - 단위: `tests/unit/{clock-tree,adc-sampling}.test.js`
  - 툴체인(CI firmware 단계): `tests/toolchain/{clock-tree,adc-sampling}.test.mjs` — 에뮬레이터 SystemCoreClock·PCLK, UART 115200, SMPR2·변환 시간
  - E2E: `tests/e2e/{clock-tree,adc-sampling}.e2e.test.mjs`
  - 180 MHz에서 에뮬레이터는 한 tick의 실제 시간 예산에 걸려 시뮬레이션 시간이 실시간보다 느리다. 시험은 정해진 시뮬레이션 시간까지 tick을 반복한다.

## 1.25.0 printf float 설정 · it.c 핸들러 중복 안내 · 핀 과전압 · 입력 중 자동완성 · DWARF 4 · FPB-RA6E1 실물 확인

[FEATURES.md](docs/FEATURES.md) 2·4~8번.
- printf float(4번, 1.27.0에서 사용자 요청으로 지움 — 지금은 늘 켜짐): 프로젝트 `build.printfFloat`(새 프로젝트 `false` = CubeIDE 기본, 이 칸이 없는 예전 프로젝트는 `true`로 봄). ARM 빌드 두 곳(`native-build.cjs`, `ra-build.cjs`)이 켜졌을 때만 `-u _printf_float`, 지문(fingerprint)에 `build` 포함. 해석기 `hal-stdio.js`는 꺼지면 `%f/%e/%g`를 빈칸(newlib-nano와 같음). `usesFloatPrintf`(printf 계열 형식 문자열, 주석 제외)가 참인데 꺼져 있으면 실행마다 출력 탭에 `PRINTF_FLOAT_NOTICE` 한 번. IDE 툴바 `#printf-float`. 예제 적용(`applyHalExample`·`applyLectureExample`·장치 Docs)은 `withExamplePrintfFloat`로 실수를 찍는 예제만 켬.
- it.c 핸들러 중복(6번, `src/irq-duplicates.js`): `irqHandlers(mcu)`(NVIC가 켜진 줄·DMA 스트림)와 `SysTick_Handler`를 main.c·추가 .c(이름이 `*_it.c`인 파일 제외)에서 찾음(주석·`#if 0` 제외, 줄 번호 유지). 생성기가 쓰는 형태(`{` 뒤 `/* USER CODE BEGIN <IRQ> 0 */`)는 제외. `circuitDiagnostics`가 경고 `irq-duplicate:<이름>`, 대상 `{type:'code',file,line}` → `focusIssue`가 그 파일·줄로 이동. 빌드는 그대로(앱은 사용자 핸들러를 씀).
- 핀 과전압(5번, `src/pin-tolerance.js`): I/O 구조 F446RE는 PA4·PA5만 TTa, F103RB는 PA0~7·PB0·PB1·PB5·PC0~5·PC13~15가 TT(그 밖 FT). 한계 FT 5.5 V, TT·TTa·ADC 모드 FT 3.6 V, 하한 −0.3 V. `circuitDiagnostics`가 헤더 핀(`signal:Pxn`)의 풀이 전압을 보고 오류 `overvoltage:<핀>`. 실행 중이면 `renderIssues`가 실행마다 핀당 한 번 출력 탭에 씀(`state.overvoltageLogged`, 실행 시작 때 비움). RA 보드·다른 보드는 제외. 핀 구조 표는 데이터시트 원문을 받지 못해(st.com 접속 실패) 알고 있던 표로 작성 — WORKLOG 남은 사항.
- 입력 중 자동완성(7번): clangd 결과의 `isIncomplete`를 Monaco에 넘김, 질의 전 `languageService.flush()`로 편집 내용 동기화(`native-ide-ui.js` `flushLanguage`), Monaco 단어 목록 끔(`wordBasedSuggestions:'off'`), 치는 중인 단어는 식별자 후보에서 뺌.
- DWARF 4(8번): ARM 빌드 `-gdwarf-4`, 툴체인 libgcc.a는 `--strip-debug` 사본(`<build>/dwarf4-libs`)으로 링크해 DWARF 5 조각이 남지 않음. `elf.js` 줄 표는 0번지에서 시작하는 시퀀스(--gc-sections로 지워진 함수)를 건너뜀.
- FPB-RA6E1 실물(2번 6단계): J-Link V9.92·J-Link-OB-S124에서 기록·검증·리셋, LED1 토글, 디버그 중단점·호출 스택·`SystemCoreClock` 확인. 보드는 32.768 kHz 수정이 있으나 E25/E26이 열려 있어 `BSP_CLOCK_CFG_SUBCLOCK_POPULATED (0)`. GDB(`gdb-mi.cjs` `aliases`)와 에뮬레이터(`firmware-session.js` `RA_MAIN`)가 main.c 중단점·프레임을 `src/hal_entry.c`와 잇는다. `JLinkGDBServerCL -nogui`(값 없음).
- 시험: `tests/unit/{printf-float,irq-duplicates,pin-tolerance}.test.js`, `tests/toolchain/{printf-float,dwarf-version}.test.mjs`(CI firmware 단계), `tests/e2e/{printf-float,irq-duplicate,pin-overvoltage,completion}.e2e.test.mjs`, `tests/firmware/firmware-ra6e1.test.js`(FSP 디버그 줄).

## 1.24.1 ARM GCC 에뮬레이터의 ADC 단일 변환 안내

- 에뮬레이터 ADC(`emu/stm32f446/adc.js` `Adc.staleRead`, F103은 `AdcF1.externalTrigger`만 다름): 정규 변환 결과를 DR에 쓰면 `fresh`. DR을 다시 읽을 때 새 변환이 없고, CONT·DMA·외부 트리거가 아니며, 채널이 하나이고, 지금 입력을 변환한 값이 DR 값과 12비트 기준 40 넘게 다르면 `soc.env.warn`으로 한 번 알린다(값은 실물처럼 그대로).
- `FirmwareSession`: `warn` 옵션(없으면 '경고' 프로토콜 기록), 같은 문구는 한 번. `app-run.js`가 두 엔진 모두에 `warn`을 넘겨 출력 탭(`log(…,'error')`)과 프로토콜 모니터에 쓴다. 전에는 해석기 안내가 프로토콜 기록에만 갔다.
- 시험: `tests/toolchain/adc-continuous.test.mjs`(두 보드 단일 모드는 안내 1번·연속 모드는 0번), `tests/e2e/adc-continuous.e2e.test.mjs`(GCC 엔진: 예제는 접점을 따라가고 안내 없음, 제보 코드는 값 고정·안내 1번).

## 1.24.0 TIM PWM 채널별 설정 · I2C1 Parameter Settings

- TIM(`mcu-config.js` `peripherals.TIMx.channels`: `CH1`~`CH4`의 pulse·polarity HIGH/LOW·ocMode PWM1/PWM2, `TIM_CHANNEL_PARAMS`, 타이머 Pulse·High·PWM1과 같은 값은 저장하지 않음): 채널 설정이 있으면 `MX_TIMx_Init`이 ConfigChannel마다 `channel.OCMode/OCPolarity/Pulse`를 다시 쓴다(없으면 예전처럼 Pulse 하나). .ioc의 `Pulse-PWM GenerationN CHN`·`OCPolarity_N`·`OCMode_PWM-PWM GenerationN CHN`. Pinout 타이머 카드에 채널별 Pulse·Mode·CH Polarity와 출력 High 비율. 내장 해석기는 PWM1·High만(`TIM_OCMODE_PWM2`·`TIM_OCPOLARITY_LOW` 상수는 추가해 안내 메시지가 나온다).
- I2C1(`ownAddress` 7비트 → `OwnAddress1 = 주소 << 1`, `dutyCycle` '16_9'은 100 kHz 초과에서만, `noStretch`): 생성 코드·.ioc(`I2C1.OwnAddress`는 OwnAddress1 값으로 보고 1비트 내림)·Pinout 카드. 해석기 상수 `I2C_DUTYCYCLE_16_9`·`I2C_NOSTRETCH_ENABLE`.
- 시험: `tests/unit/{tim-channels,i2c-params}.test.js`(+ `helpers/tim-channels.js`), `tests/toolchain/tim-channels.test.mjs`(두 보드 CH1 25 %·CH2 PWM2·Low 75 %, CI firmware 단계), `tests/e2e/peripheral-params.e2e.test.mjs`(USART·SPI·TIM·I2C Pinout → main.c; 이전 이름 uart-params).

## 1.23.0 FSP 원본 색인 · J-Link 실물 보드 · USART/SPI Parameter Settings

- FSP 원본(RA6E1-PLAN 5단계): `desktop/sdk-index.cjs` LAYOUT에 `R7FA6E10F`(도구 키 `fsp`, `walk`로 설치 폴더의 ra/·Drivers/CMSIS/Include 전체, GCC가 아닌 `cmsis_armcc`·`armclang`·`iccarm`·`tiarmclang` 제외). 정의 이동·자동완성·읽기 전용 탭은 STM과 같은 IPC(`native:sdk-*`).
- J-Link(6단계, **실물 확인 전**): `desktop/jlink.cjs` — `listJlinks`(PnP USB VID_1366, 일련번호 앞 0 제거, 보드 이름 FPB-RA6E1), `findJlink`(C:/Program Files/SEGGER/JLink*/JLink.exe), `programJlink`(J-Link Commander `-device R7FA6E10F -if SWD -speed 4000`, 명령 파일 `r h loadfile firmware.hex r g qc`), `gdbServerArgs`(JLinkGDBServerCL 127.0.0.1:2331, `-singlerun`). `native-ide.cjs`: RA 프로젝트의 실물 실행·디버그는 J-Link(`raDevice`·`startJlinkServer`, GDB 리셋 `monitor reset` — `gdb-mi.cjs` `resetCommand`), `listBoards`가 ST-LINK와 J-Link를 함께 주고(`probe`), STM 프로젝트에 J-Link를 고르면 거부. 도구 키 `jlink`(개발 도구 설정). OpenOCD는 RA 플래시 드라이버가 없어 쓰지 않는다. 이 PC에는 J-Link OB(일련번호 831363305)가 연결되어 있지만 SEGGER 소프트웨어가 없어 기록·디버그는 아직 실물로 확인하지 않았다.
- USART Parameter Settings(`mcu-config.js` `UART_PARAMS`: wordLength 8/9, parity, stopBits 1/2, direction TX_RX/TX/RX, overSampling 16/8 — F103RB는 16만): 기본값은 저장하지 않음, 생성 코드·.ioc 가져오기·Pinout 카드. 내장 해석기는 8N1만(안내 후 ARM GCC 시뮬레이터). VCP 수신은 패리티 비트를 데이터에서 뺀다(8비트+패리티 = 데이터 7비트).
- SPI1 Parameter Settings(`SPI_PARAMS`: cpol, cpha, dataSize 8/16, firstBit): 생성 코드·.ioc·Pinout 카드(SPI mode 표시). 에뮬레이터 SPI는 원래 CR1의 CPOL/CPHA/DFF/LSBFIRST를 따른다. SPI 부품 모델은 모드를 확인하지 않는다.
- 시험: `tests/unit/{uart,spi}-params.test.js`, `tests/toolchain/{uart,spi}-params.test.mjs`(CI firmware 단계), `tests/e2e/uart-params.e2e.test.mjs`, `tests/unit/jlink.test.js`, c-symbols의 FSP 색인 시험, RA E2E의 F12·자동완성.

## 1.22.0 FPB-RA6E1 주변장치(SCI·GPT·AGT·ADC12·IIC)와 Clocks·Stacks 설정

[RA6E1-PLAN.md](docs/RA6E1-PLAN.md) 3·4단계. 주변장치마다 설정 검증(`ra-config.js`) → RASC 방식 인스턴스 생성(`ra-generator.js`, `hal_data`·`vector_data`·`r_*_cfg.h`) → 에뮬레이터 모델(`src/emu/ra6e1/`) → FSP 예제(`ra-examples.js`, 고정 ELF `tests/fixtures/firmware-ra6e1/`)로 이어진다.
- 핀 기능 `Peripheral`(`signal`): `RA_PERIPHERAL_PINS`(하드웨어 매뉴얼 Table 1.16을 PDF 그림으로 확인, 텍스트 추출은 GPT/ADC 열이 어긋나 쓰지 않음)와 PSEL(`raPsel`: SCI0/2/4 = 4, SCI1/3/9 = 5, GTIOC = 3 `IOPORT_PERIPHERAL_GPT1`, IIC = 7). 핀 설정 워드는 IIC만 DRIVE_MID, 나머지 DRIVE_HIGH.
- SCI UART(`sci.js`, `g_uartN`, `sciBaudSetting`: 115200 @ PCLKA 100 MHz → ABCS·BGDM, BRR 108, 0.45 %): TXI는 TDR → 시프트 전송 때, TEI는 TEND, RXI/ERI는 `UartReceiver`. `soc.usarts.SCIn`이라 UART 부품·`session.inject(text,'SCI9')`·직렬 모니터가 STM과 같은 경로로 쓴다(보드에 VCP 없음).
- GPT(`gpt.js`, `g_timerN`, `raGptCounts`: 16비트 GPT4~7은 분주 선택): 톱니파 PWM·주기, GTSTR/GTSTP/GTCLR 공유, GTCCRC/E·GTPBR 버퍼는 주기 끝 전송(CCRSWT 즉시), GTIOA/B 레벨·OADTY 0/100 %·정지 레벨, 핀은 평균 PWM 전압과 듀티/주파수. 주기 끝 이벤트는 ICU가 연결했거나 버퍼가 기다릴 때만 예약한다. 보드 LED(`render.js` `ledShade`)는 PWM 평균 전압만큼 흐리게 보인다.
- ADC12(`adc.js`, `g_adc0`, AN000~AN008·AN012·AN013, VREFH0 3.3 V): 단일 스캔은 채널당 1 µs 뒤 ADDRn 저장·ADST 해제·ADC0_SCAN_END, 연속 스캔은 읽을 때 값을 읽는다. 분해능·정렬.
- AGT(`agt.js`, `g_agtN`, `raAgtCounts`: PCLKB /1·/2·/8 또는 LOCO /1~/128): 16비트 하강 계수, TCSTF(FSP가 기다림), 언더플로 AGTn_INT.
- IIC(`iic.js`, `g_i2c_masterN`, `raIicClock`: 50 % 듀티·상승/하강 120 ns): START/TDRE(TXI) → 주소·데이터 → TEND(TEI) → STOP(ERI), 수신은 더미 읽기·ACKBT, NACKF. 장치는 STM과 같은 `session.i2cBus` 어댑터(I²C 메모리·센서 부품).
- RA Configuration 대화상자(`ra-pinout-ui.js`): Pins(위 주변장치 신호와 채널 설정, Analog 핀의 ADC0), Clocks(HOCO·PLL·분주, `RA_CLOCK_LIMITS` ICLK 200·PCLKA 100·PCLKB 50·PCLKC 50·PCLKD 100·FCLK 4~50 MHz와 비율 검증), Stacks(생성될 인스턴스 목록, 핀 없는 AGT·주기 GPT 추가·삭제). IELSR 할당은 RASC처럼 자동(`raVectors`).
- 장치 Docs: FSP 프로젝트에서는 STM32 HAL 예제를 만들지 않고 안내만 보인다(부품 선택 시 STM 핀 설정 오류가 나던 문제).
- 아직: 로직 분석기에 IIC·GPT 파형(SCI TXD는 그림), DTC/DMAC, SPI, GPT 입력 캡처.

## 1.21.0 ADC1 Continuous Conversion Mode

- `mcu-config.js`: `peripherals.ADC1.continuous`(켜면 true만 저장), `.ioc`의 `ADC1.ContinuousConvMode=ENABLE` 가져오기. `pinout-ui.js` ADC1 카드에 CubeMX 이름의 Disabled/Enabled 선택과 설명. `hal-generator.js` 두 계열 모두 `ContinuousConvMode = ENABLE/DISABLE`.
- 해석기(`hal.js`): 연속 모드·비스캔이면 `HAL_ADC_GetValue`·`PollForConversion` 때 최신 입력을 읽는다. 단일 모드에서 Start 없이 GetValue를 반복하는데 입력이 40 LSB 넘게 바뀌면 경고 한 번(`r.warn`). 에뮬레이터는 레지스터 모델(CONT)이 원래 연속 변환을 따른다(두 보드 빌드 시험으로 확인).

## 1.20.0 Renesas FPB-RA6E1 (RA6E1 · FSP · 에뮬레이터)

계획·확인 자료는 [docs/RA6E1-PLAN.md](docs/RA6E1-PLAN.md). STM 시뮬레이터의 기본 경로(1.14.0, ARM GCC 빌드 → 펌웨어 에뮬레이터)와 같은 구조로, 해석기는 없다.
- 보드·프로젝트: `boards.js` `fpb-ra6e1`(`vendor:'renesas'`, mcuFamily `R7FA6E10F`). `src/ra-config.js`(RA6E1 LQFP100 76포트, Table 1.16의 IRQ 핀, SWD 등 잠긴 핀, 보드 LED/S1/Arduino/풀업, `raDefaultMcu`, `validateRaMcu`: 모드·심볼·IRQ 채널 중복·클록 범위). 프로젝트는 `firmware.mode:'fsp'`만 허용(vendor 교차 거부), 주 소스는 내부 키 `main.c`·화면/빌드 이름 `hal_entry.c`. 보드에 STM32 보드를 두 번째 보드로 놓지 않는다(`DEVBOARD_MODELS`에 없음).
- 코드 생성 `src/ra-generator.js`: RASC가 쓰는 `ra_cfg/fsp_cfg`(bsp_cfg·family·device·pn·ofs·pin_cfg·board_cfg, r_ioport/r_icu cfg), `ra_gen`(bsp_clock_cfg HOCO 20 MHz/2×20=200 MHz, common_data, hal_data의 `g_external_irqN`, main.c, pin_data, vector_data·`BSP_ICU_VECTOR_NUM_ENTRIES`, bsp_linker_info.h), `script/fsp.ld`·memory_regions.ld(주 스택·힙은 0으로 지우는 영역 밖). 형식은 RT-Thread가 공개한 RASC 출력(FSP 5.5/6.2)을 참고했다. `raHalEntry()`는 e² studio 템플릿.
- 빌드 `desktop/ra-build.cjs` + `native-build.cjs`: 도구 키 `fsp`(감지: `STM-Simulator-Tools/FSP`, `FSP_ROOT`), `src/hal_entry.c`, FSP BSP(all·ra6e1)·CMSIS 장치 startup/system·r_ioport·사용하는 r_* 드라이버·board(ra6e1_fpb), `-mcpu=cortex-m33 -mfpu=fpv5-sp-d16 -mfloat-abi=hard`. 진단의 `src/hal_entry.c`는 `main.c`로 바꾼다. 설치 `tool-installer.cjs` `FSP`(renesas/fsp v6.6.0 커밋 6e26753의 180개 + CMSIS Core 31개, `desktop/tool-manifest-fsp.json`, `scripts/build-tool-manifest.mjs --fsp`, 파일별 3회 재시도).
- 에뮬레이터 `src/emu/ra6e1/`: `RaBus`(Code Flash 1 MB@0, SRAM 256 KB@0x2000_0000, Data Flash 8 KB@0x0800_0000, 옵션 설정 영역은 지운 값), `Ra6e1` SoC(SYSTEM: CGC·OSCSF·OPCCR·SCKSCR/SCKDIVCR/PLLCCR로 클록 계산, PORT/PFS/PWPR: Renesas 레인 배치(16비트 +0=31:16, +2=15:0), ICU: IRQCR·IELSR(IR 비트가 NVIC 라인), FCACHEIV·RTC RCR2 자동 해제, 그 밖의 주변장치 영역은 쓴 값 유지·기록). CPU: MSPLIM/PSPLIM, `branchPenalty`(STM 2, RA 1 — FSP 지연 루프 4사이클과 일치). `Machine({bus})`. `FirmwareSession`이 `isRaFamily`로 RA 경로(VCP 없음, FSP/STM ELF 교차 확인).
- 회로·화면: `pins.js` FPB 헤더(J1/J2/J5/J6, Uno R3 간격, 55×95 mm), `setActiveBoard`가 `PINS`·`GPIO_PINS`·`BOARD` 크기를 활성 보드로 바꾼다. 엔진: S1(P205→GND, 보드 풀업 없음), LED1/LED2(P408/P407, 1 kΩ), I2C 풀업 2.2 kΩ. `render.js` `fpbBoardSvg`. RA Pins 대화상자 `src/ra-pinout-ui.js`(Pinout & Configuration이 연다). 탐색기 `ra_gen · ra_cfg` 묶음(읽기 전용, 정의 이동 대상). 예제 패널은 FSP 예제(`src/ra-examples.js`)를 보인다. 시뮬레이터 엔진 선택·내장 해석기 선택지는 숨긴다.
- 테스트: `tests/unit/ra6e1.test.js`, `tests/firmware/firmware-ra6e1.test.js`(고정 ELF `tests/fixtures/firmware-ra6e1`, `scripts/emu/build-ra6e1-fixtures.mjs`), `tests/toolchain/ra-build.test.mjs`, `tests/e2e/ra6e1.e2e.test.mjs`. CI 툴체인 액션이 앱 설치기로 FSP를 받고 `FSP_ROOT`를 쓴다.
- 남은 단계(계획 3~6): SCI UART·GPT·AGT·ADC·IIC 모델과 예제, 앱 안 Clocks/Stacks 설정, FSP 정의 이동·자동완성(SDK 색인), J-Link 실물 보드.

## 1.19.0 변수 그래프 (STM Studio 방식)

- `src/variable-graph.js`: `VariableRecorder`(변수 목록 8개까지, 시뮬레이션 시간 샘플 간격, 변수마다 점·지금 값·읽기 오류, 2만 점 순환, CSV)와 `variableChart`(SVG 꺾은선·네모 표시·눈금). `src/variable-graph-ui.js`: 하단 `변수 그래프` 탭(`data-monitor="vars"`, `#vars-panel`), 전역 변수 제안(`cSymbols`), 목록은 `project.ide.plots`(검증: 문자열 8개 이하·중복 없음, 보드별 ide에도 복사).
- 두 세션 모두 `enrich(micros)`에서 `vars.record(micros, name => readVariable(name))`를 부른다. `SimulationSession.readVariable`은 `watchExpression`(감시식 파서, 캐시)으로 만든 식을 전역 범위에서 `readExpression`으로 읽고 `numericValue`로 숫자만 받는다. `FirmwareSession.readVariable`은 기존 `evaluate`(ELF 심볼 + 소스 선언 타입, 부작용 없는 `bus.peek`)의 결과를 숫자로 바꾸며, `declaredType`은 이름별로 캐시한다.
- `c-symbols.js`: `uint32_t a, b;`처럼 한 선언의 여러 이름을 각각 변수로 낸다(전에는 마지막 이름만, 타입 글자가 깨졌다). 코드 개요와 변수 제안에 반영된다.

## 1.18.3 보드 구성 초기화가 main.c도 초기화

- `resetBoardConfiguration`(board-reset.js)이 회로·MCU 설정을 보드 기본값으로 비운 뒤 `resetMainCode`를 적용해 main.c를 기본 설정의 최소 HAL 코드로 바꾼다(main.c 중단점·Docs 기록도 지움). 보조 소스 파일은 유지한다. 전에는 코드를 보존해 핀을 지운 뒤에도 옛 예제 코드(`MX_GPIO_Init`, `HAL_GPIO_TogglePin`)가 남았다. 확인창·메뉴 툴팁·로그 문구를 맞추고 `tests/e2e/board-reset.e2e.test.mjs`를 추가했다.

## 1.18.2 자동완성에 SDK 이름

- clangd가 꺼져 있을 때의 자동완성은 `code-editor.js`의 짧은 API 목록과 프로젝트 단어뿐이라 `HAL_TIM_Base_Start`, `HAL_TIM_Base_Stop_IT` 같은 함수가 나오지 않았다. `SdkIndex.names(family,tools,prefix)`(IPC `native:sdk-names`)가 정의 색인의 이름을 대소문자 구분 없이 접두어로 찾아(정렬 목록 이분 탐색, 함수 → 매크로 → enum → typedef → 변수 순, 150개) 돌려주고, 완성 제공자는 `incomplete`로 표시해 글자를 더 칠 때 다시 묻는다. 두 글자부터 찾는다.

## 1.18.1 패널 글자 복사 · 실행 때 빌드 탭으로 바꾸지 않음

- `app-keyboard.js`: 창 전체 Ctrl+C는 회로 복사였고 항상 `preventDefault`라 패널 글자를 복사할 수 없었다. 문서에 접히지 않은 글자 선택이 있으면 Ctrl+C를 브라우저에 맡긴다. 선택이 하단 패널 안에 있으면 Ctrl+A는 그 패널(탭 패널) 글자를 선택한다.
- `desktop/main.cjs`: 모든 webContents의 `context-menu`에서 선택한 글자는 복사, 입력 칸은 잘라내기·복사·붙여넣기·모두 선택 메뉴를 띄운다(회로·Monaco처럼 자체 메뉴가 있는 곳은 이벤트를 막아 뜨지 않음).
- `native-ide-ui.js` `build(override,source,{reveal})`: 실행의 ARM 빌드(`buildElf`)는 `reveal:false`라 하단 패널을 바꾸지 않는다. `app-run.js`: 해석기 코드 검사 실패 시 빌드 탭을 열지 않고 출력에 오류 내용을 남긴다(편집기 밑줄은 그대로).

## 1.18.0 System Core › SYS (Serial Wire · SysTick)

- `pinout-ui.js`: System Core 카드의 NVIC 버튼 아래 `#sys-debug`(CubeMX Debug 모드 5가지 중 Serial Wire만 선택 가능), `#sys-timebase`(SysTick, 그 MCU의 TIMx는 비활성). 설정 값은 저장하지 않는다(보드가 SWD 고정, HAL 시간 SysTick 고정: 1.16.0의 `tickPriority`가 Time base 우선순위).
- PA13/PA14가 Reset·Reserved이면 `sysSignal`로 `SYS_JTMS-SWDIO`/`SYS_JTCK-SWCLK` 타일(`.pin-tile.sys`), 핀 메뉴는 그 신호 하나와 안내만, 핀 설정은 읽기 전용 신호와 설명(동기화 대상 아님). 다른 기능 지정은 기존 `configProblems`가 막는다.
- 남은 것: TIMx Timebase(HAL_InitTick를 TIM으로 바꾸는 생성 코드와 해석기·에뮬레이터 지원), Trace Asynchronous(PB3 SWO)·JTAG 모드. F103RB의 `__HAL_AFIO_REMAP_SWJ_NOJTAG()`는 여전히 PA15/PB3/PB4를 쓸 때만 생성한다(CubeMX는 Serial Wire면 HAL_MspInit에 항상 씀).

## 1.17.1 빌드 파일 읽기 전용 보기 (Core · Startup)

- `src/build-environment.js` `buildEnvironment(project)`: ARM 빌드가 프로젝트 소스에 더하는 코드(인터럽트 핸들러·newlib 시스템 호출·힙)를 한 곳에서 만든다. `text`는 `native-build.cjs`가 `__stm_environment.c`로 쓰는 내용이고, `files`는 같은 코드를 CubeIDE 이름(`Core/Src/stm32xxxx_it.c`, `syscalls.c`, `sysmem.c`)으로 나눈 읽기 전용 보기다. 프로젝트 소스에 있는 핸들러는 빌드에서 빠지고 it.c 보기에 "프로젝트 소스에 있어 만들지 않는 핸들러" 목록으로 나온다(이전의 `native-build.cjs` 안 코드와 같은 규칙).
- 탐색기 소스 파일 아래 `<details id="build-files">`(기본 접힘): 위 세 파일과 SDK의 `system_<prefix>.c`(프로젝트에 없을 때), `Source/Templates/gcc/startup_*.s`. 누르면 읽기 전용 탭으로 열린다. 생성 파일 탭은 `inmemory://gen/...` 모델이고 경로 줄은 `STM Simulator 빌드 › Core › Src …`, 프로젝트가 바뀌면 `refreshGenerated()`로 내용이 따라간다. 정의 찾기는 프로젝트 → 빌드 파일 → SDK 순이다. SDK 색인은 startup `.s`도 열 수 있게 목록에 넣고 심볼은 읽지 않는다.
- CubeIDE의 startup은 `startup_stm32f103rbtx.s`처럼 CubeIDE가 만든 파일이지만, 이 앱의 빌드는 SDK의 `startup_stm32f103xb.s`/`startup_stm32f446xx.s`를 쓰므로 그 이름으로 보여 준다.

## 1.17.0 정의로 이동(Ctrl+클릭·F12)과 코드 개요(Outline)

- `src/c-symbols.js` `cSymbols(text)`: 주석·문자열·전처리 줄을 가린 텍스트 스캔으로 include, 매크로, typedef(struct/enum/함수 포인터), enum 상수, 전역 변수, 함수 정의·선언을 줄·열과 함께 찾는다. `extern "C" {}`는 깊이로 세지 않는다. `outlineLabel`은 CubeIDE Outline 형식(`name(params) : ret`, `var : type`), `pickDefinitions`는 정의 > 매크로 > typedef > enum > 변수 > 선언 순으로 고른다(전처리 분기는 모두 후보).
- `desktop/sdk-index.cjs` `SdkIndex`: 프로젝트 MCU의 STM32Cube SDK(개발 도구의 `cube`/`cubeF1` 경로)에서 HAL 드라이버 Inc/Src, CMSIS Device(칩 헤더·system), CMSIS Core 헤더를 처음 요청 때 색인한다(경로별 캐시). IPC `native:sdk-definition`(이름→정의 목록), `native:sdk-file`(색인된 파일만 읽기), `native:sdk-relative`(clangd 결과 경로→색인 경로).
- `code-editor.js`: 정의 제공자가 프로젝트 파일을 먼저 보고(정의·매크로·변수 등, 프로젝트의 프로토타입만 있으면 SDK 우선), 없으면 SDK를 찾는다. SDK 파일은 `inmemory://sdk/<경로>` 모델로 열고 편집기를 읽기 전용으로 바꾼다(`external`). 그동안 textarea는 프로젝트 파일 그대로이고 `sync`는 프로젝트 모델만 갱신한다. 중단점·장식·찾기 막대는 SDK 파일에서 쓰지 않는다(Ctrl+F는 Monaco 찾기). Alt+←/→는 이동 기록. clangd가 켜져 있으면 clangd의 SDK 경로 결과도 같은 탭으로 연다.
- `ide-ui.js`: 탭에 SDK 파일(기울임, ×), `#source-path`에 SDK 경로(프로젝트 경로 줄 대신), 탐색기 소스 파일 아래 `코드 개요 (Outline)`. 파일 목록은 프로젝트 파일만이다.
- SDK가 없으면 정의가 프로젝트 파일에서만 찾아지고, 출력에 "STM32CubeF1 SDK가 없어 HAL 원본을 열 수 없습니다…"가 한 번 나온다.

## 1.16.0 CubeMX식 NVIC·GPIO·핀 클릭 메뉴

- `src/nvic-config.js`: CubeMX NVIC 이름(`irqLabel`), 주변장치별 IRQ(`peripheralIrqs`), "사용 가능한 인터럽트"(`irqAvailable`), 사용 중 DMA 스트림 강제 켜짐(`dmaForced`), 그룹별 범위 검사(`nvicProblems`). MCU 설정에 선택 필드 `nvicGroup`(0~4, 4면 저장 안 함), `tickPriority`(0~15, 15면 저장 안 함), `nvic[irq].sub`(0이면 저장 안 함)를 추가했다.
- 생성 코드: 그룹이 4가 아니면 `HAL_Init()` 바로 뒤에 `HAL_NVIC_SetPriorityGrouping(NVIC_PRIORITYGROUP_n)`, SysTick 우선순위가 15가 아니면 `HAL_InitTick(n)`(CubeMX는 HAL_MspInit·TICK_INT_PRIORITY에 쓴다). `HAL_NVIC_SetPriority(irq, pre, sub)`.
- `src/gpio-config.js`: `gpioMode`(생성기·Pinout 공용), CubeMX 기본 속도(`defaultSpeed`: 출력·TIM 채널 Low, 통신 Very High, F1 High), 신호 이름(`signalName`: Reset_State, GPIO_Analog, GPIO_EXTIn). 핀 선택 필드 `speed`, `outputType`(PP/OD). Speed는 출력과 AF에만 쓴다(입력·EXTI에는 쓰지 않음). 이전 Docs 코드 제거는 `generateMain(...,{legacyGpio:true})`로 옛 규칙과 맞춘다.
- Pinout UI(`pinout-ui.js`): 핀 타일을 누르면 `#pin-menu`(CubeMX 신호 목록, ↑/↓·Esc). 함수 변경은 `choose(pin,fn)` 한 곳에서 한다. 오른쪽 열은 핀 설정 / NVIC 탭(`#pinout-tab-*`), 왼쪽 맨 위 System Core 카드의 NVIC 버튼, 주변장치 카드의 NVIC Settings(`data-card-irq`), EXTI 핀 설정의 인터럽트 줄. 핀 설정은 기능별 CubeMX 항목만 보인다.
- `serial-config.js`: UART를 켜도 NVIC를 켜지 않는다(CubeMX와 같음, 1.15.0 동작 제거). 해석기: Pinout이 Open Drain이면 `GPIO_MODE_OUTPUT_OD`를 요구한다.
- 새 EXTI 핀의 기본 에지는 CubeMX처럼 RISING. `.ioc` 가져오기는 `GPIO_Speed`, `GPIO_ModeDefaultOutputPP`(OD), `NVIC.<irq>` 서브 우선순위, `NVIC.PriorityGroup`, `NVIC.SysTick_IRQn`을 읽는다.
- 남은 것: NVIC Code generation 탭(IRQ별 핸들러 생성·HAL 핸들러 호출 선택), EXTI Event 모드, 시스템 예외(SysTick 외) 우선순위 편집.

## 1.15.0 UART 인터럽트와 IRQ 핸들러 자동 작성

- `serial-config.js` `assignSerialPin`: 꺼져 있던 UART/USART를 켜면 `nvic[id+'_IRQn']`도 켠다(우선순위 0, 기존 값 유지). CubeMX는 NVIC Settings에서 따로 켜야 하지만, 이 앱에서는 `HAL_UART_Receive_IT`가 바로 동작하도록 함께 켠다. UART가 켜진 채로 NVIC만 끄면 그대로 꺼져 있다.
- `src/irq-handlers.js` `irqHandlers(mcu)`: DMA 스트림과 켜진 NVIC 줄마다 CubeMX `stm32xxxx_it.c`의 핸들러 본문(`HAL_UART_IRQHandler(&huart2)` 등)을 만든다. GCC 빌드(`native-build.cjs`의 `__stm_environment.c`)와 `hal-generator.js`가 같이 쓴다. 생성 main.c(minimal 아님)에는 인터프리터가 실행하는 종류(UART/USART·TIM·EXTI·DMA·DCMI·SDIO)를 `/* USER CODE BEGIN USART2_IRQn 0 */`·`1` 구간과 함께 쓴다. I2C·SPI·ADC 핸들러는 GCC 빌드의 환경 파일에만 들어간다.
- `c-source-edit.js` `dropShadowedHandlers(source,others)`: Pinout 코드 생성 때 USER CODE 구간이나 다른 소스 파일(가져온 `stm32f4xx_it.c` 등)에 사용자가 쓴 핸들러가 있으면 생성 핸들러를 뺀다(1.14.2 이전처럼 USER CODE 4에 직접 쓴 `USART2_IRQHandler`가 두 번 정의되지 않음).

## 1.14.2 닫힌 실행 대상 메뉴가 계속 그려지던 문제

- `shell.css`: `.run-target-menu{display:grid}`가 닫힌 팝오버의 기본 `display:none`을 덮어써, 메뉴가 닫힌 뒤(`:popover-open` 아님)에도 화면에 그려졌다(1.12.3부터). 표시는 `.run-target-menu:popover-open{display:grid}`로만 준다. 팝오버 요소에 `display`를 줄 때는 항상 `:popover-open`에 건다.
- E2E: 닫힌 메뉴의 크기가 0인지, 앱의 모든 닫힌 `[popover]`가 `display:none`인지 확인한다. 그전 시험은 `:popover-open` 상태만 봐서 놓쳤다.

## 1.14.1 실행 대상 메뉴 더블클릭

- `native-ide-ui.js` `runToggle.onclick`: `e.detail>1`(더블클릭의 둘째 클릭)은 무시한다. 첫 클릭이 닫은 메뉴를 둘째 클릭이 다시 열어, 빠르게 두 번 누르거나 마우스가 두 번 인식되면 ▾로 닫히지 않는 것처럼 보였다. 키보드 클릭은 detail 0. E2E는 Electron `sendInputEvent`(실제 마우스와 같은 입력 경로)로 더블클릭을 보낸다.

## 1.14.0 시뮬레이터를 ARM GCC 빌드로

- `native-ide-ui.js`: 시뮬레이터 엔진 `stm32lab.simEngine`(localStorage, 기본 `gcc`, `interpreter`). `gccSimulation()` = 실행 대상 시뮬레이터 · 엔진 gcc · 데스크톱 · HAL 프로젝트 · FatFs 헤더 없음. 이때 `emulator()`가 참이 되어 빌드(`buildElf`), 실행(FirmwareSession), 다른 STM32 보드(에뮬레이터 드라이버), 디버그, 메모리 보기가 모두 펌웨어 에뮬레이터 경로를 탄다. `#sim-engine` 선택은 실행 환경(`shell.js`가 run-config로 옮김)에 있다.
- `ensureSimTools()`: 실행 전에 `install-plan`에서 ARM GCC와 보드의 Cube SDK(`cube`/`cubeF1`)만 보고, 없으면 `#sim-tools-dialog`(설치하고 실행 · 내장 해석기로 실행 · 취소). 설치는 기존 `install-tools`와 진행 표시(`renderPlan`)를 함께 쓴다. `app-run.js` `startRun`이 부른다(`cancel`이면 실행 안 함).
- E2E 하네스는 `simEngine` 기본 `interpreter`(도구 없는 CI·빠른 실행), `sim-gcc.e2e.test.mjs`가 gcc 엔진(도구 있으면 실제 빌드, 없는 PC는 `LOCALAPPDATA`를 빈 폴더로 바꿔 설치 창 확인).

## 1.13.2 시뮬레이터 sprintf·snprintf · 빌드 실패 첫 오류

- `hal-stdio.js` `stringCall`: `sprintf`/`snprintf`(형식은 `formatPrintf`, `snprintf`는 size-1자와 0을 쓰고 전체 길이 반환), `strcpy`·`strncpy`·`strcat`·`memset`·`memcpy`·`memmove`·`memcmp`. 버퍼 쓰기는 `pointerCell`이라 배열 끝을 넘으면 오류. `hal.js`가 `strlen` 다음에 부른다. 시뮬레이터는 newlib 대신 이 목록만 지원한다.
- `native-build.cjs` `run`: 실패 메시지에 첫 `error` 진단(`파일:줄: 내용`)을 붙인다. 출력 탭만 보던 "종료 코드 1"의 이유가 로그 첫 줄에 보인다.

## 1.13.1 자동 완성 목록 색 대비

- `colorscheme.js` `widgetColors(c)`: 자동 완성(`editorSuggestWidget.*`)·툴팁(`editorHoverWidget.*`)·`editorWidget.*` 색을 테마에서 대비를 계산해 정한다. Vim 구성표의 Pmenu 회색 위에 Monaco 기본 파란 일치 글자와 흐린 설명 글자가 묻혔다. 글자 7:1 이상(못 맞추는 회색 표면이면 편집기 배경 사용), 일치 글자·선택 줄 4.5:1 이상. `editorTheme`가 항상 덮어쓴다.

## 1.13.0 NUCLEO-64 회로도(MB1136 C-04) 기본 연결 반영

- `pins.js` `OPEN_BRIDGES`: 배송 상태에서 열린 솔더 브리지 뒤의 헤더 핀(CN9-1/2·CN10-35/37 = PA3/PA2, SB62/SB63 · CN7-25/27 = PC14/PC15, SB49/SB48 · CN7-29 = PH0/PD0, SB55)은 `signal:'NC'`이고 `mcu`·`bridge`를 가진다. 두 보드 모두(`boardPins`가 F103 신호를 바꾼 뒤 적용). `GPIO_PINS`는 `mcu`도 포함해 PA2/PA3(VCP) 등 MCU 핀 이름은 그대로 쓴다. `boardPin()`은 이 핀을 돌려주지 않는다(`boardPin('PA2')`·`boardPin('D0')`은 `undefined`). `bridgeNote(pin)`이 툴팁·핀 클릭 안내·다른 STM32 보드 핀 설명에 쓰인다.
- `engine.js` `onboard()`: B1(4.7 kΩ 풀업, 누르면 R29 100 Ω으로 GND), LD2(PA5→GND, 다이오드 2.1 V·510 Ω). 주 보드와 다른 STM32 보드(`<id>.PA5`) 모두.
- 예제: 외부 UART 장치는 USART1 PA9/PA10(`uart_external`, UART 케이블 4·6선, 절연 RS485, 장치 Docs의 UART 계열), USART 동기 MAX7219는 USART1 CK PA8·TX PA9. `uart`·`dma_uart_echo`·`noise_errors`는 배선 없이 VCP라 USART2 그대로. 장치 Docs 핀 배정(`device-assistance.js`)은 부품에 배선되는 핀을 헤더가 있는 핀에서만 고른다. 직렬 모니터에서 `외부 UART 장치 → USART2` 항목을 없앴다.
- 실행 대상 ▾ 메뉴(`native-ide-ui.js`)는 `popover='manual'`로 직접 연다/닫는다: ▾, 바깥 `pointerdown`, Esc, 창 `blur`·`resize`. 페이지 밖 클릭(다른 창, 창 테두리)은 요소에 닿지 않아 브라우저 light dismiss로는 닫히지 않았다. `adoptNewBoard`는 새로 연결된 NUCLEO를 종류와 관계없이 고르고(같은 종류 우선), 종류가 다르면 로그로 보드 변경을 안내한다.
- HAL 코드 다시 생성(`pinout-ui.js` `commit(true)`)은 `keepUserCode(이전 코드, 새 코드, 이전 설정의 생성 코드)`(`c-source-edit.js`): 같은 이름의 USER CODE 구간 내용을 옮기고, 새 코드에 없는 구간은 `#if 0`으로 구간 4에 보관, 이전 설정의 생성 결과와 같은(손대지 않은) 구간은 새 기본값. 생성기(`hal-generator.js`)는 `Includes`·`PV`·`0`·`4`와 콜백 본문 구간을 추가로 만든다.
- 도움말 → 업데이트 로그: `update-log-data.js`(버전·태그 날짜·사용자용 항목, 새 버전마다 맨 위에 추가), `update-log.js`(정렬·검색·5개 페이지), `update-log-ui.js`(떠 있는 창, 제목으로 이동). 단위 테스트가 package 버전이 맨 위에 있는지 확인한다.
- 실행 중 예제 선택: 시뮬레이션은 정지하고 적용(`readyForExample`, 예제 목록은 실행 중에도 사용 가능), 빌드·보드 실행·디버그 중에는 안내만. 실행 중 읽기 전용 편집기는 Monaco `readOnlyMessage`로 정지하라고 알린다(`#code` `data-read-only-message`).
- E2E는 화면을 가리지 않는다: 하네스가 `CIRCUIT_LAB_TEST_BACKGROUND=1`을 주면(테스트 프로필일 때만) `main.cjs`가 창을 숨긴 채 다크 테마로 시작하고(`backgroundThrottling:false`), 하네스가 그 창을 z-order 맨 아래로 보낸 뒤 `showInactive()`로 보인다(실제로 그려지지만 사용자의 창 뒤, 포커스 없음. CI는 보이기만 한다). 앞에 띄우려면 `E2E_SHOW=1`.
- 테스트: D13 LED 전류는 LD2와 같은 노드로 계산(`withLd2`), RC·오픈 드레인은 D12. 펌웨어 픽스처 `uart_external`(USART1, 이 PC의 GCC 15.2.1·STM32CubeF4로 빌드) 추가, HC-06·보드 간 UART 시험은 이 픽스처로.

## 1.12.3 실행 대상 메뉴 · 실물 보드 자동 선택 · Release 기본

- `native-ide-ui.js`: 제목 표시줄 실행 버튼 옆 `#run-target-toggle`(▾)과 `#run-target-menu`(popover, `menuitemradio`)가 `#native-target`의 옵션을 그대로 보여 주고 고르면 `change()`. 셸이 실행 버튼을 옮길 때 이 단추도 함께 옮긴다(`shell.js`). `adoptNewBoard`: 앞서 없던 ST-LINK 시리얼 중 프로젝트 보드와 이름이 같은 NUCLEO(또는 이름 모를 보드 하나)가 보이면 대상이 `arm`이 아니고 실행 중이 아닐 때 그 보드로 바꾸고 로그에 알린다.
- 빌드 구성 기본값 Release(`sync`, 옵션 순서). 디버그 시작(`start`)은 항상 `configuration:'Debug'`로 요청한다(main 진입 디버그가 Debug 빌드를 요구).
- 테스트: 테스트 프로필이면 `CIRCUIT_LAB_TEST_BOARDS`(JSON)가 보드 목록이 된다(`main.cjs`, 하네스 기본 `[]`). 테스트 PC에 꽂힌 NUCLEO가 E2E를 바꾸지 않는다.

## 1.12.2 보드 기록 실패 안내

- `desktop/native-ide.cjs` `openocdHint(log)`: OpenOCD 출력에서 원인을 찾아 할 일을 붙인다(`OPENOCD_HINTS`, 구체적인 것부터: `LIBUSB_ERROR_NOT_FOUND` 드라이버 없음, `ACCESS`·`BUSY` 다른 프로그램이 사용 중, 3333 포트 사용 중, 대상 전압 0, MCU 연결 실패, `open failed` ST-LINK 없음). `program`(실행 기록)과 `startServer`(디버그 시작) 두 경로 모두 메시지 첫 줄에 넣는다. 드라이버 설치는 앱이 하지 않는다.

## 1.12.1 예제 목록 한 줄 · 예제 코드 4칸 들여쓰기

- 예제 목록(`shell.js` 항목, `shell.css` `.example-item`): 이름과 분류 태그를 한 줄에 놓는다. 긴 이름은 말줄임(…)으로 줄이고 `title`에 전체 이름을 둔다.
- 예제 코드: `c-format.js` `reindentC`가 formatC의 줄별 들여쓰기만 가져와 나머지 글자는 그대로 둔다. `lecture-examples.js` `indentExampleCode`가 강의·보드 간 통신 예제의 C(STM32 main.c·소스, ESP32 스케치, 커널 모듈)에 적용한다. Python과 HAL 예제(이미 expandC로 4칸)는 그대로다.
- ESLint 10.14.0(Dependabot PR #4와 같은 변경을 직접 커밋).

## 1.12.0 정적 검사 · ESP32 실제 빌드 · 에뮬레이터 I²C/SPI · 라즈베리파이 Python · 인터넷 · 성능 · 구조 정리

- 정적 검사: `eslint.config.js`(no-undef·중복 키·도달 못 하는 코드 등 실행을 깨는 실수만), `npm run lint`, CI 단계. 처음 돌렸을 때 1.11.0 분리에서 생긴 `inspector.js`의 `...project`(정의 안 됨)를 찾았다: 속성 패널의 부품 값이 `try/catch`에 묻혀 반영되지 않던 문제(1.11.0·1.11.1)를 고쳤다.
- CI: `tests/toolchain/esp32-sketches.test.mjs`가 예제의 ESP32 스케치를 Arduino CLI 1.5.1·esp32 3.3.12(+DHT·Adafruit Unified Sensor·PubSubClient)로 빌드한다(`ARDUINO_CLI`, `CI_REQUIRE_ESP32`). 주간 워크플로는 사용자 요청으로 지웠다(Dependabot은 유지).
- 에뮬레이터 보드 간 I²C·SPI: `emu/stm32f446/i2c.js` 슬레이브(OAR1, ADDR/TRA, RxNE와 `held`, TxE를 기다리는 마스터 읽기(`readByte` 재시도, 최대 1초), STOPF는 프로그램이 다 읽은 뒤, AF), `spi.js` `slaveExchange`(소프트웨어 NSS). `FirmwareSession.peerI2c/peerSpi`가 `boardPeers`(`stm32-boards.js` `linkFirmwareBoards`)에서 같은 넷의 슬레이브를 찾는다. `tests/toolchain/board-links.test.mjs`가 WIRE-01·02를 실제 ST HAL로 빌드해 두 보드를 함께 돌린다.
- 라즈베리파이 `src/rpi-python.js`: 들여쓰기 토크나이저·파서·제너레이터 실행기(`PythonProgram`, 문장당 2 µs, `{wait}`/`{input}`/`{pause}`), `PythonDriver`(gpiozero LED·PWMLED·Button·LEDBoard, RPi.GPIO, 버튼 콜백은 `observe`의 에지에서, 1 ms 창에서 4번 넘게 바뀐 핀은 평균 듀티의 PWM). `fixed-run.js`는 코드가 있는 main.py면 Python, 커널 모듈(C)은 시나리오. 편집기에서 main.py 편집 가능.
- 인터넷(`wireless.js`): `INTERNET` 브로커(MQTT 3.1.1)·웹 서버(HTTP/1.1) `Host`, `resolve`·`AT+CIPDOMAIN`, 직렬 모니터 `outside:broker`·`outside:web`. ESP32 `HTTPClient`·`PubSubClient`(`esp32-sketch.js` `httpCall`·`mqttCall`). 예제 WF-03.
- 성능: `engine.js`가 연결 구조(UnionFind)를 프로젝트 객체마다 구조 키(배선·장착·스위치·눌림)로 재사용한다(물리 모델은 매번 새로). 보드 4개 3초 실행 1656 ms → 208 ms.
- 구조: `src/common.js`(`$`·`esc`·`clamp`, 18개 파일의 사본 대체). app.js는 시작 연결만(28 KB) 남기고 기능별 모듈 `app-core`·`app-view`·`app-canvas`·`app-circuit`·`app-editor`·`app-examples`·`app-files`·`app-run`·`app-keyboard`로 나눴다. 상태는 `app-state.js`의 `state` 객체 하나(이전의 모듈 `let` 43개), 긴 인라인 이벤트 처리는 `onSvgPointerdown` 같은 이름 있는 함수. 나눌 때 ESLint의 espree·eslint-scope로 참조를 찾아 옮겼다.
- 저장소: MIT `LICENSE`(배포 묶음에도 포함), `package.json` license·author. `redesign` 브랜치 삭제는 권한 확인에서 막혀 남아 있다. GitHub 저장소 설명은 웹에서 바꿔야 한다.

## 1.11.1 커밋 작성자 정정 뒤 다시 게시

- 저장소 이력 전체(커밋 451개, 태그 78개, `redesign`)의 작성자·커미터를 `moonsyu <anstn0104@naver.com>`으로 바꾸고 `Co-Authored-By: Claude`·`Claude-Session` 줄을 지웠다(`docs/GIT-IDENTITY.md`, 대응표 `docs/commit-identity-map-2026-11-03.json`). 기능 변경은 없다.
- `scripts/verify-release.ps1`: Release의 BUILD-INFO 커밋과 태그 커밋이 다르면 두 커밋의 트리를 비교해 같을 때만 통과한다(작성자 정정으로 SHA만 바뀐 기존 Release). 빌드 출처 확인은 BUILD-INFO 커밋의 CI 실행으로 한다.
- 1.11.0 이전 Release 파일의 BUILD-INFO에는 정정 전 SHA가 남는다. 1.11.1부터는 정정된 이력의 커밋이다.
- 커밋 규칙: 작성자는 이 PC 기본값(naver), 메시지에 다른 작성자 줄을 넣지 않는다(AGENTS.md).

## 1.11.0 보드 간 유선 통신 · 무선 확장 · 업데이트 점검 반영

- 보드 간 I²C·SPI(인터프리터): `hal.js`의 `armSlave`·`finishSlave`와 `i2cSlaveInfo/Receive/Request`·`spiSlaveInfo/Exchange`. 슬레이브 함수(`HAL_I2C_Slave_*`, `SPI_MODE_SLAVE`의 `HAL_SPI_*`, 각 `_IT`와 완료 콜백). I²C 주소는 `Init.OwnAddress1`(HAL_I2C_Init 때 `i2cOwn`). 호출 사이에 온 바이트는 `slave.i2cHeld`/`spiHeld`에 두었다가 다음 호출이 받는다(첫 호출 전 I²C는 NACK). `stm32-boards.js` `connectStm32Drivers`의 `port(viewer,board)`가 각 보드의 `buses.boards`에 다른 보드를 그 시점의 이름(`<viewer id>.PB8`)으로 넣고, `buses.js` `i2cTarget`·`spiRespond`가 넷이 같은 슬레이브를 찾는다. 예제 WIRE-01(I²C, 4.7 kΩ 풀업)·WIRE-02(SPI)는 `wireless-examples.js` `wiredProgram`.
- 에뮬레이터 보드 간 UART: `stm32-boards.js` `linkFirmwareUarts` → `FirmwareSession.linkPeerUart`(보내는 쪽 핀을 받는 USART 설정으로 디코딩) → `peerFrame`(받는 쪽 선 `peer:<보드>:<USART>`, `lineSources`가 RX 핀으로 연결).
- 직렬 입력: `SketchDriver.receive`(`Serial.available/read`), `Stm32Driver.receive`(그 보드 세션의 USART2 `inject`). 로직 분석기 `#la-board`(드라이버 세션의 `signals`). 폴더 프로젝트는 `desktop/workspace.cjs` `boardSources`가 `board-<id>-main.c`·`board-<id>-sketch.ino` 등을 쓰고 읽는다(없으면 `.stm32lab` 값 유지).
- 무선(`wireless.js`): 모듈 속성 `airLoss`(%)와 `hub.air`(고정 시드 xorshift, 블루투스·TCP는 7회까지 재전송 지연, UDP는 손실), ESP-01 `AT+CIPMODE=1` 패스스루(`through`·20 ms 조용하면 전송·`+++`로 끝), 회로 밖 상대 `hub.router`(`STM-Router`/`stm32-router`, 192.168.1.x)·`hub.pc`(192.168.1.100:8080)·`hub.phone`, 직렬 모니터 대상 `outside:pc`·`outside:phone:<모듈 id>`(`outsideInput`/`outsideOutput`). ESP32 스케치의 `BluetoothSerial`·`WiFi`·`WiFiServer`·`WiFiClient`는 `Esp32Bluetooth`·`Esp32Wifi`(허브의 `radios`)로 같은 공중에 들어간다. 예제 WF-02·BT-03.
- 앱 구조: 속성 패널을 `src/inspector.js` `setupInspector(app)`로 분리(app.js 110 KB → 94 KB). 앱 상태는 getter, 동작은 함수로 넘긴다. 나머지(캔버스 포인터 처리·실행 시작·편집기 동기화)는 상태 변수를 직접 바꿔 그대로 두었다.
- 정리: 배선된 STM32 핀 우클릭(`app.js` 첫 `contextmenu`, `elementsFromPoint`), 문서 수치, 생성 스크립트 3개가 다시 맞음(`device-visual-references.json`이 원본, `tests/unit/device-catalog-source.test.js`), `.github/workflows/weekly-check.yml`(주간 `npm audit`·전체 예제 ST HAL 빌드)·`.github/dependabot.yml`, 권한 없는 PC의 심볼릭 링크 검사 생략, Electron 45.2.1·electron-builder 26.18.0·Playwright 1.64.1.

## 1.10.0 블루투스·Wi-Fi 모듈 · 보드 간 통신 예제

- 부품 3종 `hc05-bluetooth-6`, `hc06-bluetooth-4`, `esp01-wifi-8`(family `bluetooth`/`wifi`, 모델 타입 `wireless`). 단자 이름·크기·전압·AT 명령은 HC 매뉴얼, HC-05 수입사 데이터시트, Ai-Thinker ESP-01 데이터시트, Espressif ESP8266 AT 문서 기준(`docs/device-visual-references.json`의 출처). 사진은 Figma `generate_image`(파일 `R1mFMptxf9KRlARPYceERP`)로 만들어 배경 제거·WebP 512px로 `part-images.js`에 넣었고, 구멍·LED 위치는 사진에서 재서 `part-art.js` `PADS`·`statusLed`에 뒀다.
- `wireless.js`: 모듈(`Bluetooth`, `Wifi`)과 한 실행에 하나인 `WirelessHub`. 모델 단자는 p1 VCC, p2 GND, p3 TXD, p4 RXD, p5 EN/CH_PD, p6 STATE/RST(`catalog-model.js` `CUSTOM_MODELS`). 허브의 `primary`(주 보드 세션)가 회로를 풀 때마다 `advance`로 전원·EN·페어링·타이머를 처리한다. 다른 보드는 포트로 합류한다(`connectStm32Drivers` → `joinWireless`).
- 들어오는 쪽: 인터프리터 `buses.js` `Serial1.write`(HAL UART 포함) → `hub.transmit`, 에뮬레이터 `firmware-session.js` `listeners`의 `UartReceiver`, ESP32 `esp32-sketch.js` `serial2Call`. 나가는 쪽: `hub.emit` → 각 세션의 `wirelessRx`(인터프리터는 UART 큐, 에뮬레이터는 `uart:<id>` 선로, ESP32는 Serial2 큐). 넷과 baud가 맞아야 전달된다.
- STATE는 `catalog-electrical.js`에서 `p.linked`로 구동한다. 상태 문구와 LED는 `result.parts[id].status/led`.
- 인터프리터에 `strcmp`·`strncmp` 추가(`runtime.js`), 라이브러리 이름 `Serial2` 추가.
- 예제: `wireless-examples.js`. 한 보드 예제는 `catalog-protocol-examples.js`에서 부르고, 보드 간 예제 3개(`BT-01`, `BT-02`, `WF-01`)는 `LECTURE_EXAMPLES` 뒤에 붙는다. `how`가 있으면 `보드 간 통신`으로 표시한다. 각 보드 코드는 `tests/toolchain/arm-examples.test.mjs`에서 실제 HAL로 빌드한다.
- `device-catalog-data.js`는 3종만 추가했다. 생성 스크립트 불일치는 1.11.0에서 고쳤다(`npm run build:catalog`).

## 1.9.2 배선이 연결된 핀의 GPIO 툴팁 · GPIO19 설명

- `app.js` 캔버스 `pointermove`: 배선·배선 끝이 핀이나 구멍을 덮어도 `elementsFromPoint`로 그 아래 `[data-endpoint]`를 찾아 툴팁과 같은 넷 표시를 한다(클릭과 같은 방식). 전에는 `e.target`만 봐서 배선이 연결된 핀에는 정지 중 툴팁이 없고, 실행 중에는 `점퍼선` 전압만 나왔다. 이제 핀이 없는 배선 구간만 `점퍼선` 툴팁을 쓴다.
- `devboards.js` `RPI_FUNCTIONS`: GPIO19 설명을 `PCM FS · PWM0`으로(`pinctrl-rp1.c` 기준). GPIO13의 `PWM1`은 공식 문서 표기와 같아 유지. 40핀 배열은 공식 그림·pinout.xyz와 불일치 0개.
- 같은 원인이던 `app.js` 첫 `contextmenu`(STM32 핀 우클릭 → 핀 설정)는 1.11.0에서 고쳤다.
- `package.json` `overrides`: 권고 GHSA-g3hv-75wg-m249·GHSA-3g3m-2fjr-6pw4 때문에 `minimatch` 11.0.3, `@electron/asar` 4.3.1(그 아래 `glob` 14.0.3), `@electron/universal` 3.0.6으로 고정. 모두 빌드 도구이고 앱에는 포함되지 않는다. `electron-builder`가 이 버전들을 직접 쓰게 되면 뺀다.

## 1.9.1 ESP32 BOOT 버튼 업로드 확인 · 다운로드 모드 재부팅 안내

- 실물 확인(2026-10-29, ESP32 DevKit WROOM-32, COM4): BOOT 버튼을 누른 채 `runSketch` → esptool 연결(ESP32-D0WD-V3) → 쓰기·해시 검증 → RTS 리셋 → 직렬 모니터. 리셋 순간에도 BOOT가 눌려 있어 보드가 `boot:0x3 … waiting for download`로 다시 다운로드 대기에 들어갔고, BOOT를 뗀 뒤 리셋하자 `boot:0x13`으로 부팅해 `LED ON`/`LED OFF`를 0.5초마다 출력했다.
- `esp32-build.cjs` `monitorHint`: 직렬 출력에 `waiting for download`가 오면 BOOT를 떼고 EN(RST)을 누르라는 안내. `native-ide.cjs` `runSketch`의 모니터가 마지막 200자를 보고 한 번만 보낸다. 업로드 전 안내에 "Writing"이 나오면 손을 떼라는 문구 추가.

## 1.9.0 ESP32 실물 빌드·업로드

- `desktop/esp32-build.cjs`(새 파일): Arduino CLI 찾기(`%LOCALAPPDATA%\Programs\Arduino IDE\resources\app\lib\backend\resources\arduino-cli.exe`, Program Files, PATH), ESP32 포트 목록(`Get-PnpDevice -Class Ports`, VID 10C4·1A86·0403·303A → `{port,name}`), `compileSketch`(코드 해시 폴더 `esp32-builds/<hash>/sketch/sketch.ino` → `--output-dir build`, `sketch.ino.bin`이 있으면 재사용), `uploadArgs`/`monitorArgs`(COM 포트만 허용), `sketchBaud`(`Serial.begin` 값, 없으면 115200), 실패 안내 `compileHint`(빠진 헤더 → 라이브러리 이름, esp32 코어 없음)·`uploadHint`(Wrong boot mode·Failed to connect·No serial data → BOOT 버튼, 포트 사용 중, 포트 없음). `~/.arduinoIDE/arduino-cli.yaml`이 있으면 `--config-file`로 넘겨 Arduino IDE와 같은 코어·라이브러리를 쓴다. FQBN은 두 ESP32 모델 모두 `esp32:esp32:esp32`.
- `native-build.cjs`: 도구 키 `arduinoCli`(자동 검색, 검사는 `arduino-cli version`). `native-ide.cjs`: `esp32Part`(회로의 ESP32 보드만), `buildSketch`(빌드 상태·출력·문제 이벤트는 GCC와 같은 형식, `result.target='esp32'`), `runSketch`(빌드 → 업로드(`track`으로 실행 정지 가능, `stops` 카운터로 중지와 실패 구분) → `arduino-cli monitor`를 `runProcess`로 열어 두고 `input`으로 보드에 보냄). IPC `esp32-ports`·`esp32-build`·`esp32-run`.
- `native-ide-ui.js`: 실행 대상에 `ESP32 (COMn)`(값 `esp32`, `data-port`, 연결 안 되면 `ESP32 보드 (연결 안 됨)`), 고른 포트는 `stm32lab.debugConnection.esp32Port`. ESP32 대상은 빌드 구성·레지스터 창·펌웨어 도구를 숨기고, 디버그 명령은 안내만 한다. clangd는 `arm`/`host` 대상만(`gcc()`). 문제 목록의 `sketch.ino`는 그 보드 파일(`board/<id>/sketch.ino`)로 바꾼다. `project.js`가 `ide.native.target` `esp32`를 받는다.
- 실물 확인(2026-10-28, ESP32 DevKit WROOM-32, CP210x COM4): 앱에서 COM4 대상 표시, FW-08 스케치 빌드 성공, 업로드는 이 보드가 자동 리셋으로 다운로드 모드에 들어가지 않아 BOOT 안내와 함께 실패(esptool 사용자 리셋 순서 2가지도 같음). 예제 ESP32 스케치 빌드: FW-08·FW-09·새 보드 템플릿 성공, IOT-01은 DHT sensor library가 없어 안내대로 실패. 직렬 모니터(`arduino-cli monitor`)는 같은 보드에서 부팅 출력 수신 확인.

## 1.8.1 실물 보드 확인 · 디버그 시작 상태 · 빌드 경고

- 실물 보드 확인(2026-10-28, NUCLEO-F103RB·NUCLEO-F446RE 두 대 연결): Node에서 `NativeIde`로 빌드 → OpenOCD 기록·검증 → ST-LINK 가상 COM에서 USART2 인사·에코 확인, `runOnBoards`로 두 보드 차례 기록(보드별 ST-LINK 자동 배정, 각자 실행), GDB 디버그(main 진입·중단점·`evaluate`·한 줄 실행·계속·일시정지), 앱 화면에서 실행 대상 실물 보드 → Ctrl+F5. 확인 스크립트는 저장소에 넣지 않았다(실물 보드 필요).
- `gdb-mi.cjs`: 시작 중(`state==='starting'`) OpenOCD가 보드를 멈춘 채 연결할 때 오는 이유 없는 `*stopped`(frame `??`)는 알리지 않는다. 전에는 디버그 시작 직후 "일시정지 ??"가 잠깐 보였다.
- `native-build.cjs`: `__stm_environment.c`에 newlib 시스템 함수 약한 정의(`_read`→`__io_getchar`, `_close`, `_fstat`, `_isatty`, `_lseek`, `_getpid`, `_kill`). nosys 스텁의 "not implemented" 링커 경고 7줄이 모든 ARM 빌드에 찍혔다.
- 이 PC 도구로 `tests/toolchain/arm-examples.test.mjs`(HAL 예제 전체 실제 빌드 + 에뮬레이터)를 돌리는 법: `ARM_GCC`=STM32CubeIDE의 `arm-none-eabi-gcc.exe`, `STM32CUBE_F4_ROOT`/`STM32CUBE_F1_ROOT`=`%LOCALAPPDATA%\STM-Simulator-Tools\STM32CubeF4`/`F1`. 같은 변수로 E2E 에뮬레이터 검사 2개도 건너뛰지 않는다.
- ESP32: 앱에는 실물 빌드·업로드가 없다(스케치는 해석 실행). 이 PC에는 Arduino IDE 2의 `arduino-cli`(1.5.1)와 esp32 코어 3.3.2가 있어 `arduino-cli compile --fqbn esp32:esp32:esp32`는 된다. 연결된 WROOM 보드(COM4, CP210x)는 자동 리셋 후 다운로드 모드에 들어가지 않아(`Wrong boot mode detected (0x13)`) 업로드할 때 BOOT 버튼을 눌러야 한다.

## 1.8.0 강의 예제 정리 · 강의 과제 · PWM LED 밝기 · 예제 분류

- PWM LED 밝기: PWM 출력은 GPIO 상태에 `pwm: {duty, frequency}`를 달고 `value`는 평균 전압이다(에뮬레이터 `timer.js`가 쓰던 형식을 `runtime.js` `analogWrite`·`output(pin,value,pwm)`, ESP32 `ledcWrite`, 고정 실행 `ctx.pwm`도 쓴다). `engine.js` `solveCircuit`은 평균 전압으로 한 번 풀고(모터·RC·ADC용), 회로에 LED가 있고 듀티가 0~1 사이인 PWM 핀이 있으면 핀마다 HIGH·LOW로 두 번 더 풀어 LED(단색·RGB 채널·7세그먼트) 전류를 `lo + duty × (hi − lo)`로 바꾼다(`solveOnce`가 기존 본문, `transient.pwmPhase`로 재귀 방지). 결과에 `hasLed`, LED 읽기에 `led: true`. 표시: `rgb-color.js` `ledLevel(read)`(0.12~1, √(I/6 mA))·`mixColor`, `catalog-view.js`·`catalog-render.js`·`render.js`가 렌즈 색과 빛 번짐을 밝기에 맞춘다.
- `lecture-examples.js`: 예제마다 `kind`('실습'/'과제')·`boards`(['rpi'] / ['esp32'] / ['stm32','esp32']), `EXAMPLE_BOARDS`. 이름은 무엇을 하는지만(코드 RPI-02·라즈베리파이5·GPIO 목록 없음), 코드·교재 쪽수는 검색어와 안내 줄에만. 강의 과제 8개: 라즈베리파이와AI Day1 도전 1~6, 리눅스커널프로그래밍 Day3 도전 2·3(회로 있는 것만; 답안 코드는 앱 자체 작성).
- 배선: 라즈베리파이는 90° 돌려 빵판 왼쪽(`rpiProject`), 핀 2k−1·2k = 빵판 k+1번 줄(`rpiRow`). `rpiWire`는 핀 옆 반 줄 틈(홀수 핀 아래, 짝수 핀 위)으로 곧게, 필요하면 `turnX`에서 다른 줄 틈으로. `jumper`(반 줄 틈으로 레일까지), `railAt`(400홀 레일 구멍: 6줄마다 빈 자리), `switchRows`(스위치·GND·10 kΩ 풀업), `groundBridge`(− 레일을 30번 줄 아래로). ESP32는 9~27번 줄(USB 쪽 29·30번 줄 비움), LED는 30번 줄. FW-09 I²C 선은 빵판 위로 돌아 오른쪽에서 ESP32 핀으로(핀 순서 때문에 교차 1곳). IOT-01은 830홀 22~40열, 레일 구멍이 없는 열을 피하고 바깥 레일은 `outer`로 안쪽 레일 구멍 사이를 지난다(교차 4곳, 모듈 몸체가 다른 부품을 가리지 않게 배치). `pos`는 `endpointInfo`(보드 핀 포함).
- 고정 실행 입력: 시나리오 `input: true`, `start`가 `{line(ctx,text)}`를 돌려주면 `FixedRunDriver.receive(text)`가 줄마다 `> 줄`을 출력하고 넘긴다(`acceptsInput`). `monitor.js`: 직렬 모니터 대상이 `board:<id>`이고 그 드라이버가 입력을 받으면 전송 단추를 켜고 `receive`로 보낸다(`boardDriver`).
- 예제 목록: `app.js` `filterExamples`가 `<select id="hal-example">`에 보드별 `<optgroup>`(Raspberry Pi · STM32 · ESP32, 여러 보드 예제는 묶음마다)을 만들고, `shell.js`가 묶음 제목과 항목을 그린다. 보드 단추 `[data-example-board]`(전체·rpi·stm32·esp32, `localStorage` `stm-simulator.example-board`). 활동 바·안내의 "HAL 예제"는 "예제"로.

## 1.7.0 STM32 보드 여러 개

- `devboards.js`: 보드 카탈로그의 두 NUCLEO를 `devboard` 모델(`nucleo-f446re`·`nucleo-f103rb`, kind `stm32`)로 추가. 핀은 `boardPins`를 보드 가운데 기준으로(첫 사용 때 계산, pins.js와 순환 import), 키 `CN7:1`, GPIO·NRST·BOOT0 등은 `signal:<id>.<신호>`, 공급 핀(`STM32_COMMON`: 3V3·5V·GND·VDD·AVDD·IOREF·U5V)은 주 보드와 같은 넷, AGND→GND, NC는 넷 없음. 렌더는 `render.js` `boardSvg(boardId,{prefix})`(버튼 `<id>.USER`/`<id>.RESET`, LD2 `.stm32-led`).
- `stm32-boards.js`: 다른 STM32 보드는 프로젝트 하나의 소프트웨어(`code`·`mcu`·`firmware`·`ide` 중단점/감시식·`deviceDocs`·`stlink`)를 부품에 저장. `swapStm32(project,id)`가 그 보드와 주 보드(surfaces.board)의 소프트웨어·이름·ST-LINK·자리(중심↔원점, 크기 배율)를 맞바꾸고 끝점 `board:` ↔ `devboard:<id>:`를 바꿔 적음(배선·부품 장착·catalogTies). 편집 = 주 보드로 바꾸기라 Pinout·HAL 생성·빌드·디버그·실물 기록 코드는 그대로 쓴다. `stm32View`(복사본에 swap)가 각 보드의 빌드·실행 기준, `viewMapper(id)`가 두 시점의 이름을 바꾸는 자기역함수(`signal:PA5`↔`signal:<id>.PA5`, `drive:` 동일, 공급 넷은 그대로). `promoteStm32`: 주 보드 삭제 시 다음 보드가 주 보드.
- 실행: `Stm32Driver`는 보드 시점의 `SimulationSession` 또는 `FirmwareSession`(ELF)을 회로 드라이버로 돌린다. 세션의 `circuit`을 `ViewCircuit`으로 바꿔 공유 회로를 이름만 바꿔 보게 하고, 시간 단계·출력 변화마다 주 세션의 `circuit.hold`로 모든 보드의 현재 출력을 넣어 다시 푼다(`fresh`, 자기 GPIO가 같으면 재사용). 부품 소유(`ownedParts`): 보드 핀에서 공급 넷을 빼고 신호 넷·부품을 따라 닿는 부품 중 다른 STM32 핀에서 닿지 않는 것 — 그 부품의 장치 상태(OLED·모터 등)는 `decorate`가 그 보드 세션 값으로 덮는다(`SimulationSession`/`FirmwareSession.enrich` 끝). `connectStm32Drivers(session)`: 드라이버에 주 세션 연결, 보드 간 UART(`BusDevices` `peers` 훅, `hal.uart`가 USART 버스에 전달; 같은 넷의 활성 RX·같은 baud에 바이트 전달, 에뮬레이터는 제외). `reset()`은 그 보드 세션만 새로 만든다.
- `engine.js`: STM32 보드 USER 버튼(`<id>.PC13` 4.7 kΩ 풀업, `pressed['<id>.USER']`). `fixed-run.js` `createBoardDrivers`는 STM32 보드 제외.
- `project.js`: STM32 보드 부품은 미니 프로젝트로 `validateProject`(코드·mcu·firmware·ide·deviceDocs), 회전 0, ST-LINK 시리얼, STM32 보드 3개(주 보드 포함 4개) 제한. `surfaces.board.name`·`stlink` 추가.
- `app.js`: 보드 추가(빈 HAL 프로젝트), 속성(이름·ST-LINK·**이 보드 편집**), 편집기 파일 목록 `stm32:<id>`, 주 보드 제목 `STM32-n · 편집 중`, 실행 보드 선택, 보드 RESET/USER, 에뮬레이터 보드별 ELF(`ensureBoardFirmware`, `ide.buildElf(text)`), IDE 훅 `stm32Runs`(보드별 프로젝트 JSON·시리얼). `circuit-edit.js` 붙여넣기 이름·개수.
- 실물: `native-ide.cjs` `assignStlinks`(지정 시리얼 확인·종류 일치·미확인 1개, 중복 금지)와 `runOnBoards`(시리얼 먼저 정한 뒤 보드마다 `compile` → `program`), IPC `native:run-boards`. 실물 실행 대상에서 STM32가 2개 이상이면 `native-ide-ui.js`가 이 경로로 실행. GDB 디버그는 편집 중인 보드만.

## 1.6.0 ESP32 스케치 실행

- `esp32-sketch.js` `SketchDriver`: ESP32 보드의 `sketch.ino`를 기존 C 해석기(`Runtime`)로 실행하는 회로 드라이버. 핀 번호 → `GPIO<n>`(`api.pin`, GPIO6~11·없는 핀은 오류), `analogRead` 12비트, `ledcAttach`/`ledcWrite`(2.x `ledcSetup`/`ledcAttachPin`), `Serial.printf`(`formatPrintf`), DHT(`DHT dht(pin,DHT11)`: 배선·전원이 맞는 DHT11/22 모듈 값, 아니면 NaN), `Wire` 슬레이브(`i2cSlave`/`i2cReceive`/`i2cRequest` → `onReceive`/`onRequest` 콜백). 첫 회로 해석 뒤 시작.
- `parser.js` `compile(code,{esp32:true})`: DHT 헤더·`DHT` 생성자 선언. `runtime.js`: `api.pin`, `api.constructs`. `hal-stdio.js`: `%f`의 NaN/Inf는 nan/inf.
- `fixed-run.js` `createBoardDrivers`: ESP32는 `SketchDriver`, 라즈베리파이는 시나리오/대기. 강의 ESP32 예제 3개는 시나리오 대신 스케치 실행(FW-09 STM32 코드는 `HAL_Delay(100)` 뒤 전송).
- 편집기: ESP32 스케치는 편집 가능(라즈베리파이 코드만 읽기 전용), 컴파일 오류는 실행 시작 때 `ESP32-1 · sketch.ino: n행` 형식.

## 1.5.0 ESP32·라즈베리파이 보드 · 고정 실행 · 강의 실습 예제

- `devboards.js`: 부품 종류 `devboard`(모델 `esp32-nodemcu-32s`, `esp32-devkit-wroom32`, `rpi5`). 핀 끝점 `devboard:<id>:<key>`(ESP32 `L1~L19`/`R1~R19`, 라즈베리파이 `P1~P40`), GPIO 넷 `signal:<id>.<GPIO>`, 3V3/5V/GND는 공통 넷. 핀 설명(`notes`), 보드 그림(`devboardSvg`), 내장 LED 갱신, 보드 코드 편집기 키 `board/<id>/<file>`.
- `engine.js`: 토폴로지에 보드 핀, `<id>.<GPIO>` 키의 GPIO 구동, 라즈베리파이 GPIO2/3 1.8 kΩ 풀업. `CircuitSimulation.drivers`: 다른 보드 프로그램이 회로 시간에 맞춰 GPIO를 더하고 결과를 읽음(두 세션 공통).
- ESP32는 `components.js` `rawTerminals`가 헤더 핀을 장착 단자로 내줘 `findMount`/`applyMount`로 빵판에 꽂힘(`attachments`). 라즈베리파이는 단자 없음(배선만). `terminalKeys`는 보드에서 빈 배열(part 끝점 없음).
- `fixed-run.js`: `defineScenario`, `FixedRunDriver`(타이머 `every`/`after`, `output`/`pwm`/`input`, 입력 변화 처리, `partVoltage`/`wiredTo`, I²C 슬레이브 `i2cSlave`/`onI2cReceive`/`onI2cRequest`, 출력 버퍼), `IdleDriver`, `createBoardDrivers(project,{scope})`. `buses.js` `i2cTarget`이 같은 SDA/SCL 넷의 보드 슬레이브를 찾음(`session.buses.boards`).
- `lecture-examples.js`: 강의 회로도 10개(RPI-01~05, KER-01~02, FW-08, IOT-01, FW-09)와 시나리오. 예제 목록 값 `lecture:<id>`, `applyLectureExample`. 보드 코드는 앱 자체 예시(강의 코드는 저작권 표시가 있어 넣지 않음).
- `app.js`: 보드 추가(보드 보기), 이동·90° 회전·삭제·복사, 속성·Docs, 편집기 탭(읽기 전용), 실행 보드 선택(`run-scope`), STM32 보드 없는 회로는 빈 스케치로 다른 보드만 실행, 직렬 모니터 `board:<id>`.
- 저장 형식 version 2 그대로, `devboard` 부품 추가(이전 버전에서는 열리지 않음).

## 1.4.2 나사 단자·커넥터는 직접 배선

- `catalog-defs.js` `WIRED_CONTACTS`/`isWiredContact`: 빵판에 꽂을 수 없는 단자(나사 단자, JST 커넥터, 모터 소켓, DC 모터·배터리 홀더). 이 핀은 사진의 단자 위치 그대로(격자에 맞추지 않음). `components.js` `wiredKeys`/`pluggedKeys`.
- `placement.js` `findMount`: 직접 배선 단자는 구멍을 찾지 않고, 그런 단자만 있는 모듈은 장착하지 않음. 단자 클릭으로 배선(기존 part-pin 끝점).
- `example-breadboard.js`: 예제 전체 배치에서 직접 배선 모듈은 `takeOffBoard`로 빼고 계획한 뒤 `wireOffBoard`가 빵판 옆(오른쪽 또는 아래, 연결 끝에 가까운 쪽)에 두고 각 단자를 그 넷의 빈 구멍·빈 보드 핀에 배선(필요하면 빈 줄을 허브로, 모듈끼리는 단자–단자). 헤더 핀도 있는 모듈의 단자는 `wireDirectContacts`가 같은 줄의 빈 구멍으로 배선. 그 뒤 전체 배선을 다시 경로 계산(`rerouteExampleWires`, 직접 배선 모듈은 장애물에서 제외).
- 예제 배선 검사: 직접 배선 단자는 '빵판에 꽂힘' 검사에서 제외, 교차 허용치·전체 길이 기준(.64) 조정.

## 1.4.1 모듈 핀을 사진의 단자 자리로

- `catalog-defs.js` `ON_CONTACT_PINS`: 사진에 단자가 보이는 18종의 핀 좌표(보드 아래, 단자 자리의 2.54 mm 격자). 스크래치 스크립트로 사진 u/v(`part-art.js` `PADS`)에서 계산해 넣은 값이며, 헤더·단자대는 묶음의 간격을 유지하고 사진에 없는 단자는 보드 바로 아래 한 줄. `model-geometry.js`: 이 모듈들은 몸체를 핀 쪽으로 옮기지 않고 가운데에 둠(`ON_CONTACTS`). 다리는 사진의 단자(PADS)에서 격자 핀까지 짧게 그린다.
- 남은 것: HAT의 2열 헤더는 같은 빵판 줄에 놓일 수 없어 예제에서 다리가 꺾여 꽂힌다(일반 배치). UART 케이블 두 종은 케이블 표시가 따로 있어 제외.

## 1.4.0 부품 설명 · 중복 부품 정리 · 실물 부품 예제 · 사진 단자에 맞춘 핀

- 설명: `part-datasheets.js` L298N 세 종의 이름·모델(모듈 / Multiwatt15 / PowerSO20), DS18B20 두 종, Grove SHT31, WS2812 모듈 구분. `device-catalog-data.js`의 "앱은 …" 식 옛 설명(간이 모델 기준) 20곳을 실물 부품 기준으로 고침.
- 목록: `part-library.js` `MERGED_PARTS`(간이 부품 → 핀 구성이 같은 실물 부품, 27종)는 `PART_LIBRARY`에서 빠지고 검색어는 실물 카드로 합쳐짐. `ALL_PARTS`는 문서·저장 회로용 전체. 핀이 적은 간이 7종은 `hint`에 실물 핀 수.
- 예제: `catalog-examples.js` `physicalExample`(간이 부품 → `becomePhysical`, motor/stepper → `splitPhysical`), `halExampleFor`가 적용. Docs는 선택한 부품 종류는 그대로 둔다(`keep`). `model-geometry.js` `LEGACY_PHYSICAL`은 `catalog-defs.js`로 이동, `physicalTypeOf`.
- 핀: `part-art.js` `PADS`(사진에서 잰 단자 위치 u/v) — `artPadPosition`이 다리 시작점으로 씀, 한 줄이 몸체보다 넓으면(1.27 mm IC) 가장자리에 고르게 펼침. `catalog-defs.js` L298N·릴레이·매트릭스·ULN2003·HAT·RS485·MAX98357A·CAN·URM09 I²C·Grove/옆 커넥터 모듈·PEC11 핀 재배치(단자 순서대로, 다리가 엇갈리지 않게). 간이 부품은 한 줄 핀이면 실물 위치(`components.js` `physicalPins`). DC 모터는 `dy`로 뒤쪽 단자 위에 서고 다리 4피치(`LEAD_SPANS`).
- 사진(Figma 6장): L298N 모듈(IN1~IN4 헤더), 8×8 매트릭스(양쪽 5핀), 1.3인치 OLED(8핀 라벨), 24LC02B DIP, SOT-23-5, URM09 Trig. DC 모터 사진은 단자가 아래로 오게 회전.

## 1.3.3 짧은 다리 · LED 옅은 렌즈 · 6 mm 버튼 · 보드 초기화 수정

- `components.js` `LEAD_SPANS`/`fixedLeadSpan`: led·ldr·ntc·capacitor·button(2핀) 28, resistor·diode·buzzer 42. `model-geometry.js` `LEAD_GAP=14·2/3`: 한쪽 핀 부품은 데이터시트 몸체를 핀 쪽으로 옮겨 가장자리–핀 간격 ≤ LEAD_GAP. `catalog-defs.js` `rowHalf`: 양쪽 핀 줄(DIP-8, SOT-23-5, L298P, 슬라이드 DPDT/DP3T)은 실제 몸체 폭 바로 바깥 격자.
- 버튼: `button-4`·기본 `button` 단자 ±14(2×2피치 모서리), 크기 6×6 mm(B3F-1000형), 사진 새로 생성. LED 사진 4색을 옅은(꺼진) 렌즈로 다시 생성, 켜짐 겹침 불투명도 .88.
- `board-reset.js`: 프로젝트 보드의 MCU 계열 기본값으로 초기화(F103RB에서 F446RE 기본값 때문에 실패하던 버그).

## 1.3.2 LED 3칸

- `components.js` `fixedLeadSpan(p)`: LED(`led`, family led)는 다리 간격 28(2피치, 3칸). `addPart` 기본 span과 `example-layout.js` 2핀 후보(min=max=28)에 쓴다. 기존 저장 파일의 LED span은 그대로.

## 1.3.1 LED 색별 사진

- `part-images.js`에 `led-tht-2:green|blue|yellow`(색 변형 키 `<id>:<색>`). `part-art.js` `partImageKey(p)`가 `p.color`에 맞는 사진을 고르고(없으면 기본), 기본 `led`도 `led-tht-2`로 그려지므로 같은 규칙을 탄다.

## 1.3.0 실제 크기 보드·빵판 · 부품 사진 · 시작 보드 F103RB

- 단위: 2.54 mm = 14 (1 mm = 14/2.54). `geometry.js` `BOARD` 70×82.5 mm, `BB`(400홀) 301×463(54.3×84 mm, x 644.5·y 99.5 — a1 구멍은 718,128 그대로), `FULL_BB` 910×301(BB830). 400홀 전원 레일은 a/j에서 40(2피치+여백) 바깥.
- `pins.js` 헤더: UM1724 Figure 5의 mm 좌표(`hx(mm)`), 피치 14. CN5는 morpho 줄보다 0.4피치 아래. `boardSvg`는 예전 440×532 그림을 `board-art` 그룹 행렬로 실측 외곽에 맞추고 헤더·핀은 정확한 좌표에 따로 그린다.
- `wire-router.js` `gapLanes`: 이웃한 헤더 핀 사이(간격 7.6~28) 가운데에 배선 통로를 추가(CN5와 CN10 사이 좁은 통로). `example-layout.js`: 배터리 홀더·DC 모터(2선 외부 부품)는 겹침 검사에 발자국만 쓴다(`solid`).
- 부품 사진: `part-images.js`(생성 파일, WebP base64, 512px 이하) + `part-art.js`(`ART` 겹침 보정값 u/v/r, `photoRect`, `artPadPosition`, `partArtShape`). `catalogShape`가 사진 부품이면 `partArtShape`를 돌려준다. 실제 좌표로 그리기 위해 모델 변환의 역행렬 그룹 안에 둔다. 작업 공간은 blob URL, `part-preview.js`는 독립 SVG 이미지라 data URI로 바꾼다. 사진 생성 절차·프롬프트는 작업 로그 참고(Figma `generate_image`, gpt-image-2.5, 파일 hc8dpVxaUtC6oklGHsbdpC).
- 시작 보드: `boards.js` `START_BOARD_ID='nucleo-f103rb'`, `project.js` `startProject()`. `DEFAULT_BOARD_ID`(F446RE)는 보드 기록 없는 예전 파일용으로 유지.

## 1.2.4 실측 크기 · 이름/모델명

- `PART_DATASHEETS[id]`: `name`(일반 이름, 예 "NTC 온도 센서")·`model`(데이터시트 모델, 예 "KY-013")·manufacturer·size(모든 78종; 조사에 없던 5종은 `confidence:'typical'`, `size.xy`는 그림 가로·세로에 그대로)·datasheet. `datasheetLine(id)`=모델명만.
- `datasheetScale`은 비율 제한 없이 정확히 W×H mm. 데이터시트 크기가 있으면 2핀 다리 사이 맞춤 축소도 하지 않는다(배터리 홀더 70 mm, DC 모터 27.5 mm). 교차 허용 추가: l298n·ref_dc_motor_2·ref_dc_supply_2 4, ref_l298n_module_13 7, ref_stepper_bipolar_4 2.

## 1.2.3 도움말 → 버전 정보

- `shell.js` 명령 `help.about`(도움말 메뉴)이 `#app-update`를 눌러 업데이트 창을 연다. `update-ui.js`는 창을 "버전 정보 · 업데이트"로 바꿔 `.update-facts`(현재/최신 버전, 상태 `PHASES`, 마지막 확인)를 그리고, 메뉴 항목 글자에 `(v현재 → v새 버전)`을 넣는다. `updater.cjs` 상태에 `checkedAt`(확인 시작 시각) 추가.

## 1.2.2 업데이트 버튼 표시

- 1.1.0에서 업데이트를 도움말 메뉴로 옮길 때 넣은 `shell.css`의 `#app-update{display:none!important}`가 남아, 1.1.0~1.2.1에서는 업데이트가 준비돼도 제목 표시줄 버튼이 보이지 않았다. 규칙을 지웠고 `shell.e2e`가 버튼을 표시했을 때 테마 버튼 왼쪽에 보이는지 검사한다. 이 버전들에서는 **편집 → 설정 → 업데이트 → 업데이트 확인 · 설정 열기**로 업데이트 창을 열어 적용할 수 있다.

## 1.2.1 사용 중 업데이트 감지

- `PortableUpdater`: `CHECK_INTERVAL` 30분, `WAKE_INTERVAL` 10분, `lastCheck`·`now` 주입. 자동(백그라운드) 확인이 실패하면 `idle/current/available` 상태를 유지하고 메시지만 바꾼다. 수동 확인 실패는 `error`.

## 1.2.0 부품 바로 배치 · 데이터시트 크기와 이름

- 부품 카드 클릭은 `app.js` `freeSpot()` 위치에 바로 `addPart`한다. 2핀 부품의 구멍 두 개 선택 모드(`TWO_PIN_TYPES` 분기)와 크기 조절(`resize-ui.js`, 조절점·Alt+0)은 삭제했다. `src/resize.js`는 테스트가 쓰므로 남겼다.
- `src/part-datasheets.js` `PART_DATASHEETS[catalog id]`: model·manufacturer·name·size{w,h,d mm}·datasheet·confidence. 조사 결과를 합쳐 만든 파일이며 신뢰도 low의 크기는 넣지 않았다. `UNITS_PER_MM=14/2.54`.
- 크기는 화면 전용이다. `model-geometry.js` `datasheetScale(referenceType)`·`displayModel(p,{datasheet})`이 `scaleX/scaleY/dx/dy`를 돌려주고 `modelTransform`·`modelPoint`로 그린다. 단자(`localTerminals`)는 바뀌지 않는다. 한쪽 핀 모듈은 핀 쪽 가장자리를 고정(dx/dy)한다. 기존 기본 부품(resistor, led…)은 `datasheetIdOf`로 같은 패키지의 데이터시트를 쓴다.
- 예제 배치(`example-layout.js`)는 부품끼리·보드와의 겹침에 데이터시트 크기(`box`)를, 막히는 구멍·여유 구멍·배선 경로에 그림 크기 발자국(`foot`, `datasheet:false`)을 쓴다. 자기 다리가 놓인 구멍은 본체에 덮여도 된다. 예비 배치(`example-breadboard.js` `exampleBodyBounds`)는 발자국을 쓴다. 교차 허용: 4자리 7세그 11, L298N IC 2, L298P 3.
- 이름: `catalogName(v)`(catalog-defs)가 데이터시트 이름을 `CATALOG_DEFS`·카탈로그 예제에 쓴다. 미리보기(`part-preview-ui.js`)는 `.part-preview-model`에 `datasheetLine(id)`(모델 · 제조사 · W×H×D mm)를 표시한다.

## 1.1.1 HAL 예제 배치 미리보기

- `example-preview-ui.js` `setupExamplePreviews({getBoardId})`: `#hal-example-list [data-example]` 위에 `#example-layout-preview` 팝오버. `applyHalExample`로 만든 예제 회로를 `initSvg`·`renderBreadboards`·`renderWires`·`renderParts`·`updateSurfaces`로 그리고 getBBox로 viewBox를 맞춘 뒤 레이어 id를 지운다(작업 공간 id와 겹치지 않게). 목록 스크롤은 열린 미리보기만 닫는다.

## 1.1.0 제목 표시줄 · 설정 창 · 패널 옮기기/분리 · 보드 선택

- 제목 표시줄: 이름+메뉴, `#command-palette-open`(돋보기 칸), `#run`, `#app-update`(available/downloading/ready에서만), 테마, 패널 전환, 저장. `#ide-build`·`#debug-start`·`#step`·`#native-tools`·`#native-connection`은 `#hidden-controls`에 두고 메뉴·팔레트가 클릭한다. `#project-name`은 탐색기, `#save-state`는 상태 표시줄.
- 설정 창: `shell.js` `setupSettingsDialog`. `layout.openSettings(tab)`, `showView('settings'|'keybindings')`도 이 창을 연다.
- 실행 대상: `native-ide.cjs` `listBoards()`(IPC `native:boards`). `native-ide-ui.js`는 보드마다 `value="arm"`, `data-serial` 옵션을 만들고 고른 시리얼을 `stm32lab.debugConnection.serial`에 둔다. `chooseStlink`는 고른 보드가 다른 종류면 거부한다.
- 패널: `DOCK_REGIONS`·`DOCK_UNITS`, `state.dock`(영역→단위). `showUnit`·`regionOf`가 표시·최대화를 단위 위치로 바꾼다. 분리 창은 `popout.js`로, app.js의 첫 import여야 한다(document 조회·activeElement·keydown 리스너를 분리 창과 공유). main은 `stm-unit-*` 이름의 빈 창만 연다.
- 시작 테마: `ide-settings-ui.js`가 시작 시 appearance를 `system`으로 되돌린다.

## 1.0.0 전체 기능 점검 (실물 보드 연동 제외)

- 6회차 감사로 찾은 결함을 고친 버전이다. 세부 목록은 docs/WORKLOG.md 1.0.0 항목.
- 단축키: `keybindings.js` `bindingProblem`(글자·Shift+글자 키와 `FIXED_KEYS`는 지정 불가), `conflicts`는 두 단계 키 앞부분도 충돌로 본다. 편집기 안의 Ctrl+Shift+글자는 기본값일 때만 Monaco에 양보한다. 도움말·팔레트 버튼의 키는 `[data-binding-key]`를 `keyFor`로 채운다.
- 편집기 `replaceChanged`는 `setValue` 후 바뀐 끝 위치에 커서를 둔다(모델 직접 편집은 `}` 블록 정렬을 깨뜨린다).
- Pinout: `serial-config.js` `setSerialEnabled(config,id,on,routes,remaps)`는 F1 리맵 묶음 단위로 고르고 짝 핀이 바쁘면 거부한다. `configProblems`는 꺼진 주변장치의 핀·NVIC, HAL 이름과 겹치는 라벨, SWD 핀, I2C 400 kHz 초과를 알린다. 라벨 매크로는 시뮬레이터 상수(`session.js`, 소스에 #define이 있으면 생략)와 ARM `-D` 플래그로 준다.
- `.ioc`: `evalIocNumber`(사칙·16진수), HSE·다른 PLL 클록은 경고 후 HSI로 만들 수 있는 값, DMA·동기 USART·SPI 속도·Pulse를 읽는다. Cube 폴더 가져오기는 `system_stm32*.c`·syscalls·sysmem만 빼고 `*_hal_conf.h`는 유지한다.
- Docs: `bindParts`의 `foreign`은 다른 장치와 신호선을 공유하는 부품을 재사용하지 않는다. 이미 예제대로 배선된 장치는 배치를 건드리지 않고, Docs가 추가한 배선은 `wire-ends.js` `legalizeWireEnds`로 한 칸 한 배선 규칙을 지킨다. F103에서는 Bare-metal 모드를 막는다.
- ARM 빌드: `irqBody`는 IRQ마다 해당 HAL 처리기(꺼진 주변장치는 빈 함수), 사용자 핸들러 판단은 `liveLines`(`#if 0/1`, `#else`, 중첩). SDK 소스는 `-Wall -Wextra` 없이, 링크 오류는 `diagnosticsFrom`이 목록으로.
- 에뮬레이터: `callStack`은 BL 대상과 예외 프레임(EXC_RETURN)으로 실제 호출만, `declaredType`이 소스 선언으로 부호·float·배열을 표시한다.

## 0.34.4 직렬 모니터 안내 · 고급 예제 printf

- 하단 UART 탭의 이름은 "직렬 모니터"(shell.js `bus`)다. 안내 문구에 옛 이름 "통신 탭"을 쓰지 않는다. 예제 안내에 "직렬 모니터 탭"이 있으면 적용할 때 `layout.showPanel('bus')`.
- `advanced-examples.js` `finish`는 printf를 쓰는 고급 예제에 `__io_putchar`(ITM)를 붙인다(최소 생성 코드에는 없음).

## 0.34.3 부품 다리와 배선 끝은 다른 구멍

- `placement.js` `wiredHoles(wires)`, `findMount(p,components,radius,surfaces,wires)`가 배선 끝 구멍을 제외한다(앱의 장착 호출은 `project.wires`를 넘긴다). `clickEndpoint`는 2핀 부품 배치에서 배선 끝 구멍을 거부한다.

## 0.34.2 부품 선택 범위

- 부품을 잡는 영역은 칠해진 도형과 `catalogBodyBounds` 크기의 투명 사각형뿐이다. `.led-glow`·`.rgb-glow`·`.terminal-label`·`.buzzer-*`·`.dc-rpm`은 `pointer-events:none`(style.css). `resize-ui.js` `paintedBox(body)`가 같은 요소를 빼고 테두리 범위를 잡으며 화면 여백은 3 px(최소 20 px).

## 0.34.1 배선 끝 클릭으로 옮기기

- `app.js`: 배선 끝을 움직이지 않고 클릭하면 `carry={id,end}`, 다음 `pointerdown`에서 `dropWireEnd`. `wireEndPreview`가 끌기·집기 미리보기를 함께 그린다. `CARRY_HINT`는 `refresh`와 캔버스 키보드 안내(`announce`) 모두 우선한다.

## 0.34.0 한 칸에 점퍼선 하나 · 배선 끝 옮기기

- `src/wire-ends.js`: `endpointBlocked(project,id,{ignoreWire})`(다른 배선 끝 또는 `occupiedHoles`), `endpointAt(project,point,radius=8)`(가장 가까운 핀·구멍·부품 단자), `moveWireEnd(project,wireId,end,id)`. `app.js` `clickEndpoint`가 시작·끝에서 막고, `render.js`가 배선 끝마다 `<g class="wire-end" data-wire-end data-owner-wire>`를 그려 `drag.type==='wire-end'`로 옮긴다.

## 0.33.2 실행은 항상 기록 · 다른 보드 거부

- `runOnBoard`는 연결 설정과 관계없이 `program … verify reset exit`. `connection.flash`(기본 true)는 디버그 시작의 GDB `load`에만 쓴다. `chooseStlink`는 이름이 알려진 다른 종류의 보드만 있으면 오류를 낸다(보드 이름을 모르는 단일 ST-LINK는 허용).

## 0.33.1 실물 보드 실행 후 디버거 분리

- `NativeIde.run`(ARM, OpenOCD 자동 시작)은 `runOnBoard`: OpenOCD 한 번 실행으로 `program … verify reset exit`(기록 안 함이면 `reset run; shutdown`) 후 종료한다. GDB를 붙이지 않으므로 ST-LINK 폴링과 LD1 깜빡임이 없다. `boardTarget(text, connection)`이 target 스크립트와 ST-LINK 시리얼을 정한다. 디버그 시작은 그대로 OpenOCD+GDB.

## 0.33.0 NUCLEO-F103RB 실제 빌드 · 실물 보드 · 펌웨어 에뮬레이터

- 도구: `desktop/tool-installer.cjs`에 `CUBE_F1`(STM32CubeF1 v1.8.7, `desktop/tool-manifest-f1.json` 파일별 SHA-256 201개, `%LOCALAPPDATA%/STM-Simulator-Tools/STM32CubeF1`). 매니페스트는 `node scripts/build-tool-manifest.mjs --f1 <clone>`. 도구 키 `cubeF1`(개발 도구 창 `STM32CubeF1 SDK 폴더`, 자동 감지: 설치 폴더·`~/STM32Cube/Repository/STM32Cube_FW_F1_*`·`STM32CUBE_F1_ROOT`). 시작 알림은 F103RB 프로젝트일 때만 CubeF1을 요구한다.
- 빌드(`native-build.cjs`): `SDKS[family]`가 SDK 키·폴더·접두사·CPU 플래그(`cortex-m3`, soft float, `STM32F103xB`)·startup(`startup_stm32f103xb.s`)·링커(128K/20K)·HAL 모듈을 정한다.
- 실물 보드(`native-ide.cjs`): OpenOCD target은 `OPENOCD_TARGETS[보드 계열]`(`stm32f1x`), `chooseStlink(보드 이름, 설정 시리얼)` — 설정 시리얼 > ST-LINK 1개 > STM32CubeProgrammer `-l st-link`의 Board Name 일치 > 오류(시리얼 목록). STM32CubeProgrammer가 없으면 PowerShell `Get-PnpDevice`로 시리얼만 얻는다. 보드 연결 창에 `ST-LINK 시리얼 (선택)`.
- 에뮬레이터(`src/emu/stm32f103/`): `Stm32f103 extends Stm32f446`(`resetHz` 8 MHz, `build()`가 F1 주소에 배치). F1 전용 `RccF1`, `FlashF1`, `GpioPortF1`(CRL/CRH, `moder()`로 F4식 보기 제공), `Afio`(MAPR → `signalPins`, EXTICR; `soc.syscfg`로도 노출), `DmaF1`(채널 1~7, `DMA1_REQUESTS`), `AdcF1`(F4 Adc 상속), `DbgmcuF1`, `PwrF1`. USART·I2C·SPI·TIM·EXTI·CAN·CRC·IWDG·WWDG는 F4 모델 공유(IRQ 번호 동일, TIM2만 16비트로 바꿈). 메모리 버스는 F446 크기 그대로. `firmware-session.js`는 `project.mcu.family`로 SoC와 핀 목록을 고른다.
- 테스트: `tests/firmware/firmware-f103.test.js`(고정 펌웨어 `tests/fixtures/firmware-f103/*`, `scripts/emu/build-f103-fixtures.mjs`로 다시 빌드), `tests/toolchain/arm-examples.test.mjs`가 두 보드를 모두 빌드·실행(CI는 CubeF1 고정 커밋을 받음), E2E 두 개(F103 ELF 실행, 보드 전환 후 앱에서 빌드·에뮬레이터 실행), 단위(F1 빌드 계획, OpenOCD F1·시리얼, ST-LINK 선택, 설치 매니페스트).
- 실물 확인: NUCLEO-F103RB(ST-LINK SN `0668FF544949878667173544`)에 blink·exti를 써서 PA5 토글, RCC_CFGR(PLL x16, APB1 /2), AFIO_EXTICR4·EXTI·NVIC IRQ40, SWIER로 인터럽트 처리 확인. F446RE는 건드리지 않았다.

## 0.32.0 NUCLEO-F103RB 보드 (회로 시뮬레이터)

- `src/mcu-family.js`: 계열 프로필 `FAMILIES`(STM32F446RE·STM32F103RB). 핀(`gpioPins`), UART/타이머/기타 경로, 핀 배치 방식(`pinMux` 'af'|'remap'), F1 AFIO 리맵 묶음(`F1_REMAPS`, `remapFor`), JTAG 핀, DMA 단위·요청(F1 DMA1 채널 1~7 고정), IRQ 번호, 클럭 범위, HAL 접두사·define. `mcu-config.js`의 `validateMcu`·`configProblems`(F1 리맵 묶음 검사)·`pinFunctions`·`defaultMcu`가 `family`를 받는다.
- 보드: `boards.js` 항목에 `mcuFamily`·`chip`·`core`, `projectBoard(project)`. `pins.js` `BOARD_SIGNALS`·`boardPins(boardId)`(F103RB는 CN7-29/31=PD0/PD1, CN10-18=PB11, 열린 솔더 브리지는 `OPEN_BRIDGES`), 엔진은 `ALL_GPIO_PINS`. `validateProject`는 보드와 `mcu.family`가 다르면 거부한다.
- 코드 생성(`hal-generator.js`): F1 분기(HSI/2×PLL, 대기 사이클, APB1≤36 MHz, ADC 분주≤14 MHz, AFIO 클럭·리맵·SWJ_NOJTAG, 입력 방향 AF 핀은 `GPIO_MODE_INPUT`, DMA 채널, ADC 보정).
- 인터프리터(`hal.js` 등): `HalAdapter.family/f1`, F1 상수(`halConstantsFor`), AFIO 리맵 순서 검사(`checkF1Pin`), F1 ADC 변환 시간, F1 DMA(Channel 필드 없음), NVIC 번호, CAN1 리맵 2. `hal-source.js`는 계열별 구조체와 헤더.
- 예제 이식(`src/example-port.js`): F446RE 예제를 F103RB 프로젝트에 적용하면 클럭 84→64 MHz, 빈 F1 경로로 핀 이동(배선·장착도 이동), 타이머 PSC/ARR 비례 조정, 32비트 카운터는 16비트+`(uint16_t)` 차이, DMA 스트림→채널, IRQ 이름, F4 전용 필드 제거, 생성 함수 재생성. DCMI·I2S 예제는 `f1Unavailable`로 거부하고 목록(`searchHalExamples(q, family)`)에서 뺀다. `applyHalExample`은 `보드:예제`로 캐시한다.
- UI: 보드 그림(`boardSvg(boardId)`, 보드가 바뀌면 다시 그림), 보드 카드 칩, Pinout(계열별 핀·경로·DMA 채널·IRQ·리맵 묶음, 아래 요약), 새 프로젝트 보드 선택.
- 이 버전에서는 F1 ARM 빌드를 막았다. 0.33.0에서 ARM 빌드·실물 보드·펌웨어 에뮬레이터를 지원한다.
- 테스트: `tests/unit/mcu-family.test.js`, `tests/interp/f103.test.js`, `tests/interp/f103-examples.test.js`(모든 예제를 F103RB로 이식·실행해 F446RE 출력과 비교, 약 50초).

## 0.31.0 앱 안에서 개발 도구 설치 · 시작 시 도구 확인

- `desktop/tool-installer.cjs`: `installPlan(tools)`은 빠진 항목(gcc→armGcc·armGdb, cube, openocd, clangd)을 크기·출처와 함께 돌려준다. `installTools(ids)`는 `%LOCALAPPDATA%/STM-Simulator-Tools`에 설치한다(영문 경로만). 릴리스 zip은 `setup-native-tools.ps1`과 같은 고정 SHA-256, 압축 해제는 Windows `tar.exe`(bsdtar). STM32CubeF4는 Git 없이 `codeload.github.com`의 고정 커밋 소스 압축(HAL 드라이버, CMSIS 디바이스)과 `raw.githubusercontent.com`의 CMSIS Core 헤더 30개를 받아 `desktop/tool-manifest.json`의 파일별 SHA-256(280개)으로 검증하고 필요한 파일만 둔다. 실패 시 `.partial`·작업 폴더를 지운다. 매니페스트는 `node scripts/build-tool-manifest.mjs <STM32CubeF4 clone>`으로 다시 만든다.
- `NativeIde.installPlan/installTools/cancelInstall`, IPC `native:install-plan|install-tools|install-cancel`, 진행 이벤트 `tools-install`. 설치 뒤 저장된 경로 중 없는 파일은 비우고 `detectTools`로 다시 채운다.
- UI(`native-ide-ui.js`): 개발 도구 창 **필요한 도구 설치** → 목록·크기 → **설치 시작**/**설치 중지**. 시작 3초 뒤 실물 보드용 도구(clangd 제외)가 빠져 있으면 `#tools-notice`(설치·나중에·다시 묻지 않기, `stm32lab.toolsNotice.v1`). E2E 하네스는 `toolsNotice:true`가 아니면 이 알림을 끈다.
- 실제 다운로드 검증: 임시 폴더에 전체 설치 74초, GCC 15.2.1·GDB 16.3·OpenOCD·clangd 23.1.0 실행 확인, 설치한 도구만으로 LED 예제 빌드, 설치 후 약 1.6 GB.

## 0.30.1 실물 보드 실행(IDE) 수정

- `native-ide.cjs`의 `openocdArgs`: CubeIDE 플러그인 OpenOCD(ST 빌드)는 `-s …debug.openocd_*/resources/openocd/st_scripts -f interface/stlink-dap.cfg -c "transport select dapdirect_swd" -f target/stm32f4x.cfg`, 그 밖(xPack 등)은 `interface/stlink.cfg`. ST 빌드에서 예전 hla `stlink.cfg`는 `Infinite eval recursion`으로 멈춘다.
- `configure`(개발 도구 저장)는 파일에 입력값을 쓰고 사용 값은 `detectTools`로 채운다(이전에는 재시작 전까지 빈 SDK 경로).
- 보드 연결의 "시작할 때 빌드한 펌웨어를 보드에 기록"은 기본 해제(기존 펌웨어 보호)로 유지한다. 처음 쓰는 순서는 IDE 문서에 적었다.
- 실물 확인: `NativeIde`에 빈 도구 설정 저장 → 자동 감지, `run`(STM32 · ARM GCC, OpenOCD, 기록) → 빌드·플래시·실행, GDB 일시정지마다 `uwTick` 724→2908 ms, PA5 변화. 사용자 진단 로그의 실패(0.29.2 ARM GCC 미설정, 0.30.0 SDK 빈 경로)를 근거로 원인을 찾았다.

## 0.30.0 4칸 들여쓰기 · 예제/Docs 구분 · F11 연속 실행 · 찾기 창 정리 · CubeIDE 도구 감지

- **4칸 들여쓰기**: 생성기(`hal-generator.js`)는 내부 문자열 치환 기준이라 2칸 그대로 두고, 사용자에게 넘기는 지점(`blankProject`, `resetMainCode`, Pinout 코드 생성, `applyHalExample`)에서 `expandC`(기본 4칸)를 거친다. 장치 Docs 삽입은 파일의 들여쓰기 단위(`indentUnit`)를 따른다.
- **활동 바**: HAL 예제 `{ }`, 장치 Docs 책 아이콘. `VIEWS`의 `hint`를 툴팁에 붙인다(280px 줄바꿈).
- **F11 연속 실행**: `shell.js` 단축키 처리기가 `e.repeat`를 모두 버리던 것을 단계 명령(`run.over/into/out/step`)만 허용. 멈춘 상태가 아니면 단계 요청은 기존대로 무시된다.
- **찾기 창**: 편집기의 Ctrl+F·Ctrl+H·F3·Shift+F3·Ctrl+F3을 `ide-find` 이벤트로 앱 찾기 막대에 보낸다. Monaco 기본 찾기 위젯은 열리지 않는다.
- **구분선**: 코드/회로 편집기 그룹 사이 선을 글자색 30% 혼합색으로(White 약 `#c2c4c8`).
- **도구 감지**: `native-build.cjs`의 `detectTools`가 `C:/ST/STM32CubeIDE_*/STM32CubeIDE/plugins`의 GNU Tools for STM32(ARM GCC·GDB)와 OpenOCD를 찾는다. 이 PC에서는 CubeIDE 1.19.0의 GCC 13.3.1로 빈 프로젝트와 예제 126개를 모두 빌드·링크하고 에뮬레이터에서 실행했다. 실물 NUCLEO-F446RE(ST-LINK V2J48M35, STM32F446xx Rev A, 512 KB)는 STM32_Programmer_CLI 핫플러그 연결로 확인만 했고 플래시하지 않았다(사용자 선택).

## 0.29.2 코드 정렬이 문장 줄 나눔까지

- `c-format.js`: `splitStatements`(원래 줄마다 나뉜 조각 목록)와 `formatCode`(나눔 + `formatC` 들여쓰기, 원래 줄별 결과 `lines`와 `range` 지원). `expandC`는 예제용 2칸 `formatCode`. 중괄호 있는 `}` 뒤의 `else 문장;`·`else if (c) 문장;`이 같은 줄에서 끝나면 중괄호를 붙인다(`singleStatement`로 안전할 때만). 연산자 공백은 바꾸지 않는다(사용자 목표 형식).
- `code-format-ui.js`: 코드 정렬·선택 영역·`}` 블록 모두 `formatCode`. 편집은 원래 줄마다 그 줄이 된 여러 줄로 바꿔 중단점 장식이 문장을 따라간다. `}` 뒤 커서는 그 줄이 된 마지막 줄의 같은 위치로 옮긴다. `formatProjectSources`(저장 시 정렬)는 `project.ide.breakpoints`의 줄을 새 위치로 옮긴다.
- 검사: `tests/unit/c-format.test.js`(사용자 목표 형식 `tests/fixtures/format-compact.c`, else if 사슬, 범위, 중단점 이동), `tests/e2e/format-ime.e2e.test.mjs`(실제 앱 코드 정렬 결과와 중단점 `main.c:10`).

## 0.29.1 `}` 정렬 IME 수정 · 예제 코드 줄 정리

- **`}` 입력 시 블록 정렬**: `code-format-ui.js`가 keyUp의 `key==='}'`로 감지해 Windows 한글 IME(key `Process`)에서 동작하지 않았다. Monaco `editor.onDidType`(입력 명령)으로 감지해 IME 입력과 자동 닫힌 `}` 덮어쓰기(내용 변화 없음)도 처리한다. 검사 `tests/e2e/format-ime.e2e.test.mjs`(`keyboard.insertText('}')`로 IME 입력 재현).
- **예제 코드 정리**: `c-format.js`의 `expandC`가 `;`·블록 `{` `}`·`case …:` 뒤에서 줄을 나누고 `formatC`(2칸)로 다시 들여쓴다. 초기화 중괄호·`for` 헤더·문자열·주석·전처리기는 유지, 토큰 불변·멱등. `applyHalExample`이 main.c와 추가 C/H 파일에 적용한다. 예제 생성기(`halExample`)는 그대로 짧은 조각을 조합하므로 기존 문자열 치환은 영향이 없다. 장치 Docs 삽입 코드는 체크섬 영역이 있어 바꾸지 않았다.

## 0.29.0 UI 다듬기 · 기능 점검 수정

- **화면 색**: `ide-preferences.js`의 `LIGHT_UI`/`DARK_UI`를 표면 3단계(chrome < panel < background)와 모드별 파란 강조색(White `#2457d6`, Dark 버튼 `#2f63d8`·글자 `#76a8ff`)으로 바꿨다. 글자/표면 조합(foreground·muted·accent·error·warning × background·panel·chrome·hover, 선택 영역, 버튼)이 모두 WCAG AA(최소 5.15:1)다.
- **shell.css**: `--radius` 6px, `--radius-sm`, `--shadow-pop`, `--ease` 토큰. 활동 바 둥근 선택 배경과 짧은 강조선, 메뉴(28px 행·흐린 단축키·선택색 hover)·명령 팔레트·대화상자의 둥근 모서리와 그림자, 하단 패널 탭 2px 밑줄(대문자 변환 없음), 예제 태그·회로 개요 버튼 알약형, 캔버스 안내·확대 컨트롤, 직렬 모니터 빈 상태 안내. 속성 패널은 부품 종류 배지(카탈로그 인터페이스, 내부 ID는 title), 글자형 삭제 버튼, 빈 상태 카드.
- **수정한 결함**: HAL 예제 57개의 `#include <stdio.h>` 중복(예제 생성기 3곳), 회로 키보드 안내 문구 반복("PageUp/Down으로 객체를 탐색하세요 · PageUp/Down 탐색…"), 정지 후 WS2812 속성의 잘못된 전원 경고.
- 로컬 E2E를 사용자 PC에서 돌리면 테스트 창이 실제 키 입력(예: Ctrl+C)을 받을 수 있다. 0.29.0 작업 중에는 창을 비활성으로 띄워 맨 뒤로 보내는 임시 변경으로 검사했고 커밋하지 않았다.

## 0.28.0 코드 정렬 · 예제 결과 표시 점검

- **코드 정렬**: `src/c-format.js`(내장 C 정렬기: 들여쓰기·`case`·중괄호 없는 본문·괄호 연속 줄·키워드/쉼표 공백, 문자열·주석·전처리기·줄 수 보존, 멱등)와 `src/code-format-ui.js`(편집 → 코드 정렬 Alt+Shift+F·선택 영역 정렬, `}` 입력 시 그 블록 정렬, 저장 시 정렬). clangd가 켜져 있으면 clangd 서식을 쓴다. 설정 `formatOnType`(기본 켜짐)·`formatOnSave`(기본 꺼짐).
- **예제 결과 표시 점검**: HAL 예제 127개를 3초씩 실행해 출력·회로 상태·속성 패널 문구를 모두 확인했다. 결과를 볼 수 없던 예제를 고쳤다.
  - 주소지정 RGB(NeoPixel THT·FLORA·Gravity 3핀, WS2812): 예제가 거의 검은 색(G16 R8 B16) 하나만 보냈고, 렌즈는 받은 값 그대로 칠해져 꺼진 것처럼 보였으며 속성 패널은 비어 있었다. 이제 예제가 빨강→초록→파랑→흰색을 500 ms마다 보내고 `WS2812 G=.. R=.. B=..`를 출력한다. 렌즈는 받은 색상(낮은 값도 보이도록 밝기 보정)으로 켜지고 검정·미수신이면 꺼진다. 속성 패널에 받은 색(스와치·#RRGGBB)과 G/R/B 값·수신 횟수를 표시한다. 수신 값은 `src/rgb-color.js`의 `receiveWs2812`가 SPI 경로(`catalog-buses.js`)와 TIM PWM DMA 경로(`hal-dma.js`)에서 공통으로 저장한다(`device.grb`는 G,R,B, `device.color`는 R,G,B). 에뮬레이터도 같은 장치 모델을 쓴다.
  - 공통극 RGB: 속성 패널에 채널 전류와 함께 표시 색과 R/G/B 밝기(0–255)를 보인다.
  - 속성 패널 문구가 실제 동작과 달랐던 장치: ULN2003 드라이버(동작 중에도 "전원과 GND를 확인하세요 · 0 스텝" → V+와 IN1–4/M1–4 상태), 전원 핀이 없는 로터리 인코더 소자(전원 경고 제거, A/B·버튼과 사용 방법), RS485(빈 패널 → 통신 탭 안내), I²C LCD("실행 로그 확인" → 표시 중인 문자), 모터 드라이버 HAT(로그 없음 → 모터 회전으로 확인).
- 검사: `tests/interp/examples.test.js`(WS2812 3종 색 순서·G/R/B 표시, 장치 문구), `tests/e2e/workflow.e2e.test.mjs`(실제 앱에서 Gravity RGB 렌즈 색·속성 패널), `tests/unit/c-format.test.js`, `tests/e2e/format.e2e.test.mjs`.

## 0.27.0 빵판 · 예제 배선 최적화 · Docs 제거 · 단축키 · UI 정리

- **빵판**: 400홀 하프 빵판 그림을 실물 사진에 맞춰 다시 그렸다(구멍 ID·좌표 불변). 830홀 풀사이즈 빵판은 `type:'breadboard'`에 `variant:'full'`(63열 a–e/f–j, 위·아래 레일 50홀). 모델은 `pins.js`의 `BREADBOARD_VARIANTS`/`breadboardModel(part)`, 배치·경계는 `breadboards.js`(`newBreadboardFields`, `breadboardBounds`). 부품 목록 항목 `breadboard_full`.
- **예제 배선**: `src/example-layout.js`(배치 계획)·`src/wire-router.js`(경로)로 127개 예제를 다시 배선했다. 배선 1167→684개, 교차 1475→17개, 겹침 1075→0. 넷리스트·핀·코드는 그대로이며 `tests/unit/example-wiring.test.js`가 지표(`tests/fixtures/example-wiring-baseline.json`)를 지킨다. ov2640_camera, camera_tft, motor_driver_hat, matrix_10은 기존 배치 후 경로만 다시 계산한다.
- **장치 Docs**: 장치별 `/* STM-DOCS BEGIN <type>:<partId> <ROLE> */` 표식으로 삽입 영역을 추적한다. GPIO는 `MX_GPIO_Init`, 주변장치는 `MX_<P>_Init`(없으면 Cube 방식 생성). BareMetal 모드는 레지스터 예제를 적용한다. `removeDeviceExample`로 코드만/코드와 회로를 제거하며 다른 예제가 쓰는 설정은 유지한다. 영역 안을 수정해도 제거된다. 0.23~0.26 공용 영역은 변환한다.
- **단축키**: `src/keybindings.js`(기본값·저장 `stm32lab.keybindings.v1`·두 단계 키). `shell.js`의 단일 캡처 리스너가 처리한다. 기본 Ctrl+F5 실행, F10 디버그 시작(멈춤 시 계속), F11 한 줄 실행, Ctrl+F2 중지. **편집 → 단축키 설정** 보기에서 변경. 숨은 Electron 기본 메뉴가 F11·Ctrl+R·Ctrl+W를 가로채므로 `Menu.setApplicationMenu(null)`.
- **UI**: 태양/달 아이콘 하나로 Dark/White(System 기본), 설정은 편집 메뉴로 이동(활동 바 아이콘 제거), 활동 바 툴팁은 아이콘 오른쪽, 아이콘 드래그 정렬(`activityOrder` 저장), 실행 환경은 실행 및 디버그 보기 위쪽, 제목 표시줄의 프로젝트 이름·업데이트 버튼 제거(도움말 메뉴·상태 표시줄), 코드/회로 그룹 사이 1px 구분선.

## 0.26.0 VS Code형 작업 화면 · 펌웨어 에뮬레이터 · 테스트 재작성

- **작업 화면**: `src/shell.js`/`src/shell.css`가 활동 바·사이드바 보기·편집기 그룹(코드/회로)·하단 패널·속성 보조 사이드바·상태 표시줄·메뉴·명령 팔레트를 구성한다. 기존 컨트롤은 ID와 리스너를 유지한 채 재배치하며 `layout.reveal/showView/showPanel/toggle/maximize` API를 제공한다. 배치는 `stm32lab.shellLayout.v1`에 저장한다. 이전 `workspace-layout.js`/`workbench-ui.js`/`layout-model.js`는 삭제했다. 화면 팔레트는 `ide-preferences.js`의 `LIGHT_UI`/`DARK_UI`(VS Code Modern 계열)이다.
- **펌웨어 에뮬레이터**: `src/emu/`(bus·cpu·scs·elf·machine, QEMU 대조 19개 펌웨어)와 `src/emu/stm32f446/`(주변장치·soc·signals·fat), `src/firmware-session.js`(SimulationSession과 같은 인터페이스). 실행 대상 `emulator`는 `native-build.cjs`로 ARM 빌드 후 IPC `native:elf`로 ELF를 받아 실행한다. `firmware:open-elf`로 외부 ELF를 연다. 구조는 [EMULATOR.md](docs/architecture/EMULATOR.md).
- **인터프리터 확장**: NVIC 선점(`hal-nvic.js`), HAL DMA(`hal-dma.js`), USART 동기(`hal-usart.js`), DCMI/카메라(`hal-dcmi.js`, `camera.js`), SD/FatFs(`hal-storage.js`, `sdcard.js`), 비트 단위 신호·잡음(`signals.js`), 새 예제 7개(`advanced-examples.js`, `allHalExamples()`로 등록).
- **UI 연동**: 로직 분석기(`logic-analyzer.js`, `session.signals` 계약), 카메라 미리보기·SD 파일 목록(`part-media-ui.js`). SD 카드 이미지는 `part.cardImage`(SD1 형식)로 인터프리터와 에뮬레이터가 공유하며 정지 시 프로젝트에 저장한다.
- **수정한 기존 결함**: ARM 빌드 환경의 SysTick/IRQ 처리기가 weak로 생성되어 시작 파일의 weak `Default_Handler`와 충돌해 `HAL_Delay`가 멈추던 문제(사용자 정의가 없을 때 strong으로 생성), MAX98357A I2S 예제의 PLLI2SM 누락, CubeMX `.ioc`의 `S_TIMx_CHy` 핀 가져오기, 포인터 뺄셈, 터미널 첫 프롬프트의 한글 경로 깨짐(작업 폴더도 상태에 표시).
- **장치 외 점검 AUDIT-01~04**: 0.25.x 커밋 `fd53440`에서 수정되었고, 이번에 새 E2E 테스트(`tests/e2e/storage.e2e.test.mjs`)와 단위 테스트(`tests/unit/desktop.test.js`)로 다시 확인했다. [NON-DEVICE-AUDIT.md](docs/NON-DEVICE-AUDIT.md)는 해결 상태로 갱신했다.
- **테스트 재작성**: 기존 `tests/*.test.js`와 `scripts/*-smoke.cjs`·`*-check.cjs`·감사 스크립트를 삭제하고 `tests/unit`, `tests/interp`, `tests/emu`, `tests/firmware`, `tests/e2e`, `tests/toolchain`, `tests/release`로 새로 작성했다. Node 22의 `node --test`는 디렉터리 인자를 받지 않으므로 package.json은 glob을 사용한다.

## 0.25.2 빵판 예제 배치 (공개 완료)

- 공개 버전 0.25.2. 예제 부품 빵판 장착, 별도 구멍 점퍼, 신호 분리, 장애물 회피 경로를 구현했습니다. 적용은 Docs/예제 검색/새 프로젝트 템플릿 모두 포함합니다.
- 진행 상태와 내부 수정 지도는 `docs/audits/0.25.2-breadboard/REPORT.md`. 과거 공개 검증을 이번 버전의 증거로 혼용하지 않습니다.
- 114개 실제 시뮬레이션 및 1,068개 단선 복구, 120개 연결망·배치, UI 40개 예제와 여러 Docs 동시 실행을 검사했습니다. 사용자 프로필은 건드리지 않습니다.

- 공개 제품 커밋 `7b4c3fb5328c0e383a8e499f6f5c1e1aac3c65d9`, CI `39257882264`. 공개 5자산·latest·EXE/ZIP 실행·복구, 공개 UI 6장치·타이머 경유, 0.25.1→0.25.2 자동 업데이트를 확인했습니다. 세부 증거는 위 보고서에 보존합니다.

## 0.24.0 캔버스 UX (공개 완료)

- 사용자 문서 `docs/IMPROVEMENT-GUIDELINES.md`의 Step1-1~1-5 적용. 2~5단계는 후속 로드맵으로 남습니다.
- 커서 줌, Shift 영역 선택, Ctrl/Cmd+A/D, 비파괴 실시간 인스펙터, 빵판 캐시, 인스펙터 20색과 신호 배지를 추가했습니다. Esc 삭제/취소 규칙과 저장/복구를 유지합니다.
- 전체 Windows CI 및 공개 EXE/ZIP 실행·복원, 신규 UI 13범주/대비 19상태, 0.23.9→0.24.0 자동 업데이트 통과. 배포 제품 커밋은 `649d412`이며 후속 검증 문서/검사 보완은 릴리스를 덮어쓰지 않습니다.
- source 상태/검사/공개 배포 여부는 `docs/audits/0.24.0-canvas/REPORT.md` 참조. 후속 작업에서도 사용자 실제 앱을 조작하지 않고 독립 프로필로 검증합니다.
- 0.23.9의 저장·C·Docs·의존성 결함 수정은 `docs/audits/0.23.9-fixes/REPORT.md`에 보존되어 있습니다.

## 0.23.1 WritePin 적용 및 파일 진단

- 작업 위치는 `D:\codex\project\STM-Simulator`. 현재 앱 상태 조사는 화면 조작보다 [로컬 진단 파일](docs/DIAGNOSTICS.md)을 먼저 사용한다.
- 0.23.0 LED WritePin 카드는 MX_GPIO_Init의 RESET만 보여 주고 main의 STEP은 비워 두었다. `src/device-inline-example.js`에서 실제 main용 SET 호출을 생성하며 미리 보기와 삽입 코드가 일치한다. 전체 TogglePin 예제는 그대로다.
- 당시 자동 저장 사본 두 개 중 최신 사본에는 LED GND 선도 없었다. 없어지게 된 조작은 확인되지 않았다. 기존 배선 복구 로직으로 재적용 시 GND 1개를 추가하고 정상 선은 보존함을 검증했다. 사용자 원본 프로필은 변경하지 않았다.
- `desktop/diagnostics.cjs`, `src/diagnostics.js`: 로컬 JSONL 1 MB×2, 최근 회로 사본 2 MB 이하, 코드/배선 해시 및 실행 상태 기록. 로그 외부 전송 없음. 실제 사용자 회로 사본은 ignored `work/diagnostics/`에만 보관.
- `tests/docs-gpio-operation.test.js`, `tests/diagnostics.test.js`, `scripts/docs-writepin-check.cjs`: 단독 API 실제 출력, GND 복원, 카탈로그 LED와 핀 재배정, 파일 기록/회전/오류 복구 검사. 이전 977개 카드 검사는 컴파일/형식 위주였으므로 동작 검증 완료로 해석하면 안 된다.
- 로컬 모델 287개, 별도 숨긴 Electron 프로필의 Docs 적용·SET/RESET·로그, 저장 사본 두 개의 실제 ST HAL/CMSIS ARM 링크 통과. 전체 Windows CI 및 공개 자산 검증은 아래 검증 기록의 최신 항목을 확인한다.
- [공개 v0.23.1](https://github.com/moonsyu/STM-Simulator/releases/tag/v0.23.1), 빌드/태그 `99f8f02e578dfc1510fe06a834e111f11f9e4197`, [전체 Windows CI](https://github.com/moonsyu/STM-Simulator/actions/runs/38918319975) 성공. 다섯 공개 자산과 latest·해시·버전·커밋을 검증하고 다운로드한 EXE에서 LED 동작·GND 복원·로그 저장을 다시 확인했다. 기존 문제 회로는 업데이트 후 WritePin 카드를 재적용해야 한다. 현재 사용자 앱은 재시작하지 않았다.

## 0.23.0 빈 회로와 main 내부 예제 (공개 완료)

- 사용자 최종 결정: **보드는 1개, 기존 실행/Pinout 방식 유지**. 다중 보드·다중 펌웨어는 범위에서 제외. 빵판은 검색으로 여러 개(8개까지) 추가.
- `project.js`: 새 프로젝트 `surfaces.board.hidden/breadboard.hidden=true`. 표시 플래그가 없는 구버전 프로젝트는 두 기본 표면 유지. 기존 샘플 생성기는 `exampleProject()`로 명시적 보드/빵판 사용.
- `surfaces.js`, `pins.js`, `engine.js`, `circuit-edit.js`: 숨긴 표면의 접점/내부 버스 제거, 삭제 시 배선·장착 해제. app의 검색 보드 추가는 단일 표면 재사용. 기존 MCU 설정은 유지.
- `device-inline-example.js`와 `c-inline.js`: Docs 전용 main 예제, UART/EXTI 폴링, 보조 함수의 인자·지역 변수·반환·분기·반복문을 C 블록으로 전개. 함수 정의를 추가하지 않음. 원본 HAL 예제 메뉴는 유지.
- `device-code-insertion.js`: 기존 MX 초기화 함수 보완, 없는 초기화는 main에 본문 삽입, 사용자 코드 보존, HEADERS/DECLARATIONS/INIT/STEP/MX_* 영역 체크섬. 예전 Docs 콜백 연결 코드만 제거하고 사용자 콜백 본문 보존.
- `hal.js`: UART 폴링의 소수 시간 누적에 따른 0에 가까운 반복 yield 방지. `hal-source.js`: main 소스 한도를 프로젝트 한도와 동일한 300 KB로 정리.
- 배치 공간의 고정 제목/설명 제거. 부품 검색 114개(단일 보드 포함), 배선 기본 10 + 파스텔 10.
- 새 검사: `tests/empty-workspace-inline.test.js`, `scripts/empty-workspace-ui.cjs`; CI도 실행. 회귀 테스트는 예전 기본 표면 가정을 명시적 fixture로 바꿈. [공개 v0.23.0](https://github.com/moonsyu/STM-Simulator/releases/tag/v0.23.0), 빌드/태그 `81fe66f6753a25221b05dba91cc711d02d49af2f`, [전체 Windows CI](https://github.com/moonsyu/STM-Simulator/actions/runs/38850545260) 성공. 모델 280개·114개 검색 항목의 HAL 카드 977개·ARM 예제 381개 검증. 공개 EXE/ZIP 재다운로드 및 실제 공개 EXE 기능/12상태 대비를 확인했습니다. 해시·증거는 `docs/VERIFICATION.md` 참고.

## 0.22.0 화면 테마 분리와 자유 배치 (공개 완료)

- 화면은 `ide-preferences.js`의 System/Dark/White, 코드는 모드별 Jellybeans/GitHub Light Default로 분리했습니다. `ide-settings-ui.js` 상단 토글·System 복귀·설정 선택, OS media 변경을 반영합니다. colorscheme 등록/수정은 `--code-*`와 Monaco에만 영향을 줍니다.
- GitHub Theme 6.3.5 원본/해시/MIT/선정 근거는 `src/themes/github-light/`에 있습니다. 빌드 시 두 원본 테마를 해시 검증 후 변환합니다. 기본 Tab은 스페이스 4칸, 구버전 환경설정은 v2 스키마로 호환 이전합니다.
- `surface-move.js`, `app.js`: 기본 보드·빵판 몸체 드래그, 장착 부품과 내부 경유점 이동, 한 번의 Undo/Redo, Esc·포커스 이탈 취소. 가장자리 크기 조절과 핀 배선 우선순위는 유지합니다.
- `app.js` 우클릭은 진행 중 배선 전체를 취소하며 GPIO에서 누를 때도 Pinout 창을 열지 않습니다. 기존 완성 배선은 보존합니다.
- `project.js`, `resize.js`, `circuit-edit.js`, `wire-draft.js` 좌표 상한 제거. 음수·6000 초과 배치/저장, 무제한 줌아웃·팬, 전체 보기 경유점 포함. 부품 수/배선 수/배율의 수치 검증은 유지합니다.
- `tests/appearance-canvas.test.js`와 `scripts/appearance-canvas-ui.cjs`: 테마 분리·시스템 변경·4칸 입력·실제 드래그·취소·Undo·재시작·우클릭·먼 좌표 배치 검사를 추가했습니다. 기존 테마/미리보기/대비 검사도 화면 테마를 명시하도록 변경했습니다.
- 기존 비장치 감사 4건은 이번 범위에서 수정하지 않았으며 `docs/NON-DEVICE-AUDIT.md`에 유지합니다. 코드 위치는 사용자 응답에 나열하지 않습니다.

- [공개 v0.22.0](https://github.com/moonsyu/STM-Simulator/releases/tag/v0.22.0), 빌드/태그 `3e9b3e40059b6ebf98a2f7f7667d2e1e1db9ba48`, [전체 Windows CI](https://github.com/moonsyu/STM-Simulator/actions/runs/38709544798) 성공. 모델 273개·52상태 대비·113종 크기·카탈로그 UI를 통과했고 공개 EXE/ZIP 재다운로드 및 실제 공개 EXE의 새 기능/12상태 대비까지 확인했습니다. 최신 `outputs/artifact/STM-Simulator.exe`와 `docs/VERIFICATION.md`를 확인하세요.

## 0.21.2 검색 카드 강조 상태 보완

- 0.21.1 공개 EXE 검사에서 부품 카드 hover 설명의 대비 4.31:1을 추가로 발견했습니다. 기존 `:is()` 그룹에 포함된 ID 선택자의 우선순위 때문에 hover 보조 글자색 규칙이 적용되지 않았습니다.
- 부품 카드 hover/활성화, 보드 카드/검색 결과 hover, 핀 검색 hover/선택의 보조 글자를 선택 배경과 함께 적용합니다. F4 아이콘의 고유 배경/글자색은 보존합니다.
- `npm run test:contrast:ui`를 두 테마 52개 상태로 확대하여 통과했습니다. 부품 확대 미리보기·키보드 초점·배치 모드·보드/핀 검색 상태가 포함됩니다.
- [공개 v0.21.2](https://github.com/moonsyu/STM-Simulator/releases/tag/v0.21.2), 빌드/태그 `a932f0595854d8e22d53dfe069a5ea25d744b4e9`, [전체 Windows CI](https://github.com/moonsyu/STM-Simulator/actions/runs/38705485223) 성공. 공개 EXE/ZIP의 해시·버전·커밋 일치와 실제 공개 EXE의 두 테마 대비 검사를 통과했습니다. 최신 로컬 파일은 `outputs/artifact/STM-Simulator.exe`이며 상세 검증은 `docs/VERIFICATION.md`에 있습니다.

## 0.21.1 UI 글자 대비 수정

- 사용자 제보 이미지의 상단 버튼 hover, Pinout 핀 카드/하단 고정 바가 밝은 글자와 밝은 배경을 혼용하던 문제를 수정했습니다. 같은 패턴의 검색/바꾸기·터미널·보드 선택·설정/도움말·보조 라벨/placeholder도 테마 쌍을 일치시켰습니다. Jellybeans 원본과 Monaco 코드 팔레트는 변경하지 않았습니다.
- `src/preferences.css`에 테마 누락 영역과 hover/선택/비활성 상태를 보완했습니다. `npm run test:contrast:ui`는 Jellybeans/STM Light 38개 화면 상태에서 UI 텍스트의 계산된 대비 4.5:1을 확인합니다. 소스 토큰/장치 SVG는 제외합니다. CI에 포함합니다.
- `docs/NON-DEVICE-AUDIT.md`에 원인/코드 위치/재현과 수정 범위를 기록했습니다. 앞서 발견한 저장/터미널 문맥/종료 4건은 이번 범위에서 수정하지 않았습니다.
- [공개 v0.21.1](https://github.com/moonsyu/STM-Simulator/releases/tag/v0.21.1), 빌드/태그 `97b26659c5b13b7e2b556bc5d008d7b97f70b681`, [Windows CI](https://github.com/moonsyu/STM-Simulator/actions/runs/38703166675) 성공. 공개 EXE/ZIP의 버전·커밋·해시는 확인했습니다. 공개 EXE의 추가 hover 검사에서 발견한 잔여 대비 문제는 위 0.21.2에서 보완합니다.

## 0.21.0 부품 검색 이미지와 장치 외 기능 점검

- 기존 검색 카드와 추가 방식은 유지하고 113개 항목에 실제 장치 렌더러 기반 작은 이미지/확대 미리보기를 적용했습니다. `part-preview.js`, `part-preview-ui.js`, `part-preview.css`가 담당합니다.
- 마우스와 키보드 초점, Esc로 미리보기만 닫기, 검색/클릭/스크롤 시 닫기, 좁은 화면 위치 보정, 실행 중 미리보기, 밝은/어두운 테마를 검사했습니다. `npm run test:part-previews:ui`를 Windows CI에 추가했습니다.
- 장치 외 기능의 실패 경로 4건을 재현했으며 이번 범위에서는 수정하지 않았습니다. **후속 수정은 `docs/NON-DEVICE-AUDIT.md`부터 읽으세요.** 원인·코드 위치·재현 절차·우선순위·수정 방향이 있습니다. 사용자 응답에는 코드 위치를 나열하지 않습니다.
- 장치 외 점검 AUDIT-01~04(저장 트랜잭션·dirty 판단·터미널 문맥·종료 자동 저장)는 해결되었다. 재현 스크립트는 삭제했고 회귀 검사는 `tests/unit/desktop.test.js`와 `tests/e2e/storage.e2e.test.mjs`가 맡는다.
- 로컬 전체 모델 269개, 실제 GCC/GDB/clangd 및 ARM HAL 링크, IDE 프로젝트·파일·검색·디버그·패널, colorscheme 등록, 업데이트 UI 검사를 통과했습니다. 실제 보드 디버깅은 미검증입니다.
- [공개 v0.21.0](https://github.com/moonsyu/STM-Simulator/releases/tag/v0.21.0), 빌드/태그 `835ba6c7897f314fac2804aca51735a248dffeb4`, [전체 Windows CI](https://github.com/moonsyu/STM-Simulator/actions/runs/38700043749) 성공. 공개 EXE/ZIP 재다운로드·해시·커밋 문서 일치와 실제 공개 EXE의 113종 미리보기/기존 기능 검사를 통과했습니다. 최신 배포는 `outputs/artifact/STM-Simulator.exe`이며 상세 증거는 `docs/VERIFICATION.md`에 있습니다.

## 0.20.0 가장자리 크기 조절 (공개 완료)

- `resize-ui.js`: 선택한 장치의 네 변·네 모서리에서 실제 포인터로 크기 조절. 백분율 입력 제거, 장치 선택 목록은 위치 찾기용으로 유지합니다. Shift 비율 유지, 방향키 미세 조절, Alt+방향키 10배 간격, Esc/창 포커스 이탈 취소, 한 번의 Undo/Redo를 지원합니다.
- `geometry.js`, `resize.js`: 독립 `scaleX/scaleY`, 표면 원점 이동과 회전·비균등 변형을 공유합니다. 기존 `scale` 파일은 호환됩니다. 장착 부품은 전체 좌표 변환을 받아 핀과 구멍이 일치하고 배선 ID를 보존합니다. `project.js`가 새 좌표와 크기를 검증·저장합니다.
- 기존 10~400% 제한을 제거하고 연속 조절합니다. 수치 오류를 막는 양수 배율과 프로젝트 작업 공간 검증은 유지합니다. 실행 중에는 조절점과 편집을 비활성화합니다.
- 로컬 검사: 전체 모델 269개, 113종 실제 드래그 UI, 두 기본 표면·회전·독립 축·취소·Undo/Redo·키보드·저장 복원, 기존 외형/설정 UI 통과. `npm run test:resize:ui`가 CI에도 포함됩니다.
- 실행 파일은 `STM-Simulator.exe`, ZIP 내부 이름과 두 검증 JSON의 filename도 동일합니다. 0.19.0 이하 배포본은 0.20.0을 한 번 수동 다운로드해야 합니다. 버전만 올린 이전 이름의 호환 EXE를 별도로 배포하지 않습니다.
- [공개 v0.20.0](https://github.com/moonsyu/STM-Simulator/releases/tag/v0.20.0), 빌드/태그 `a5f1b2dd9d8939ec96f536d5ad99a4387f1bd8b4`, [Windows CI](https://github.com/moonsyu/STM-Simulator/actions/runs/38695514691) 성공. 공개 EXE/ZIP 재다운로드·해시·문서 일치와 실제 공개 EXE의 크기 조절/기존 기능 검사를 통과했습니다. 당시 배포 증거는 v0.20.0 이후 문서 커밋에서 확인할 수 있습니다. 현재 로컬 배포는 상단 최신 버전을 따릅니다.

## 0.19.0 장치 조사 적용

- `docs/device-visual-references.json`의 80항목 → `scripts/build-device-catalog.mjs` → `src/device-catalog-data.js`. 원본 사진은 배포하지 않고 독립 SVG를 사용합니다. 4자리 12핀으로 분류됐던 Adafruit 813은 도면상 14핀으로 정정했으며 내부 ID는 기존 참조 호환을 위해 유지합니다. HAT은 외부·나사·Pi 커넥터 51접점으로 구분합니다.
- `catalog-defs/render/view/model/topology/electrical/motion/buses/singlewire/peripherals`가 물리 핀, 외형, 기존 모델 투영과 새 버스 동작을 분리합니다. 기존 35종 보존 + 78개 변형 = 부품 메뉴 113항목. 보드·빵판 포함 HAL 예제 120개.
- `device-code-insertion.js` 및 `device-assistance.js`: 선언·초기화·반복 코드를 main.c에 직접 삽입, 함수별 필요한 호출까지 선택, 이전 생성 파일 이동, 재적용/사용자 수정 보호/정상 배선 보존과 단락 보완.
- `device-register-setup.js`: 레지스터 초기화·대기·SPI 송수신·I2C ACK/수신. 기존 main의 시스템 초기화는 유지합니다.
- `hal-example-search.js`: 이름·핀 수·인터페이스·실제 HAL API 검색. `wire-draft.js`: 바닥 연속 클릭 경유점, Backspace·Esc, 완료 시에만 연결 생성.
- 80개 조사 항목의 기본 예제는 회로 모델에서 실행합니다. 단선 센서는 GPIO 에지/응답, CAN은 내부 루프백, I2S는 PCM 전송, 카메라는 SCCB ID까지입니다. 카메라/SD 등 예제 범위는 `docs/DEVICE-DOCS.md`, `docs/DEVICE-CATALOG.md`에 명시합니다. 80개 모두가 완전한 주변장치 에뮬레이션이라는 주장을 해서는 안 됩니다.
- 검증: 전체 모델 260/260, 조사 80개 원본/삽입 HAL 160건 ARM 컴파일·링크, 패키지 카탈로그 UI, 단일 포터블 EXE 실행 모두 통과했습니다. `npm test`, `npm run test:catalog:ui`, `npm run test:catalog:arm`, `node scripts/portable-smoke.cjs`로 재검사합니다. ARM 검사에는 ARM GCC·STM32CubeF4가 필요합니다. 정확한 파일 해시와 한계는 `docs/VERIFICATION.md`에 있습니다.
- USART2 PA2/PA3는 HAL 초기화 후 내장 ST-LINK VCP로 하단 통신 탭에서 바로 송수신합니다. 기본 UART 예제는 부품 0개/배선 0개이며 `uart_external`과 UART 부품 Docs/4·6핀 변형은 USART1 PA9/PA10 외부 배선 연습용입니다(PA2/PA3는 SB62/SB63이 열려 헤더에 없음). 외부 입력 경로는 내장 VCP로 우회하지 않습니다.
- USART2 변경 검증: 전체 모델 260/260, UART/Docs 레지스터 예제 실제 ARM 링크 12건, 내장/외부 UART UI 통과.
- 사용자 요청에 따라 앞으로 버전 상승은 Release 게시까지 포함합니다. `AGENTS.md`와 `docs/UPDATES.md`의 게시 절차를 따릅니다. 0.18.0 보충 게시와 0.19.0 main CI 자동 게시가 완료됐습니다. 0.19.0 빌드 커밋은 `23708264e9c77671630466b3abb1d0f4b0f996e5`, CI는 `38667438539`입니다. 두 공개 버전의 EXE/ZIP 재다운로드·해시 대조와 최신 공개 EXE 실행을 통과했습니다.
- 공개 0.17.2 → 0.19.0 자동 업데이트 시험은 GitHub 비인증 API 요청 한도로 완료하지 못했습니다. 다운로드·교체 성공으로 보고하지 않습니다. API 한도 회복 후 재검사할 때 `scripts/release-update-check.cjs`를 사용하며 상세 증거는 `docs/VERIFICATION.md`에 있습니다.

## 저장소 관리 원칙

- 2026-10-15 이후 배포 EXE 이름은 `STM-Simulator.exe`로 고정합니다. 빌드·게시·검증·업데이터가 같은 이름을 사용하며, 0.19.0 이하의 이미 배포된 파일은 유지합니다. 고정 이름으로 전환되는 첫 배포본의 수동 다운로드 안내는 `docs/UPDATES.md`를 참고합니다.
- Git 작성자·커미터·푸시 인증은 `moonsyu`를 사용합니다. 2026-10-15 작성자 정정으로 커밋 11개와 태그 7개의 SHA가 바뀌었으며 소스 트리는 동일합니다. 기존 공개 실행 파일과 빌드 SHA는 보존합니다. 대응표와 설정은 `docs/GIT-IDENTITY.md` 및 `docs/commit-identity-map.json`을 참고합니다.
- 작업 저장소: 현재 Git 체크아웃, 원격 `moonsyu/STM-Simulator`, 기본 브랜치 `main`.
- 과거 버전은 **Git 커밋 이력**으로만 관리한다. 버전별 백업 폴더·이전 실행 파일·옛 검증 문서 사본을 남기지 않는다.
- 최신 배포 묶음은 `outputs/artifact/`, 최신 검증 문서는 `docs/VERIFICATION.md`, 최신 실행 증거는 `work/test-results/`에 갱신한다. 테스트가 만든 임시 프로필은 종료 후 제거한다.
- 사용자 다운로드 공간은 GitHub Releases의 Assets다. README는 프로젝트 소개·현재 기능·빌드 방법·Releases 다운로드 링크만 유지한다. 게시 요청 시 원격 README 반영과 검증한 실행 파일 업로드까지 완료한다.
- 별도 빌드 작업 폴더를 쓰면 검증이 끝난 생성물 중복과 임시 파일도 정리한다. 사용자 회로·소스·자동 저장은 생성물 정리 대상이 아니다.
- 현재 기능 및 정리 변경을 커밋한다. 원격 게시 여부는 사용자 요청에 따른다. 저장소 이름은 STM-Simulator이며 원격 URL과 문서 링크도 이 이름을 사용한다.
- `dist/`, `work/`, `outputs/`, `node_modules/`, `work/test-results/`, `.cache/`, 참고 미디어는 Git에서 제외한다.

## 0.17.2 공개 자동 업데이트 재현 검사

- 도우미를 수정한 공개 v0.17.1을 출발점으로, 공개 v0.17.2를 대상으로 검사한다. 두 버전의 실행 파일에 같은 수정이 들어가며 이 버전은 공개 버전 간 검증과 절차를 완성하는 릴리스다.
- `release-update-check.cjs`에서 수동 확인/다운로드 호출을 제거했다. 실제 앱에서 자동 확인 설정을 켜고 원본 스케줄러가 GitHub 감지·다운로드·해시 검증을 끝낼 때까지 기다린 뒤 저장 후 재시작 버튼을 누른다.
- 새 앱의 실제 asar 버전·프로세스 생존·EXE 해시·기존 코드, Jellybean/글꼴 크기·장치 크기·자동 확인 설정 보존까지 확인한다. 성공 파일은 통과했을 때만 작성한다. 게시 후 실행 결과와 증거 URL은 해당 릴리스의 UPDATE-VERIFICATION.json/md를 기준으로 확인한다.
- 실제 실행 결과(2026-10-14 10:15:51 UTC): 공개 v0.17.1→v0.17.2 자동 업데이트 통과. 새 EXE SHA-256은 `f0f2c55b90ea6e8894b92c672d9ae26febb74090cf524494265da88a735d6479`. 도우미가 실행한 새 main의 asar 버전 0.17.2와 실행 유지, 재열기 후 코드·글꼴 17·보드 125%·Jellybean·자동 설정 보존을 확인했다. [공개 검증 JSON](https://github.com/moonsyu/STM-Simulator/releases/download/v0.17.2/UPDATE-VERIFICATION.json), [검증 설명](https://github.com/moonsyu/STM-Simulator/releases/download/v0.17.2/UPDATE-VERIFICATION.md)을 업로드하고 다시 내려받아 일치를 확인했다.
- 공개 EXE 빌드/태그 커밋 `fa56d116be7b2f39f25f53ee541e9ee69767c4ec`, 태그 CI `38547037000` 성공. 게시 뒤 main에는 이 검증 기록과 시험의 비동기 대기 처리만 보완했다. 앱 런타임 소스와 패키지 버전은 공개 태그와 동일하다.

## 0.17.1 업데이트 GUI 실행 수정

- 실제 공개 v0.16.1→v0.17.0 검사에서 다운로드/해시 검증 뒤 `spawn EPERM`으로 교체 도우미 시작에 실패했다. Node 콘솔의 교체 시험만으로 실제 패키징 GUI 경로를 보장할 수 없었다. 기존 앱/코드는 유지됐다.
- `desktop/start-update.ps1`을 추가하고 중첩 인코딩 명령 대신 `-File`과 JSON 구성 파일로 도우미를 시작한다. 기존 독립 숨김 콘솔과 준비 확인, 해시 검증, 원자적 교체/복원은 유지한다.
- `scripts/update-gui-helper-check.cjs`는 실제 Electron main에서 긴 한글/특수문자 경로로 도우미를 실행하고 GUI 부모 종료 뒤 교체·재실행을 확인한다. CI의 패키지 생성 후/게시 전 검사로 추가했다.
- 0.16.1~0.17.0에서 해당 오류가 발생하면 수정된 최신 EXE를 한 번 직접 다운로드해야 한다. 최종 공개 버전 간 업그레이드 결과는 릴리스 UPDATE-VERIFICATION.json을 확인한다.

## 0.17.0 장치 크기와 IDE 설정

- 사용자가 GitHub 푸시·릴리스 게시와 공개 EXE의 실제 자동 업데이트 검증을 승인했다. 먼저 v0.16.1을 게시하고 공개 EXE/매니페스트/커밋을 검증했다. v0.16.0의 첫 CI 실패 원인은 1024px 창에서 `.edition` 규칙이 업데이트 버튼을 숨기는 것이었으며, `#app-update` 규칙과 좁은 창 검사로 수정했다.
- `geometry.js`, `resize.js`: 당시 부품 `scale`, 루트 `surfaces.board/breadboard.scale`의 10~400% 범위였으며, 0.20.0에서 독립 축 연속 조절로 대체했습니다. 보드·구멍·단자·배선·검색 강조가 같은 좌표를 쓴다. 보드/빵판 확대 시 그 표면에 모든 다리가 연결된 부품도 위치와 배율을 따른다. 개별 장착 부품은 연결점을 유지한다. 잘못된 복합 확대는 원자적으로 거부한다.
- `resize-ui.js`: 시뮬레이터 위 장치 목록·백분율·100% 복원. 루트 표면과 모든 35종 부품을 지원하고 실행 중에는 잠근다. 회로 파일에 저장하고 실행 취소·재실행, 추가 빵판 이동·회전·복사와 결합한다.
- `ide-preferences.js`, `ide-settings-ui.js`, `preferences.css`, `code-editor.js`: 기본 Jellybean/STM Light와 사용자 테마, 코드·UI·터미널 글꼴/크기·줄 높이·들여쓰기·줄 바꿈·줄 번호·미니맵·괄호색·구문/강조색. 테마 복사/이름/편집/삭제/초기화 및 JSON 가져오기/내보내기. 회로와 독립적인 프로필 키 `stm32lab.idePreferences.v1`에 저장한다. 코드 패널 설정 탭과 Ctrl+,로 연다.
- 설정 내보내기는 검증된 JSON을 Electron 저장 대화상자로 저장한다. 사용자 테마/글꼴 입력은 제한된 색상·문자·범위만 허용한다. 장치 온도·회전·기본 물성은 기존 속성/측정에 남긴다.
- 검증 명령: `node --test tests/appearance.test.js`, `npm run test:appearance:ui`, 기존 전체 모델/UI. 실제 공개 업데이트 검사는 `scripts/release-update-check.cjs`이며 네트워크/업데이트 main IPC를 대체하지 않는다. 공개 EXE 다운로드·업데이트·교체·도우미 재실행·새 asar 버전·소스 보존을 확인한다. 결과는 해당 릴리스의 `UPDATE-VERIFICATION.json`과 로컬 `work/test-results/release-update-proof.json`을 확인한다.

## 0.16.0 포터블 자동 업데이트

- `desktop/updater.cjs`: 고정 GitHub 공개 저장소의 정식 릴리스, 버전·업로드 완료·SHA-256 매니페스트 검증, 자동 확인/다운로드, 진행률, 설정 저장. 시작 8초 후, 실행 중 30분 간격, 창 포커스(`browser-window-focus`)·절전 해제(`powerMonitor` resume) 때 `wake()`로 10분 경과 시 확인. 다운로드 완료 후 사용자가 재시작을 선택한다.
- `desktop/apply-update.ps1`: 별도 숨김 프로세스가 현재 앱 종료와 포터블 EXE 잠금 해제를 기다려 원본 백업/원자적 교체/재실행. 시작 실패 시 복원 시도. 준비 확인을 받아야 앱을 종료한다. `detached:true` PowerShell은 연결 끊긴 Windows 세션에서 명령을 실행하지 않고 종료하며, 일반 자식은 부모 종료 시 함께 종료되는 현상이 재현되어 `Start-Process -WindowStyle Hidden` 부트스트랩으로 독립 실행한다.
- `src/update-ui.js`: 상태·자동 확인 설정·수동 확인/다운로드·저장 후 재시작. `src/app.js`는 설치 요청 직전 현재 회로/전체 코드를 동기식 자동 저장하고 열린 폴더에도 저장한다. 실패 시 앱을 닫지 않는다. 기존 사용자 프로필을 유지한다.
- `build:artifact`가 `update-manifest.json`을 실제 EXE에서 생성한다. CI는 `main`에서 빌드만 수행하고 `v<package.version>` 태그에서 검증된 같은 실행의 산출물로 초안 릴리스를 만든 뒤 모든 파일을 업로드하고 공개한다. 기존 릴리스는 덮어쓰지 않는다.
- 사용법·제한·구조·배포/검증 명령은 [UPDATES.md](docs/UPDATES.md). 기존 0.15.2 이하 사용자는 처음 한 번 새 EXE를 직접 받아야 한다. 설치형 NSIS로 전환하지 않았다.
- 태그 게시 CI는 v0.16.1에서 성공했으며 공개 EXE의 해시·빌드 커밋을 다시 검증했다. 공개된 두 버전의 실제 업그레이드 증거는 위 검증 스크립트와 릴리스 첨부 검증 JSON을 기준으로 확인한다.
- 검증: 전체 모델 209개와 기존 UI 15개 스크립트, 업데이트 UI, 실제 Windows 잠금/교체/복원/부모 종료 후 재실행, 실제 포터블 EXE의 업데이트 활성화·설정 저장·공개 GitHub 확인이 통과했다. [VERIFICATION.md](docs/VERIFICATION.md)에 로컬 EXE 해시와 증거를 기록했다.

## 0.15.2 CubeMX 활성화 초기값

- 사용자가 원한 기준은 CubeMX에서 TIM을 켰을 때 채워지는 설정이다. [MCU-DEFAULTS.md](docs/MCU-DEFAULTS.md)에 근거와 모델 범위를 정리했다.
- 새 MCU: HSI 16 MHz, GPIO 미할당, 주변장치/NVIC 비활성. TIM PSC=0, TIM2/5 ARR=4294967295, TIM3/4 ARR=65535, PWM Pulse=0. 공통 정의는 `src/mcu-defaults.js`다.
- Pinout, 검증기, 누락 `.ioc` 필드, 생성 HAL 코드에 동일한 초기값을 적용한다. 기존 파일의 명시적 ARR=0과 사용자 코드, HAL 예제 84 MHz 설정은 보존한다.
- 32비트 ARR 기본값에서 HAL PWM의 1 Hz 미만 주파수를 허용한다. 스케치 API 1~2000 Hz와 HAL PWM 상한은 유지한다. Pulse=0 출력은 LOW이며 nonzero Pulse는 긴 주기의 에지를 예약한다.
- 명시적 ARR=0은 카운터 정지·IRQ 취소·PWM 정적 출력, 재설정 시 카운트 재개를 유지한다.
- 검증: `tests/mcu-defaults.test.js`, `scripts/mcu-defaults-smoke.cjs`, 전체 모델 검사, 기본 TIM 네 개를 포함한 실제 ARM GCC 빌드. 최신 결과와 배포 해시는 `docs/VERIFICATION.md`를 확인한다.

## 0.15.0 실제 IDE 인계

- `desktop/native-build.cjs`: GCC/g++ 실행·Debug/Release·ST HAL/CMSIS/F446 startup/링커·ELF/BIN/HEX/MAP/EXE·SHA-256·오류 파싱. 빌드마다 독립 디렉터리를 만들어 이전 결과를 잘못 실행하지 않는다.
- `desktop/gdb-mi.cjs`: 실제 GDB/MI 파서 및 프로세스, 로컬/ARM remote, 중단점/step/continue/interrupt/프레임/변수/감시식/레지스터/메모리. 감시식 부작용과 GDB 자동 로드를 차단한다.
- `desktop/clangd.cjs`: stdio JSON-RPC와 live source overlay. `desktop/native-ide.cjs`: 생명주기, 캐시, 빌드 취소, OpenOCD, 프로그램 stdin/stdout, 명령 터미널. 경로·명령은 renderer가 직접 프로세스로 실행하지 않고 IPC를 통해 검증한다.
- `src/native-ide-ui.js`와 Monaco 어댑터: 대상 선택, 도구 설정, 빌드 결과, GDB UI, clangd, 터미널. 기존 회로 시뮬레이터의 실행기는 보존했다.
- 도구 설정은 앱 데이터의 `native-tools.json`, GDB 서버 연결은 로컬 `stm32lab.debugConnection`, 실행 대상/구성은 회로 `ide.native`에 저장한다. 기존 문서는 기본 simulator로 열린다.
- 외부 도구는 EXE에 포함하지 않는다. 설치 헬퍼는 `scripts/setup-native-tools.ps1`; SHA-256 및 ST SDK 커밋을 고정했다. 기본 `%LOCALAPPDATA%/STM-Simulator-Tools`는 자동 검색한다. Windows GCC/GDB는 MSYS2/PATH에서 검색한다. SDK와 GCC는 영문 경로; 사용자 프로젝트는 한글 경로 가능.
- 빌드 작업 폴더와 언어 서버 소스 스냅샷은 앱 데이터 또는 설정한 영문 빌드 작업 폴더에 남는다. 사용자 파일과 분리하며 자동으로 재귀 삭제하지 않는다.
- 실제 Windows GCC/GDB/clangd, ARM GCC/ST HAL, ARM GDB 원격 검증(QEMU STM32F405 Cortex-M4)을 수행했다. QEMU는 Cortex-M4 코어의 대조 검증 도구이며, 제품의 F446 에뮬레이터는 0.26.0의 `src/emu`다. 연결된 ST-LINK는 확인되지 않아 실물 플래시·디버그는 검증하지 않았다.
- 검증 명령은 아래 "개발과 검증"을 따른다(0.26.0에서 `test:ui`·`test:native` 계열 스크립트는 `npm run test:e2e`, `npm run test:toolchain`으로 대체).
- IDE 구현은 0.15.0에서 추가했다. 게시할 때는 main과 릴리즈 태그, 성공한 Actions 빌드의 커밋을 일치시키고 다운로드 자산의 해시를 확인한다. 원격 게시 증거는 `work/test-results/release-proof.json`에 기록한다.

## 현재 구현

- 장치 외형 조사(2026-10-14): [DEVICE-VISUAL-REFERENCES.md](docs/DEVICE-VISUAL-REFERENCES.md), [사진·핀 수 검색 자료집](docs/device-reference-gallery.html), 원본 `docs/device-visual-references.json`. 현재 부품 35종 전부를 80개 외형·핀 구성과 연결하고 MCU 내부 기능 24분류를 별도로 정리했다. 핀 수는 주요 외부 접점 기준이며 제어/부하/중복 커넥터·점퍼를 나눠 기록한다. 메모리 패키지와 7세그먼트 일부는 사진 대신 제조사 외형도를 연결한다. 사진은 원본 URL이며 앱 배포 자산에 포함하지 않는다. `node scripts/build-device-reference.mjs`로 현재 소스의 35종과 단자 일치를 확인하고 문서·HTML을 다시 생성한다. 실제 부품 추가 시 이 자료의 시뮬레이터 단순화·공통극·통신 방식 차이를 먼저 확인한다. 자료집 검증: 현재 소스 35종·단자 대조, 2/3핀 필터·LCD 4/16핀 구분·검색·표 전환·390px 모바일 표시, 사진 73항목 로드 및 제조사 도면 7항목 연결을 확인했다. 실행 증거는 `work/test-results/device-reference-check.json`과 `device-reference-*.png`다.

- VS Code형 작업 화면(활동 바·사이드바·편집기 그룹·하단 패널·속성 패널·상태 표시줄·명령 팔레트). 경계선 크기 조절, 코드/회로 위치 바꾸기·분할 방향·최대화, 배치는 `stm32lab.shellLayout.v1`에 저장한다.
- 폴더 프로젝트 생성·열기·저장, C/H 추가·이름 변경·삭제와 include 갱신, 외부 파일 변경 시 덮어쓰기 거부. 기존 `.stm32lab`과 프로필은 유지한다. 자동 복구된 프로젝트는 폴더 연결 없이 복구하므로 원래 폴더를 다시 열어야 한다.
- Monaco 0.58.0 로컬 번들: 구문 강조·기본 완성·함수 정의 찾기·다중 커서·접기. ARM/Windows 대상에 clangd의 의미 분석·완성·호버·정의/참조·인수 안내·서식 정리를 연결한다. `npm ci`의 postinstall과 빌드에서 `src/generated/`를 생성한다. 이 폴더는 Git에 넣지 않는다.
- 지원 소스 빌드·원본 파일 오류 위치, 중단점·일시정지·step into/over/out·변수·호출 스택·읽기 전용 감시식. 인터럽트 콜백은 우선순위 선점이 가능한 별도 실행 문맥이며 콜백 내부 중단점·호출 스택을 지원한다. 실행 대상이 ARM/Windows일 때는 실제 GCC 및 GDB를 사용한다. 사용자 사용법·한계는 [IDE 문서](docs/IDE.md).

- 보드 커넥터 108개, 빵판 400홀, GPIO 별칭, 배선 10색, 부품 35종과 45도 회전·구멍 장착·속성/측정.
- DC/RC 회로 모델, GPIO·ADC·PWM, USER 버튼/LD2, LED·센서·LCD·UART/I²C/SPI, 파형 및 CSV.
- 스케치 함수·배열·구조체·포인터·타이머·IRQ·DMA와 실행 한도. 지원 API는 [스케치 API](docs/SKETCH-API.md)에 정리한다.
- `.ioc`, `main.c`, 사용자 `.c/.h`, Cube 프로젝트 폴더 가져오기. Pinout GPIO/EXTI·주변장치·NVIC 및 HAL 코드 생성.
- F446RE LQFP64의 USART1/2/3/6, UART4/5 실제 TX/RX·AF7/8. 자동 배정·대체 핀·충돌 방지·독립 송수신/IRQ. I2C1/SPI1/ADC1/TIM2·3·4·5도 지원.
- 새 프로젝트 마법사는 이름·보드·빈 HAL/예제 템플릿·상위 폴더를 선택한다. HAL 예제 32개를 선택하면 확인 창 없이 코드·핀·부품·배선·계산 설정을 즉시 교체하며 사용자가 정한 회로 이름은 유지한다. Undo/Redo로 복구할 수 있다. 별도 시리얼/스케치 예제 메뉴는 없다.
- printf/puts는 UART 배선 없이 로그에 출력한다. HAL UART TX/RX는 포트·방향별로 표시한다. 실제 수신은 전원·배선·baud 조건을 검사한다. ADC 배열은 polling, 초음파는 HAL GPIO와 TIM2 카운터 모델을 사용한다.
- 부품 검색창에서 이름·종류로 찾고, 비어 있으면 35종 전체를 세로 스크롤 목록에 표시한다.
- 배선은 선택 모드에서 빵판 구멍보다 우선한다. 배선 도구(W) 또는 연결 중에는 구멍을 선택할 수 있다. F5는 편집기에서도 실행/정지하며 열린 대화상자와 키 반복에는 실행하지 않는다.
- 앱 창·작업 표시줄·Windows EXE·웹 파비콘에는 전용 칩/신호 아이콘을 사용한다. 아이콘 재생성은 `npm run build:icon`, EXE 리소스 편집은 `signExecutable:false`로 유지한다.
- 상단바는 아이보리·초록색이며 S 아이콘은 제거했다. SVG 보드 그림의 모델명만 제거했다. 핀·헤더·기능 표시는 유지한다.
- 보드 검색/선택은 현재 NUCLEO-F446RE 한 종류만 제공한다. 기본 프로젝트와 코드·회로·핀·소스·계산 설정을 비교해 초기화 경고를 판단하므로 저장해도 경고가 유지되고 Undo로 기본 상태가 되면 경고하지 않는다.
- 추가 빵판은 components의 breadboard 타입으로 최대 8개. 고정 기본 빵판은 기존 사용자 파일 호환을 위해 유지한다. 추가 빵판의 구멍/버스 ID는 breadboard:<id>: 접두사로 분리하며 이동/회전 시 장착 부품도 변환한다. 삭제 시 해당 구멍의 배선과 장착 연결만 제거한다.
- 확장 14종: LDR, NTC, SHT31, MPU6050, PIR, SSD1306 OLED, ST7735 TFT, MAX7219, RC 서보, DC 모터/드라이버, 4상 스테퍼/드라이버, 릴레이, 조이스틱, 인코더. 각 HAL 예제와 전원·배선·프로토콜 조건 검사가 있다. 세부 명령 범위와 기계 모델 한계는 HAL-API 문서를 따른다.
- Ctrl+F로 현재 소스에서 문자 그대로 검색하고 Ctrl+R로 단일/전체 치환한다. 치환은 파일 크기 제한과 프로젝트 Undo/Redo·저장을 따르며 실행 중에는 검색만 가능하다.
- 배선 선택 시 SVG 선을 보존해 실제 더블클릭 이벤트를 유지한다. 꺾임점 크기는 화면 확대율에 맞추고 끌기는 누른 위치의 이동량을 적용한다.
- 회로 시뮬레이터의 HAL은 지원 API를 회로에 연결하는 소스 해석 모델이다. 실제 ST HAL로 빌드한 ARM ELF는 펌웨어 에뮬레이터(`src/emu`, `src/firmware-session.js`)가 Cortex-M4 명령어와 STM32F446 레지스터 단위로 실행해 같은 회로 모델에 연결한다. 세부 범위는 [HAL API](docs/HAL-API.md)와 [EMULATOR.md](docs/architecture/EMULATOR.md)를 따른다.

- 배선 꺾임점 추가/드래그/삭제/자동 정렬, Shift 다중 선택과 Ctrl+C/V, 연결망 강조, 클릭 가능한 회로 진단을 제공한다. 원본 빵판을 제외하고 부품만 복사할 때도 부품 사이의 전기적 연결을 배선으로 보존한다.
- 생성 main.c는 HSI PLL 클록과 정식 HAL 초기화를 포함하며 동일 Cube 환경으로 이식한다. `main.c 저장` IPC 및 ARM GCC/ST HAL 컴파일·링크 검사 스크립트가 있다. 실제 보드 실행은 별도이며 printf는 SWV 포트 0, nano float는 링크 옵션이 필요하다.
- TIM2/5 32비트, TIM3/4 16비트; 독립 base/IT/PWM, 입력 캡처, 엔코더. 새 HAL 회로 예제 3개가 있다. 필터 0, 내부 클록, 카운터 up/encoder 모델 범위를 문서화했다.

- 수동 부저(`passive_buzzer`)는 실제 두 단자 사이의 PWM·GPIO 전이를 측정해 20~2000 Hz 음높이와 듀티를 표시한다. DC·0/100% 듀티는 무음이며, HAL PWM 멜로디 예제가 회로·핀·파형을 함께 설정한다. 부저별 Web Audio 음원을 분리해 서로 다른 음높이를 동시에 출력한다.

- L298N 듀얼 드라이버·별도 2핀 DC 모터·6~24 V 외부 전원 및 2채널 HAL 예제 추가. 전원·출력은 회로 엔진에서 계산하며 PWM 순간 제어와 제동/자유 정지 속도 모델 적용. `src/l298n*.js`, `tests/l298n.test.js`, `scripts/l298n-smoke.cjs` 참고.

## 모듈 구조(60번)

나눈 규칙이다. 새 코드도 이 규칙으로 넣는다.

- **화면 JS**: 기능마다 `src/<기능>.js` 하나와 `src/<기능>/` 폴더가 짝이다. 밖에서는 `<기능>.js`만 부르고, 폴더 안의 파일은 그 기능끼리만 쓴다.
  - 화면을 만드는 기능(shell, ide-ui, native-ide-ui, code-editor, pinout-ui, ra-pinout-ui)은 폴더의 파일마다 `setupX(ide)` 함수를 내보낸다. 부모가 공용 객체 하나(상태와 서로 부르는 함수)를 만들어 차례로 넘긴다. 다른 파일이 부를 함수는 그 객체에 붙인다.
  - 클래스(`firmware-session.js`)는 역할별 메서드 묶음을 폴더에 두고 `Object.assign(Class.prototype, …)`로 합친다.
- **app.js**: 시작 순서와 이벤트 연결만 한다. 편집기·모니터 같은 공용 객체는 `src/app-ui.js`의 `ui`에 있고, `app-*.js`는 `app.js`를 부르지 않는다. 상태는 `app-state.js`.
  - `app-examples`·`app-view`·`app-run`·`app-editor`·`app-core`·`app-canvas`는 서로를 부른다(예제를 열면 화면을 그리고 실행을 멈춘다). 부르는 시점이 모두 시작 뒤라 읽는 순서에 문제가 없다.
- **Rust(`rust/stm-core/src`)**: 큰 모듈은 `x.rs`와 `x/` 폴더로 되어 있다. `x.rs`에는 공용 함수와 시험이 있고 폴더의 이름을 다시 내보내므로, 밖에서는 `crate::x::이름`으로 부른다. 폴더 안에서 서로 쓰는 것은 `pub(super)`다.
- **값 처리**: 자바스크립트와 같은 결과를 내야 하는 판정·숫자 변환은 `jsval.rs`에만 둔다. 새로 복사하지 않는다.

| 짝 | 폴더의 파일 |
|---|---|
| `src/shell.js` | views, layout, mount, dock, panes, commands, palette, keys, activity-bar, settings-dialog, icons |
| `src/ide-ui.js` + `src/ide/` | chrome, source-edits, assistance, project-tree, source-tabs, outline, debug-view, source-dialog, new-project |
| `src/native-ide-ui.js` + `src/native/` | chrome, boards, run-target-menu, language, tools, debug-view, file-names |
| `src/code-editor.js` | completion, files, language-service |
| `src/pinout-ui.js` + `src/pinout/` | fields, pin-settings, nvic-dma, peripheral-cards |
| `src/ra-pinout-ui.js` + `src/ra-pinout/` | names, channel-stacks, stacks-tab, pinless-stacks, transfer-stacks, other-tabs |
| `src/firmware-session.js` + `src/firmware/` | environment, circuit-side, serial-lines, bus-adapters, debugging |
| `raconfig.rs` | values, tables, names, rates, validate, queries |
| `ragen.rs` | instances, texts, files |
| `mcu.rs` | reading, families, nvic, adc, dac, watchdogs, rtc, calls |
| `project.rs` | reading, tables, checks, starting, earlier, validate |
| `circuit.rs` | nets, l298n, branches, solve, kept |
| `air.rs` | hub, bluetooth, wifi, network, internet, outside, status, commands, exports |
| `cparse.rs` | numbers, tokens, parser |
| `docs_regions.rs` | regions, matchers, anchors, install |
| `halgen.rs` | clock_config, dma, main_c, peripherals, callbacks |

## 코드 지도

| 파일 | 담당 |
|---|---|
| `src/circuit-edit.js`, `src/circuit-diagnostics.js` | 배선 경로·복사·연결망·문제 위치 |
| `src/timer-config.js`, `src/hal-timers.js`, `src/timer-examples.js` | 실제 타이머 AF·카운터/캡처/엔코더·HAL 회로 예제 |
| `src/hal-generator.js`, `tests/toolchain/` | 이식 가능한 main.c 생성·ST HAL ARM 빌드 후 에뮬레이터 실행 검증 |
| `src/pins.js`, `src/components.js`, `src/placement.js` | 핀·부품·다리·별칭·구멍 장착 |
| `src/boards.js`, `src/board-picker.js` | 보드 카탈로그·검색·초기화 확인 |
| `src/app.js`, `src/app-*.js`, `src/app-state.js`, `src/common.js` | 시작 연결, 기능별 모듈, 공유 상태, 공통 함수 |
| `src/rpi-python.js` | 라즈베리파이 main.py Python 해석기·보드 드라이버 |
| `src/breadboards.js` | 추가 빵판 이동·회전·삭제와 연결 보존 |
| `src/part-library.js` | 전체 부품 카탈로그·한글/영문 검색 |
| `src/project.js`, `src/hal-examples.js`, `rust/stm-core/src/data/examples`, `rust/stm-core/src/examples` | 빈 HAL 프로젝트·파일 검증·HAL 예제 코드/회로 |
| `src/parser.js`, `src/runtime.js`, `src/program.js` | 문법·실행기·API 진입점 |
| `src/mcu-config.js`, `src/serial-config.js` | MCU 설정·IOC·HAL 생성·실제 직렬 핀맵 |
| `src/hal-source.js`, `src/hal.js`, `src/hal-stdio.js`, `src/firmware-import.js` | HAL 소스/전처리·호환 API·printf·가져오기 |
| `src/session.js`, `src/engine.js` | 실행기/회로 연결·DC/RC 계산 |
| `src/lcd.js`, `src/buses.js`, `src/sensors.js` | 부품·버스 모델 |
| `src/wireless.js`, `rust/stm-core/src/data/examples` | HC-05·HC-06·ESP-01 모델·허브와 예제 |
| `src/device-defs.js`, `src/device-buses.js`, `src/device-motion.js` | 확장 센서·화면·구동·입력 모델과 핀 구성 |
| `src/device-examples.js`, `src/device-ui.js` | 확장 14종 HAL 회로/코드, 속성·실시간 픽셀/회전 표시 |
| `src/passive-buzzer.js`, `src/passive-buzzer-example.js`, `src/buzzer-audio.js` | 수동 부저 파형 측정·HAL 멜로디·부저별 음향 |
| `src/trace.js`, `src/monitor.js` | 파형·통신·로그 |
| `src/editor-search.js` | 현재 소스 찾기·바꾸기와 검색 패널 |
| `src/app.js`, `src/pinout-ui.js`, `src/pinout/`, `src/ra-pinout-ui.js`, `src/ra-pinout/` | 편집/실행·핀 설정 |
| `src/ide-ui.js`, `src/ide/`, `src/code-editor.js`, `src/code-editor/`, `src/native-ide-ui.js`, `src/native/`, `src/ide.css` | IDE 도구·프로젝트 UI·Monaco 연결 |
| `src/shell.js`, `src/shell/`, `src/shell.css` | VS Code형 작업 화면·메뉴·명령 팔레트·배치 저장 |
| `src/logic-analyzer.js`, `src/signals.js`, `src/part-media-ui.js` | 로직 분석기·선로 잡음·카메라/SD 속성 |
| `src/emu/`, `src/emu/stm32f446/`, `src/firmware-session.js`, `src/firmware/` | Cortex-M4 에뮬레이터·STM32F446 주변장치·회로 연동 |
| `src/hal-nvic.js`, `src/hal-dma.js`, `src/hal-usart.js`, `src/hal-dcmi.js`, `src/hal-storage.js` | 인터프리터 NVIC 선점·DMA·USART 동기·카메라·SD |
| `src/debug-tools.js`, `src/parser.js`, `src/runtime.js`, `src/hal-source.js` | 소스 위치·실행 중단·변수·감시식 |
| `src/source-files.js`, `rust/stm-desktop/src/workspace.rs` | C/H 파일 편집·폴더 저장·충돌 방지 |
| `scripts/build-editor.mjs` | 로컬 편집기 번들 |
| `src/render.js`, `src/part-render.js`, `src/part-controls.js` | SVG·부품 속성/측정 |
| `rust/app`, `rust/stm-desktop`, `desktop/` | 창(Tauri)·데스크톱 로직(파일·빌드·디버그·업데이트)·아이콘과 도구 목록 |
| `tests/unit`, `tests/interp`, `tests/emu`, `tests/firmware`, `tests/e2e`, `tests/toolchain`, `tests/release` | 모델·에뮬레이터·실제 앱 창·ARM 빌드·EXE 검증 |
| `.github/workflows/build-windows.yml` | 병렬 작업: checks(정적 검사·단위·업데이트 도우미), firmware(ST HAL 예제 ARM 빌드·에뮬레이터), esp32(Arduino CLI 스케치, `.cache/arduino` 캐시), e2e 2묶음(측정한 시간으로 나눈 파일 목록, 2묶음은 나머지 전부), package(포터블 EXE·패키지 검사·Artifact) → 모두 통과하면 release |
| `.github/actions/arm-toolchain` | ARM GCC 14.2.1과 STM32CubeF4/F1 드라이버 설치(firmware, e2e가 함께 씀) |

GPIO 변경 전 `beforeChange`로 이전 출력의 시간 구간을 적분하고, 변경 후 `changed`로 같은 시점의 회로를 다시 계산한다. 같은 시간의 재측정에서 커패시터를 다시 충전하면 안 된다.

## 데이터와 실행 규칙

- appId `local.stm32.circuitlab`, 사용자 데이터 폴더 `STM32 Circuit Lab`, 확장자 `.stm32lab`, JSON format `stm32-circuit-lab`, 스키마 version 2를 유지한다.
- 자동 저장 키 `stm32lab.project.v2`와 v1 읽기 지원은 사용자 회로 보존을 위한 현재 기능이다. 새 기본값을 이유로 기존 자동 저장 회로를 덮어쓰지 않는다.
- `tests/fixtures/emu`, `tests/fixtures/firmware`는 에뮬레이터 검증용 사전 빌드 ELF와 회로다(`npm run build:fixtures`로 재생성). 앱에서 가져오지 않으며 EXE에 포함하지 않는다. 제공 HAL 예제는 `rust/stm-core/src/data/examples`의 자료로 `rust/stm-core/src/examples`가 구성한다.
- `simulation`, `mcu`, `firmware`, `ide`는 선택적 필드다. `ide`는 검증된 소스 파일별 중단점과 감시식을 저장한다. main.c는 `project.code`, 보조 소스는 `firmware.files`에 저장한다.
- 두 핀 부품의 `attachA/attachB`와 다핀 `attachments`는 헬퍼로 처리한다.
- 화면은 `rust/app/src/page.js`가 여는 요청만 부른다. 파일·프로그램을 다루는 일은 `rust/stm-desktop`에 둔다.
- UI 테스트는 `CIRCUIT_LAB_TEST_PROFILE`로 분리한다. 실제 사용자의 자동 저장 폴더는 건드리지 않는다.

## 개발과 검증

Node.js 24 계열, Rust 1.100.0(`rust/rust-toolchain.toml`), Tauri 2.13.1, Playwright 1.65.2. 의존성은 lockfile을 따른다.

```powershell
npm ci
npm run build:desktop    # 시험이 부르는 데스크톱 로직(rust/stm-desktop)
npm start                # 앱을 빌드해 켠다
npm test                 # unit + interp + emu + firmware
npm run test:e2e         # 실제 앱 창(npm run build:app 뒤에)
npm run test:toolchain   # ARM_GCC, STM32CUBE_F4_ROOT 필요 (EXAMPLES로 범위 지정)
npm run build
npm run build:artifact
npm run test:release     # Windows: 패키지 앱·업데이트 도우미·포터블 EXE
```

`npm run build:artifact`는 `scripts/clean-build.cjs`로 이전 EXE와 배포 묶음을 먼저 정리한다. 실행 파일이 잠겼으면 아무 파일도 지우기 전에 중단하고 앱 종료를 안내한다. 패키지 검사에는 Monaco 라이선스 원문과 참고 자료 제외 검증이 포함된다.

Windows CI는 `npm test` → ARM GCC(xPack)·ST HAL 드라이버 설치 후 대표 예제 빌드·에뮬레이터 실행 → E2E → 업데이트 도우미 → EXE 빌드·패키지 검증 순서로 실행한다. 실패한 실행의 로그는 Actions의 `Windows-test-diagnostics`에 14일 보관한다. `main` 푸시 후에는 해당 커밋의 GitHub Actions 결과까지 확인한다. E2E는 `CIRCUIT_LAB_TEST_PROFILE`로 사용자 프로필과 분리하고, 파일 대화상자는 main 프로세스의 `dialog`를 스텁한다. 현재 검증 결과와 한계는 [VERIFICATION.md](docs/VERIFICATION.md)를 확인한다.

## 권리와 모델 범위

저장소는 2026-09-16 소유자 요청으로 Public으로 전환했으며 [저작권 검토](docs/COPYRIGHT-REVIEW.md)와 [제3자 고지](THIRD_PARTY_NOTICES.md)를 유지한다. ST 드라이버/CubeMX XML, 참고 사진·참고 자료에 기반한 생성 이미지를 앱에 넣지 않는다. 자체 앱 아이콘은 desktop/icons에 두며 제작 정보는 docs/APP-ICON.md에 기록한다. 프로젝트 전체에 라이선스를 임의로 부여하지 않는다. README에 권리 관련 문제 또는 법적 문제가 확인되면 저장소를 삭제 조치한다는 안내를 유지한다.

회로 시뮬레이터 대상은 NVIC 선점, HAL DMA, 동기식 USART, 비트 단위 통신 파형/노이즈, 카메라 DCMI, SD 카드/FatFs를 지원한다([HAL API](docs/HAL-API.md)). MCU UART 간 직접 배선 전송, 전체 C/C++·CPU·레지스터 재현은 미지원이다. 모델을 정밀 하드웨어 에뮬레이션으로 설명하지 않는다.

다음 작업은 Git 상태와 이 문서, README/API 문서를 확인한 뒤 사용자 요청 범위에서 진행한다. 변경에 맞는 검증을 수행하고 현재 문서만 갱신한다.

## 0.18.0 장치 Docs와 colorscheme 등록

- 로컬 구현 0.18.0, 최신 공개 릴리스는 0.17.2다. 이번 변경은 아직 원격으로 게시하지 않았다.
- `basic-hal-examples.js`: 누락된 7종을 추가하여 HAL 예제 39개. LCD 실제 4비트 초기화/문자, RGB/7세그먼트 각각 직렬 저항, ADC/스위치/능동 부저/다이오드 회로를 검증한다.
- `device-docs-data.js`, `device-docs-ui.js`, `device-docs.css`: 35종 부품 + 보드/빵판의 개요·핀 연결표·HAL 호출·레지스터 예제. 선택 장치가 바뀌면 Docs도 전환한다.
- `device-assistance.js`, `c-source-edit.js`: 현재 사용자 소스를 보존해 stm_device_docs.c/.h와 main 초기화/반복 호출을 연결한다. 함수 버튼은 해당 함수를 사용하는 장치 예제와 의존성을 함께 적용한다. 정상 연결 보존, 부족한 부품/선 추가, 선택 주변 오접속 분리, GPIO/ADC/타이머/UART 배정, I2C 주소 충돌 거부, 생성 소스 편집 보호, 저장/재적용 멱등성, 원자적 실행 취소를 지원한다.
- Bare-metal 버튼은 HAL 초기화 + 직접 레지스터 동작의 학습 예제이며 ARM 대상으로 전환한다. 전체 HAL을 제거한 드라이버나 가상 ARM CPU 실행이 아니다. SPI/I2C 항목은 상태 레지스터 관찰이다. docs/DEVICE-DOCS.md에 동작 범위와 제약을 기록했다.
- Jellybeans는 직접 지정 팔레트 대신 Git 원본(ef83bf4) 기반 변환·등록으로 변경했다. 원본·SHA-256·MIT 헤더는 src/themes/jellybeans에 포함하며 원본 .vim은 Git 줄 끝 변환을 금지한다.
- `colorscheme.js`: 데이터 전용 Monaco/VS Code JSON, 정적 Vim import. 동적 Vimscript는 실행하지 않는다. 원본 규칙·이탤릭체·세부 토큰·출처를 보존하고 사용자 색상 수정과 기존 설정 마이그레이션을 지원한다.
- 설정의 Colorscheme 등록 / 테마 JSON 내보내기와 기존 설정 전체 가져오기는 별도 동작이다.
- 검증 증거: work/test-results/device-docs-arm.json(118개 ARM 컴파일·링크), device-docs-arm-followup.json(추가 10개), device-docs-smoke.json, colorscheme-smoke.json, docs-full-tests.log. 최종 결과는 docs/VERIFICATION.md를 확인한다.

- 최종 결과: 모델 235/235, 기존 UI 15종, 새 UI 2종과 패키징 앱의 새 UI 2종 모두 통과. 로컬 포터블 EXE 0.18.0 생성 및 asar/라이선스/소스 일치 검증 완료. 런타임 커밋 82a7454, EXE SHA-256 c76f5881759b8f4619a9fe8352af267c654c4b5b95f30af50925e735d1c64a9d.
