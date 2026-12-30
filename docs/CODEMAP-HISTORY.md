# 버전 순 커밋 이력

첫 버전부터 지금까지, 버전마다 그 버전을 만든 커밋입니다(`node scripts/build-codemap.mjs`가 git 이력에서 만듭니다). 코드를 바꾼 커밋은 번호·제목·바꾼 곳을, 문서만 바꾼 커밋은 수만 적습니다. 상세는 `git show <번호>`.

## 0.3.2 (2026-09-06)

- `cf06c4e` Publish STM Emulator with Windows build and rights review — .gitattributes, .github/workflows/build-windows.yml, .gitignore, README.md, THIRD_PARTY_NOTICES.md 외 23

## 0.4.0 (2026-09-06)

- `f9003de` feat: add LCD, bus devices, sketch runtime and waveform tools — .github/workflows/build-windows.yml, README.md, THIRD_PARTY_NOTICES.md, desktop/main.cjs, desktop/preload.cjs 외 26
- 문서만 바꾼 커밋 1개: `49a5871`

## 0.5.1 (2026-09-06 ~ 2026-09-07)

- `3fd60d0` feat: add HAL source workflows and fixed UART pin configuration — .github/workflows/build-windows.yml, README.md, desktop/main.cjs, desktop/preload.cjs, index.html 외 21
- 문서만 바꾼 커밋 1개: `cca4c37`

## 0.6.0 (2026-09-07)

- `becc756` chore: keep current artifacts and documentation only — README.md, scripts/features-smoke.cjs
- `3ae2db3` feat: replace serial presets with HAL code examples and logs — README.md, index.html, scripts/editor-smoke.cjs, scripts/features-smoke.cjs, scripts/hal-examples-smoke.cjs 외 21

## 0.7.0 (2026-09-07)

- `cb31a65` feat: apply HAL circuits and rename STM Simulator with clean builds — .github/workflows/build-windows.yml, README.md, THIRD_PARTY_NOTICES.md, desktop/main.cjs, index.html 외 17

## 0.8.0 (2026-09-07)

- `1da001d` feat: apply examples instantly and add searchable scrolling parts — README.md, index.html, scripts/hal-examples-smoke.cjs, scripts/parts-smoke.cjs, scripts/smoke-fixture.cjs 외 3

## 0.9.0 (2026-09-07 ~ 2026-09-10)

- `7e33c00` feat: add board selection and breadboards with warmer workspace controls — README.md, index.html, scripts/boards-smoke.cjs, scripts/features-smoke.cjs, scripts/parts-smoke.cjs 외 14
- 문서만 바꾼 커밋 1개: `44f8634`

## 0.10.0 (2026-09-10)

- `8af6a43` style: remove S icon from the top bar — index.html, style.css
- `eed6e70` feat: add fourteen sensor display and actuator modules with HAL circuits — README.md, scripts/devices-smoke.cjs, scripts/features-smoke.cjs, scripts/hal-examples-smoke.cjs, scripts/layout-serial-smoke.cjs 외 23
- 문서만 바꾼 커밋 1개: `2c0363a`

## 0.11.0 (2026-09-10)

- `aee6a68` test: isolate panel drag from physical mouse input — scripts/layout-serial-smoke.cjs
- `4d5fe42` feat: add circuit diagnostics portable HAL main and expanded timers — README.md, desktop/main.cjs, desktop/preload.cjs, index.html, scripts/boards-smoke.cjs 외 26
- 문서만 바꾼 커밋 1개: `1d2b5a2`

## 0.12.0 (2026-09-10 ~ 2026-09-16)

- `22cfbb3` fix: stabilize Windows CI and preserve UART echo bytes — .github/workflows/build-windows.yml, scripts/devices-smoke.cjs, scripts/features-smoke.cjs, scripts/hal-examples-smoke.cjs, buses.js 외 1
- `df8e1f4` test: await native file operations before checking saved projects — scripts/boards-smoke.cjs, scripts/editor-smoke.cjs, scripts/features-smoke.cjs, scripts/hal-smoke.cjs, scripts/parts-smoke.cjs 외 2
- `88a83c9` feat: add source find and replace and fix wire waypoint editing — .github/workflows/build-windows.yml, .gitignore, README.md, index.html, scripts/boards-smoke.cjs 외 19
- 문서만 바꾼 커밋 3개: `7182f28` `cdce553` `a0c2701`

## 0.12.1 (2026-09-16 ~ 2026-09-22)

- `59013c8` feat: apply dedicated STM Simulator app and Windows executable icon — desktop/icons/stm-simulator.ico, desktop/icons/stm-simulator.png, desktop/main.cjs, index.html, scripts/clean-build.cjs 외 2
- 문서만 바꾼 커밋 2개: `09a315f` `8eff131`

## 0.13.0 (2026-09-22 ~ 2026-09-30)

- `9553c77` fix: normalize Windows archive paths when verifying icon resources — scripts/prepare-artifact.cjs
- `acce940` feat: add passive buzzer and HAL melody [test:passive-buzzer] — .github/workflows/build-windows.yml, README.md, index.html, scripts/devices-smoke.cjs, scripts/features-smoke.cjs 외 19
- `24034fd` feat: add L298N dual motor driver and HAL example for 0.13.0 — README.md, scripts/devices-smoke.cjs, scripts/editor-tools-smoke.cjs, scripts/features-smoke.cjs, scripts/hal-examples-smoke.cjs 외 21
- 문서만 바꾼 커밋 1개: `daaee4d`

## 0.14.0 (2026-10-07)

- `9671d54` feat: add simulator IDE and movable resizable workspace panels — .gitignore, PRODUCT.md, README.md, THIRD_PARTY_NOTICES.md, desktop/main.cjs 외 35

## 0.15.0 (2026-10-07)

- `71ee0c8` test: wait for IDE initialization before UI interactions — scripts/boards-smoke.cjs, scripts/circuit-tools-smoke.cjs, scripts/devices-smoke.cjs, scripts/editor-tools-smoke.cjs, scripts/hal-examples-smoke.cjs 외 4
- `a138244` feat: add native GCC builds and GDB debugging — PRODUCT.md, README.md, THIRD_PARTY_NOTICES.md, desktop/clangd.cjs, desktop/gdb-mi.cjs 외 21
- 문서만 바꾼 커밋 1개: `7c33052`

## 0.15.1 (2026-10-07)

- `5e3de43` fix: align new MCU defaults with documented F446 reset preset — README.md, index.html, scripts/clean-build.cjs, scripts/mcu-defaults-smoke.cjs, scripts/native-portable-check.cjs 외 14

## 0.15.2 (2026-10-07)

- `f5f64d3` fix: use CubeMX activation defaults for F446 timers — README.md, index.html, scripts/check-main-c.mjs, scripts/mcu-defaults-smoke.cjs, scripts/native-portable-check.cjs 외 6

## 0.16.0 (2026-10-07 ~ 2026-10-14)

- `7c3356b` docs: catalog device appearances and pin variants — scripts/build-device-reference.mjs
- `7af1107` feat: add verified portable automatic updates — .github/workflows/build-windows.yml, README.md, desktop/apply-update.ps1, desktop/main.cjs, desktop/preload.cjs 외 11
- 문서만 바꾼 커밋 1개: `1349b1b`

## 0.16.1 (2026-10-14)

- `050635a` fix: keep update controls visible in compact windows — scripts/update-smoke.cjs, ide.css

## 0.17.0 (2026-10-14)

- `5a4157b` feat: resize all circuit devices and add Jellybean IDE settings — .github/workflows/build-windows.yml, README.md, THIRD_PARTY_NOTICES.md, desktop/main.cjs, desktop/preload.cjs 외 19

## 0.17.1 (2026-10-14)

- `27ef53d` Fix update helper startup in packaged Windows GUI — .github/workflows/build-windows.yml, README.md, desktop/apply-update.ps1, desktop/start-update.ps1, desktop/updater.cjs 외 2

## 0.17.2 (2026-10-14)

- `084feab` Verify scheduled public updates and preserve IDE and circuit settings — scripts/release-update-check.cjs

## 0.18.0 (2026-10-14)

- `245a6e4` Record verified public auto-update and fix asynchronous test polling — README.md, scripts/release-update-check.cjs
- `af27b88` Add device Docs, HAL wiring assistance and importable colorschemes — .gitattributes, README.md, THIRD_PARTY_NOTICES.md, desktop/main.cjs, desktop/preload.cjs 외 32

## 0.19.0 (2026-10-14 ~ 2026-10-15)

- `ad67824` Release 0.19.0 with device catalog, onboard USART2 VCP and automatic publication — .github/workflows/build-windows.yml, AGENTS.md, README.md, desktop/main.cjs, desktop/native-build.cjs 외 72
- 문서만 바꾼 커밋 1개: `a070ffe`

## 0.20.0 (2026-10-15)

- `6d08519` Derive device UI example count from the current HAL catalog — scripts/devices-smoke.cjs
- `91cae2b` Fix release executable filename to STM-Simulator.exe — .github/workflows/build-windows.yml, AGENTS.md, README.md, desktop/updater.cjs, scripts/clean-build.cjs 외 5
- `f054eb1` Release 0.20.0 with edge resizing for every device — .github/workflows/build-windows.yml, README.md, scripts/appearance-smoke.cjs, scripts/release-update-check.cjs, scripts/resize-gesture.cjs 외 12
- 문서만 바꾼 커밋 2개: `a093203` `abfbae3`

## 0.21.0 (2026-10-15)

- `0a853f4` Keep device bodies and terminals usable around resize handles — scripts/resize-gesture.cjs, resize-ui.js
- `7be4304` feat: preview part models in search and record IDE audit (v0.21.0) — .github/workflows/build-windows.yml, README.md, index.html, scripts/audits/non-device-repro.cjs, scripts/part-preview-ui-check.cjs 외 4
- 문서만 바꾼 커밋 1개: `6184782`

## 0.21.1 (2026-10-15)

- `49cf452` fix: restore readable UI text across themed controls (v0.21.1) — .github/workflows/build-windows.yml, index.html, scripts/ui-contrast-check.cjs, preferences.css
- 문서만 바꾼 커밋 1개: `e6f60bf`

## 0.21.2 (2026-10-15)

- `d6d0f06` fix: retain readable text in highlighted search cards (v0.21.2) — scripts/ui-contrast-check.cjs, preferences.css

## 0.22.0 (2026-10-15)

- `1eb1884` Add system appearance, movable surfaces and unlimited canvas in v0.22.0 — .github/workflows/build-windows.yml, PRODUCT.md, README.md, THIRD_PARTY_NOTICES.md, scripts/appearance-canvas-ui.cjs 외 23
- 문서만 바꾼 커밋 1개: `da972f5`

## 0.23.0 (2026-10-15 ~ 2026-10-16)

- `f4a0ed4` Release 0.23.0: empty canvas and main-only device examples — .github/workflows/build-windows.yml, README.md, scripts/appearance-smoke.cjs, scripts/boards-smoke.cjs, scripts/build-device-reference.mjs 외 53
- 문서만 바꾼 커밋 1개: `ba5305c`

## 0.23.1 (2026-10-16)

- `f918698` Fix LED WritePin examples in main — device-inline-example.js, tests/docs-gpio-operation.test.js
- `7c98baa` Persist local circuit and execution diagnostics — .github/workflows/build-windows.yml, README.md, desktop/diagnostics.cjs, desktop/main.cjs, desktop/preload.cjs 외 4
- `6ff0c0f` Release 0.23.1 with verified LED Docs behavior — 설정 파일
- 문서만 바꾼 커밋 1개: `12af960`

## 0.23.2 (2026-10-16 ~ 2026-10-17)

- `be7dd00` Include diagnostics guide in portable downloads — scripts/clean-build.cjs, scripts/prepare-artifact.cjs, tests/build-cleanup.test.js
- `6bddf0c` Audit device Docs code application and runtime wiring — scripts/docs-audit/README.md, scripts/docs-audit/audit.mjs, scripts/docs-audit/baremetal.mjs, scripts/docs-audit/focused.mjs, scripts/docs-audit/oracles.mjs 외 3
- `473198f` Fix Docs runtime behavior and retain TFT state diagnostics — desktop/diagnostics.cjs, c-inline.js, catalog-examples.js, device-docs-data.js, hal-examples.js 외 2
- `47968c5` Preserve typed display arrays across diagnostic IPC — diagnostics.js, tests/diagnostics.test.js
- `4ebf1b0` Gate device Docs audits on runtime outputs and persisted diagnostics — .github/workflows/build-windows.yml, scripts/docs-audit/README.md, scripts/docs-audit/archive.py, scripts/docs-audit/audit.mjs, scripts/docs-audit/baremetal.mjs 외 6
- `4a7dd61` Release STM Simulator 0.23.2 with audited Docs fixes — 설정 파일
- 문서만 바꾼 커밋 1개: `58b16b9`

## 0.23.3 (2026-10-17)

- `3c48081` Fix legacy Docs GPIO remapping and previews — scripts/docs-audit/legacy.mjs, scripts/docs-audit/remapped.mjs, scripts/docs-audit/runtime.mjs, device-assistance.js, device-defs.js 외 6
- `8ceba66` Add reversible main code reset without changing the circuit — .github/workflows/build-windows.yml, index.html, scripts/code-reset-check.cjs, scripts/device-docs-arm-check.cjs, scripts/docs-audit/README.md 외 3
- `84c69de` Release 0.23.3 with legacy HAL audit and code reset — scripts/docs-audit/legacy.mjs, scripts/docs-audit/verify-legacy.mjs
- 문서만 바꾼 커밋 1개: `3f5f464`

## 0.23.4 (2026-10-17)

- `12978b8` Keep Docs wiring descriptions consistent with allocated peripherals — device-docs-ui.js, device-example-preview.js, tests/legacy-docs.test.js
- `a1b6457` Record public 0.23.3 legacy Docs and reset verification — scripts/docs-audit/README.md, scripts/docs-audit/packaged.cjs, scripts/docs-audit/verify-legacy.mjs
- `b49446b` Release 0.23.4 with compact controls and board reset — .github/workflows/build-windows.yml, index.html, scripts/boards-smoke.cjs, scripts/controls-reset-check.cjs, scripts/controls-visual-check.cjs 외 21

## 0.23.5 (2026-10-17 ~ 2026-10-18)

- `0a624ec` Record verified public 0.23.4 release behavior — scripts/controls-reset-check.cjs
- `ba878a0` Remove unused pin aliases from generated HAL code — scripts/check-main-c.mjs, scripts/code-reset-check.cjs, hal-generator.js, ide-ui.js, tests/code-reset.test.js

## 0.23.6 (2026-10-18)

- `06b866a` Record verified 0.23.5 pin alias removal — scripts/check-main-c.mjs
- `98d7326` Clean unused reset code and preserve Docs circuit reuse — scripts/check-main-c.mjs, scripts/code-reset-audit.mjs, scripts/code-reset-check.cjs, scripts/reset-audit-cases.mjs, code-reset.js 외 5

## 0.23.7 (2026-10-18)

- `7ce5b56` Record verified 0.23.6 reset behavior and release artifacts — scripts/reset-audit-cases.mjs
- `a6df8fd` Refresh IDE and simulator UI design for 0.23.7 — device-docs.css, ide-preferences.js, ide.css, part-preview.css, preferences.css 외 1

## 0.23.8 (2026-10-18)

- `f171110` Keep stm-light editor background at #fcfdfc for appearance smoke check — ide-preferences.js
- `e8c7d38` Release v0.23.8: comprehensive UI/UX density, layout, and detail view improvements — device-docs-ui.js, device-docs.css, ide-ui.js, ide.css, part-preview.css 외 2

## 0.23.9 (2026-10-18)

- `f969a6d` feat: expand C/HAL compiler and runtime support and refine circuit inspector UX (v0.23.8) — app.js, c-inline.js, parser.js, runtime.js, tests/hal.test.js
- `a08867d` Document 0.23.8 audit and reproducible failures — scripts/audits/docs-reapply-0238.mjs, scripts/audits/native-0238.cjs, scripts/audits/project-0238.mjs, scripts/audits/release-0238.py, scripts/audits/release-runtime-0238.cjs
- `694b06b` Preserve edits across failed saves, project changes and close — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, desktop/workspace-transaction.cjs, desktop/workspace.cjs 외 4
- `9976139` Correct C expression types, sizeof and inline example semantics — scripts/audits/project-0238.mjs, c-expression-type.js, c-inline.js, c-types.js, parser.js 외 3
- `397fd40` Reuse existing Docs circuits after GPIO labels change — scripts/audits/docs-reapply-0238.mjs, device-assistance.js, tests/docs-reset-reapply.test.js
- `5f64579` Preserve external edits made during save preparation — desktop/workspace-transaction.cjs, tests/workspace-recovery.test.js
- `d7cc7ed` Remove vulnerable build dependencies and replace the bundled sanitizer — THIRD_PARTY_NOTICES.md, scripts/build-editor.mjs, tests/build-proxy.test.js
- `7e42f0e` Preserve narrow operand types inside unevaluated prefix expressions — c-expression-type.js, tests/c-semantics.test.js
- `bea99e1` Verify portable release contents, public hashes and CI provenance — .github/workflows/build-windows.yml, scripts/clean-build.cjs, scripts/docs-audit/verify-behavior.mjs, scripts/prepare-artifact.cjs, scripts/release-runtime-check.cjs 외 2
- `5cf67ac` Release 0.23.9 with verified audit fixes and recovery evidence — scripts/prepare-artifact.cjs

## 0.24.0 (2026-10-18 ~ 2026-10-19)

- `b68a302` Implement guided canvas selection and live inspector improvements — README.md, index.html, scripts/canvas-ux-check.cjs, app.js, canvas-view.js 외 3
- `c21d187` Release 0.24.0 with canvas UX regression in Windows CI — .github/workflows/build-windows.yml
- 문서만 바꾼 커밋 1개: `7ae2bbe`

## 0.25.0 (2026-10-19)

- `a7aabd1` Refine device models and round routed wire corners — catalog-render.js, catalog-view.js, render.js, wire-draft.js, wire-path.js 외 3
- `ae35d91` Make the workbench readable and accessible in both Windows themes — README.md, desktop/main.cjs, index.html, app.js, canvas-keyboard.js 외 9
- `a7f0cca` Keep every device lead connected and contact visible — catalog-render.js, catalog-view.js, model-geometry.js, part-preview.js, render.js 외 1
- `22d235a` Preserve terminal line height and pin search Escape behavior — preferences.css, workbench-ui.js
- `9c55c7c` Generate the device gallery from the shared renderer — scripts/build-model-gallery.mjs
- `252d1c3` Release 0.25.0 with full workbench regression coverage — .github/workflows/build-windows.yml, scripts/appearance-canvas-ui.cjs, scripts/appearance-smoke.cjs, scripts/audits/non-device-repro.cjs, scripts/boards-smoke.cjs 외 30
- 문서만 바꾼 커밋 2개: `1fa451f` `94e921f`

## 0.25.1 (2026-10-19)

- `0be39d7` Test native Docs disclosure and observe the correct motor phase — scripts/code-reset-check.cjs, scripts/workbench-ui-actions.cjs
- `def6a27` Preserve C syntax colors and migrate the known builtin theme conversion — scripts/appearance-canvas-ui.cjs, scripts/colorscheme-smoke.cjs, scripts/editor-theme-check.cjs, scripts/workbench-electron-runtime.cjs, scripts/workbench-review-check.cjs 외 6
- `cf9c838` Test panel context moves through their visible grab handle — scripts/controls-reset-check.cjs
- `33ab47f` Release 0.25.1 with PIN validation, analog and IRQ fixes — .gitattributes, .github/workflows/build-windows.yml, scripts/docs-multi-apply-check.cjs, scripts/mcu-defaults-smoke.cjs, scripts/pin-options-ui-check.cjs 외 5
- 문서만 바꾼 커밋 1개: `5c27e52`

## 0.25.2 (2026-10-19)

- `144f215` fix: mount HAL examples and Docs circuits on breadboards (0.25.2) — .github/workflows/build-windows.yml, README.md, scripts/breadboard-examples-ui.cjs, scripts/docs-writepin-check.cjs, scripts/hal-examples-smoke.cjs 외 14
- 문서만 바꾼 커밋 1개: `9d3a33f`

## 0.26.0 (2026-10-19 ~ 2026-10-20)

- `f98a2ef` test: verify breadboard-routed buzzer and motor examples — scripts/l298n-smoke.cjs, scripts/passive-buzzer-smoke.cjs
- `d130f2b` fix: keep neighbouring parts above resize handles — scripts/l298n-smoke.cjs, scripts/resize-gesture.cjs, resize-ui.js
- `31cadf3` docs: archive verified 0.25.2 release and breadboard runtime evidence — .gitattributes
- `1bf9422` Redesign the workbench as a VS Code style shell — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, index.html, app.js 외 13
- `3e1cbec` Add logic analyzer panel, emulator run target and release tests — app.js, ide-ui.js, logic-analyzer.js, native-ide-ui.js, project.js 외 3
- `f4c3efe` Add new unit test suite for circuit, language, HAL, project, Docs, preferences and deskto… — tests/unit
- `63fc2bc` WIP: emulator, peripheral models and interpreter extensions in progress — scripts/emu/build-cpu-fixtures.mjs, scripts/emu/build-firmware-fixtures.mjs, buses.js, c-expression-type.js, camera.js 외 28
- `981b63f` Add Cortex-M4 emulator core verified against QEMU — scripts/emu/build-firmware-fixtures.mjs, buses.js, emu, emu/stm32f446, hal-dma.js 외 5
- `785c75a` Add STM32F446 peripheral models, FirmwareSession and strong IRQ handlers in ARM builds — desktop/native-build.cjs, advanced-examples.js, firmware-session.js, hal-example-search.js, hal-examples.js 외 3
- `775b40e` Add emulator end-to-end tests (opened ELF, UART + logic analyzer, debugger, ARM GCC build) — hal.js, tests/e2e, tests/firmware, tests/interp
- `7f45e71` Set PLLI2SM/PLLI2SP in the MAX98357A I2S example so HAL_I2S_Init succeeds — catalog-hardware-examples.js, hal-source.js
- `d8f288b` WIP: media inspector sections and shared SD image for the emulator — app.js, emu/stm32f446, firmware-session.js, ide-ui.js, part-media-ui.js
- `3ccf365` Show camera frames and SD card files in the properties panel; register the new interprete… — app.js, part-media-ui.js, shell.css
- `9f1b3a2` Replace the old test suite and smoke scripts, update CI, docs and version 0.26.0 — .github/workflows/build-windows.yml, README.md, scripts/appearance-canvas-ui.cjs, scripts/appearance-smoke.cjs, scripts/arm-gdb-check.cjs 외 123
- 문서만 바꾼 커밋 1개: `64dc9fb`

## 0.27.0 (2026-10-20 ~ 2026-10-21)

- `5a0d351` CI: report test failures as annotations — .github/workflows/build-windows.yml, tests/github-reporter.mjs, tests/toolchain
- `db2d2f3` Build DCMI/SD/IWDG/WWDG/RTC/CRC HAL modules for ARM targets; mark the FatFs logger simula… — desktop/native-build.cjs, app.js, hal-example-search.js, hal-examples.js, shell.js 외 1
- `92a2718` Address review: packaging check, QEMU icount, CI reporters, handler detection, start/canc… — .github/workflows/build-windows.yml, PRODUCT.md, README.md, desktop/main.cjs, desktop/native-build.cjs 외 11
- `f8f5eca` Add end-to-end check for camera preview and SD card persistence — tests/e2e
- `fabe207` Generate DMA stream IRQ handlers in ARM builds; relax the SysTick progress check for pree… — desktop/native-build.cjs, tests/toolchain
- `42890b8` Toolchain test compares SysTick with reached simulated time; document emulator speed — tests/toolchain
- `f298f1a` UI: 테마 아이콘 토글, 단축키 재설계와 편집기, 활동 바 정렬/툴팁, 실행 환경 이동 — README.md, desktop/main.cjs, index.html, app.js, debug-shortcuts.js 외 8
- `d8cef4c` Docs: BareMetal 예제 적용, 예제 제거, MX_GPIO_Init 사용, 수정 후에도 제거 가능 — app.js, device-assistance.js, device-code-insertion.js, device-docs-ui.js, device-docs.css 외 3
- `100dce1` WIP: 830홀 빵판과 예제 배선 최적화 (진행 중) — breadboards.js, example-breadboard.js, example-layout.js, geometry.js, part-library.js 외 8
- `515c237` 0.27.0: 830홀 빵판·예제 배선 최적화 통합, 문서와 버전 갱신 — app.js, example-layout.js, hal-examples.js, wire-router.js, tests/e2e 외 2
- 문서만 바꾼 커밋 1개: `622dc53`

## 0.28.0 (2026-10-21)

- `28e46b1` 패키지 테스트를 새 단축키(Ctrl+F5/Ctrl+F2)로 갱신 — tests/release
- `585493c` 코드 정렬: 내장 C 정렬기, } 입력 시 블록 정렬, 저장 시 정렬 옵션 — CLAUDE.md, README.md, app.js, c-format.js, code-format-ui.js 외 7
- `43a3fad` 0.28.0: 예제 결과 표시 점검, WS2812 RGB 색 표시와 G/R/B 속성 — catalog-buses.js, catalog-protocol-examples.js, catalog-render.js, catalog-view.js, hal-dma.js 외 5
- 문서만 바꾼 커밋 1개: `cb0b6ad`

## 0.29.0 (2026-10-21)

- `dd40f04` UI 다듬기와 기능 점검 수정 — advanced-examples.js, app.js, canvas-keyboard.js, device-examples.js, hal-examples.js 외 3
- `29f5a09` 0.29.0: UI 다듬기와 기능 점검 수정, 버전·HANDOFF 갱신 — 설정 파일
- 문서만 바꾼 커밋 1개: `1818e98`

## 0.29.1 (2026-10-21)

- `bf005bd` } 입력 시 블록 정렬: 한글 IME 입력과 자동 닫힌 } 덮어쓰기에서도 동작 — code-format-ui.js, tests/e2e
- `a8da57b` HAL 예제 코드를 한 줄에 한 문장으로 정리 — c-format.js, hal-examples.js, tests/unit
- `587d614` 0.29.1: } 정렬 IME 수정과 예제 코드 정리, 버전·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 3개: `d47197a` `b95971d` `b0bbe5f`

## 0.29.2 (2026-10-21)

- `bf283cc` 메뉴: 열리기 전(beforetoggle)에 위치와 단축키를 채움 — shell.js
- `cb046b9` 코드 정렬: 한 줄에 몰린 문장을 줄마다 나누고 else 갈래에 중괄호 — c-format.js, code-format-ui.js, tests/e2e, tests/fixtures, tests/unit
- `b254366` 0.29.2: 코드 정렬 문장 줄 나눔, 버전·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 3개: `efa8788` `65e10cf` `6dc0de1`

## 0.30.0 (2026-10-21)

- `924057d` 저장: 파일 저장 직후 대기 중인 자동 저장이 '파일 저장됨'을 덮어쓰지 않게 — app.js, tests/e2e
- `3995f6f` 편집기: Monaco 기본 찾기 창 제거, 찾기 키는 앱 찾기 막대로 — app.js, code-editor.js, tests/e2e
- `577f902` 활동 바: HAL 예제와 장치 Docs 아이콘·설명 구분 — shell.css, shell.js
- `ebf5d70` 디버그: F11 등 단계 실행 키를 누르고 있으면 연속 실행 — shell.js, tests/e2e
- `17a6472` 화면: 코드와 회로 편집기 그룹 사이 구분선을 진하게 — shell.css
- `a2a3fd1` 앱이 만드는 코드의 들여쓰기를 4칸으로 — c-format.js, code-reset.js, pinout-ui.js, project.js, tests/unit
- `57d9c75` 개발 도구 자동 감지: STM32CubeIDE 플러그인의 ARM GCC·GDB·OpenOCD — desktop/native-build.cjs
- `26711bf` 0.30.0: 4칸 들여쓰기, 예제/Docs 구분, F11 연속 실행, 찾기 창 정리, CubeIDE 도구 감지 — 설정 파일
- 문서만 바꾼 커밋 4개: `e43fa86` `8844517` `79549b6` `59493b1`

## 0.30.1 (2026-10-21)

- `d5c2786` 실물 보드: CubeIDE OpenOCD 시작 인자, 도구 저장 시 빈 항목 자동 감지 — desktop/native-ide.cjs, tests/unit
- `dc1b0cd` 0.30.1: IDE 실물 보드 실행 수정, 버전·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 5개: `5a74058` `da7096f` `589ff18` `9a8e2c3` `9716823`

## 0.31.0 (2026-10-21)

- `a35d243` 개발 도구: 필요한 도구 설치 버튼과 시작 시 도구 확인 — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, desktop/tool-installer.cjs, desktop/tool-manifest.json 외 5
- `4ad1437` 0.31.0: 앱 안에서 개발 도구 설치, 시작 시 도구 확인, 버전·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `e4c81b9` `0aae0b1`

## 0.32.0 (2026-10-21)

- `345ab83` MCU 계열 프로필 도입: STM32F446RE(F4)와 STM32F103RB(F1) — mcu-config.js, mcu-defaults.js, mcu-family.js, tests/unit
- `6ec269b` NUCLEO-F103RB: 보드, 코드 생성, 회로 시뮬레이터 인터프리터 — app.js, boards.js, circuit-topology.js, device-assistance.js, engine.js 외 11
- `f6c2ab3` F1 인터프리터: DMA 채널 요청 선택 없음, ADC 스캔 상수, CAN1 리맵 2 — catalog-peripherals.js, hal-dma.js, hal.js
- `9c0d7d3` HAL 예제를 NUCLEO-F103RB로 자동 이식 — example-port.js, hal-examples.js, tests/interp
- `4b74f48` 보드 선택 UI: NUCLEO-F103RB 보드 그림, Pinout, 새 프로젝트 — app.js, board-picker.js, ide-ui.js, part-library.js, pinout-ui.js 외 2
- `363e0bd` F103RB 프로젝트의 예제 목록과 Pinout 요약 — app.js, hal-example-search.js, pinout-ui.js, tests/interp
- `f2262c0` F446RE가 아닌 프로젝트의 ARM 빌드를 막음 — desktop/native-build.cjs
- `8530c31` 0.32.0: NUCLEO-F103RB 보드(회로 시뮬레이터), HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 3개: `b67f3f4` `8df2871` `cca9542`

## 0.33.0 (2026-10-21)

- `4a7227d` 도구 설치: STM32CubeF1 v1.8.7 (NUCLEO-F103RB) — desktop/tool-installer.cjs, desktop/tool-manifest-f1.json, scripts/build-tool-manifest.mjs, tests/unit
- `50d3f1f` F103RB 실제 ARM 빌드와 실물 보드 실행·디버그 — desktop/main.cjs, desktop/native-build.cjs, desktop/native-ide.cjs, native-ide-ui.js, tests/unit
- `ba6ccc5` 펌웨어 에뮬레이터: STM32F103RB SoC — scripts/emu/build-f103-fixtures.mjs, emu/stm32f103, emu/stm32f446, firmware-session.js, tests/firmware 외 1
- `31861a0` CI: STM32CubeF1을 받아 F103RB 예제도 실제 빌드·에뮬레이터 실행 — .github/workflows/build-windows.yml, tests/toolchain
- `7d7b0ac` E2E: NUCLEO-F103RB 프로젝트와 ELF를 F1 에뮬레이터로 실행 — tests/e2e
- `d13745c` E2E: F103RB로 보드를 바꾸고 앱에서 STM32CubeF1 빌드 후 에뮬레이터 실행 — tests/e2e
- `b41a5be` 0.33.0: NUCLEO-F103RB 실제 빌드·실물 보드·펌웨어 에뮬레이터, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `bc1d90b`

## 0.33.1 (2026-10-21)

- `7493718` 실물 보드 실행(Ctrl+F5): 기록·리셋 후 디버거 분리 — desktop/native-ide.cjs
- `972693f` 0.33.1: 실물 보드 실행 후 디버거 분리, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `a738215`

## 0.33.2 (2026-10-21)

- `86d1d43` ST-LINK 선택: 프로젝트와 다른 종류의 보드에는 연결하지 않음 — desktop/native-ide.cjs, tests/unit
- `6d9fe00` 실행(Ctrl+F5)은 항상 새 빌드를 보드에 기록 — native-ide-ui.js
- `ccc196b` 0.33.2: 실행은 항상 보드에 기록, 다른 보드 거부, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `212d204`

## 0.34.0 (2026-10-21)

- `32a3abb` 배선: 한 칸(핀·구멍)에는 점퍼선 하나만 — app.js, wire-ends.js, tests/unit
- `e80d1be` 배선: 점퍼선 끝을 끌어서 다른 핀·구멍으로 옮기기 — app.js, render.js, style.css, tests/e2e
- `6f0f8fe` 0.34.0: 한 칸에 점퍼선 하나, 배선 끝 옮기기, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `bd64457` `10c039b`

## 0.34.1 (2026-10-21)

- `308ae20` 배선 끝을 클릭으로 집어 옮기기(토글) — app.js, tests/e2e
- `51692da` 0.34.1: 배선 끝 클릭으로 옮기기, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `2bb3fc7`

## 0.34.2 (2026-10-22)

- `b2a35b3` 부품 클릭 범위를 그려진 몸체로 제한 — catalog-render.js, style.css
- `6f224df` 선택 테두리를 부품 크기에 맞춤 — resize-ui.js, tests/e2e
- `5aa42ac` 0.34.2: 부품 선택·이동 범위를 보이는 크기로, HANDOFF·작업 로그·0.34.1 검증 기록 — 설정 파일

## 0.34.3 (2026-10-22)

- `527bfe7` Electron 44.5.1: HID·USB 권한 확인 출처 취약점(GHSA-fw47-9c62-h3vw) 수정 — 설정 파일
- `88305a2` 부품 다리와 점퍼선 끝이 같은 구멍에 꽂히지 않게 — app.js, placement.js, tests/e2e, tests/unit
- `aa3d063` 0.34.3: 부품 다리와 점퍼선 끝이 같은 구멍에 꽂히지 않게, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 3개: `ceca5f0` `172acaf` `4009fba`

## 0.34.4 (2026-10-22)

- `ea0245a` 안내 문구: '통신 탭'을 실제 이름 '직렬 모니터 탭'으로 — advanced-examples.js, components.js, device-ui.js, hal-examples.js, part-controls.js 외 2
- `3b7a4a7` 직렬 모니터로 다루는 예제는 적용할 때 직렬 모니터를 엶 — app.js, tests/e2e
- `895cb0f` 터미널 미시작 입력 오류에 직렬 모니터 안내 — desktop/native-ide.cjs
- `e4b255c` 고급 예제 printf를 보드·에뮬레이터에서도 출력 — advanced-examples.js
- `81cb560` 0.34.4: 직렬 모니터 안내, 고급 예제 printf, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `7363b89`

## 1.0.0 (2026-10-22)

- `ea31c89` 회로 시뮬레이터 디버거: 감시식 값, 호출 스택 프레임 변수, 중단점 목록 — debug-tools.js, ide-ui.js
- `59b80f8` 새 프로젝트: 보드가 실행할 수 없는 예제 템플릿 숨김 — ide-ui.js
- `304c41c` main.c 내보내기를 F103RB 프로젝트에서도, 실행 버튼 단축키 표시를 설정에 맞춤 — app.js
- `1b96c43` 도움말: 실행·디버그 단축키, 설정 위치, F103RB(Cortex-M3) 에뮬레이터 반영 — index.html
- `2bfd481` 편집기 실행 취소·다시 실행이 커서를 맨 위로 보내지 않게 — code-editor.js
- `27a7563` 터미널: 한글이 든 명령이 cmd를 끝내지 않게 — desktop/native-ide.cjs
- `c6468f4` 오류 메시지에서 "Error invoking remote method ..." 접두어 제거 — desktop/preload.cjs
- `aeb0374` ARM 빌드: 인터럽트마다 해당 주변장치의 HAL 처리기를 연결 — desktop/native-build.cjs, tests/unit
- `2eceec4` F1 인터프리터: TIM2도 16비트로 검사 — hal-timers.js, tests/interp
- `3b02b9e` NUCLEO-F103RB 헤더 핀 이름·NC 판단을 편집 중인 보드에 맞춤 — app.js, pins.js, tests/unit
- `37d3922` 배선: 빵판 구멍에 꽂힌 부품 다리에는 배선 끝을 연결하지 않음 — wire-ends.js
- `01ced0c` 회로 편집: 붙여넣기·여러 부품 이동·배선 아래 핀 클릭·이름 중복 — app.js, circuit-edit.js, tests/unit
- `5bcaa9b` 에뮬레이터 디버거: 함수 안으로 들어가면 프롤로그 다음 줄에서 멈춤 — emu, tests/emu
- `ad31d33` 실행·디버그: GDB 일시정지 중 Ctrl+F5/F10 계속, 에뮬레이터 빌드 구성·코어 표시 — app.js, ide-ui.js, native-ide-ui.js
- `8f2e2c1` 개발 도구: 없는 경로는 저장돼 있어도 다시 자동 검색 — desktop/native-build.cjs, tests/unit
- `a36f4a7` 펌웨어 ELF 열기: 잘린 파일·다른 CPU·다른 보드 ELF를 분명히 거부 — emu, firmware-session.js, tests/firmware
- `1d888cb` 장치 Docs 적용: 이미 있는 MX_<P>_Init·예제 코드를 두 번 넣지 않음 — device-code-insertion.js
- `cdfeb50` 장치 Docs 적용을 NUCLEO-F103RB에서도 — device-assistance.js, device-docs-data.js, tests/interp
- `a31a307` TM1637 예제: ACK 전에 DIO를 놓아 GPIO 과전류 오류가 나지 않게 — catalog-advanced-examples.js
- `07c9316` 서보 위치 피드백 선을 회로에 연결 — catalog-model.js, device-catalog-data.js, tests/interp
- `adb453d` F446RE 타이머 클록: Pinout이 받는 값과 코드 생성이 만들 수 있는 값을 일치 — mcu-family.js, tests/unit
- `dd70ca3` Pinout: 엔코더 모드에서 Prescaler 0이 아니면 적용 전에 알림 — mcu-config.js
- `2b4cd20` Pinout: F1 리맵 묶음에 맞춰 짝 핀 자동 지정 — pinout-ui.js, serial-config.js, tests/unit
- `e82964b` F103 PD0/PD1 GPIO: AFIO PD01 리맵 코드를 생성하고 빠지면 알림 — hal-generator.js, hal.js
- `21b6a33` Pinout: SWD 핀 PA13/PA14를 다른 기능으로 지정하면 오류로 안내 — mcu-config.js, tests/unit
- `fe91012` .ioc 가져오기: ST 보드 템플릿, 식 값, HSE 클록, 동기 USART, SPI 속도, DMA, 보드 불일치 안내 — firmware-import.js, mcu-config.js, tests/unit
- `f7df8fb` F446 코드 생성: PLL.PLLR을 2로 지정 (0은 잘못된 PLLCFGR 값) — hal-generator.js
- `d9f284c` Pinout: I2C1 400 kHz 초과를 막고 라벨·NVIC 오류를 구체적으로 안내, HAL 전환 시 보드 MCU 기본값 — app.js, mcu-config.js
- `b6627e3` 도움말: 단축키 설정에서 바꿀 수 있는 명령과 고정 키를 구분해 안내 — index.html
- `b759444` IDE: 다시 실행해도 마지막으로 연 소스 탭을 유지 — app.js
- `ed78525` IDE 설정: 저장할 수 없는 값은 칸에 남기지 않고 저장된 값으로 되돌림 — ide-settings-ui.js
- `3a7c68b` IDE: 편집기 밖에서도 Ctrl+F/R/H로 코드 찾기·바꾸기 열기 — editor-search.js
- `b377193` 파일로 이동: 잘못된 줄 번호(:0, :abc)에 줄 번호 안내 표시 — shell.js
- `da01982` 상태 표시줄 문제 수에 빌드 오류·경고를 포함 — shell.js
- `aa8b2e4` 빌드 오류를 누르면 보고된 열 위치로 커서 이동 — code-editor.js, ide-ui.js, native-ide-ui.js
- `6bbf5b5` 터미널: Windows 프로그램 실행 중에는 입력을 프로그램 stdin으로 보냄 — native-ide-ui.js
- `f98154b` 메모리 패널: 덤프 줄을 접지 않고 가로 스크롤 — ide.css
- `ac3e67e` 예제 배선: 부품 여백 안의 끝점과 핀 사이로도 경로를 찾아 Docs 적용 실패 해소 — example-wire-route.js
- `446c3b0` Docs: 통신 설정 충돌 시 다른 값(현재·예제)을 함께 안내 — device-assistance.js
- `41ab9df` Docs: 이미 예제대로 배선된 장치는 배치와 배선을 그대로 유지 — device-assistance.js
- `3049621` 예제 안내: 장치 이름만 반복하지 않고, F103에서는 옮겨진 핀으로 표시 — app.js, hal-examples.js
- `2680bc4` 예제 검색: 보드별(포팅된) 코드로 찾고 주석은 제외, F103에서 보드 이름 표시 — hal-example-search.js
- `9d3df97` Docs: 현재 보드의 이름·포팅 예제·ST 소스 링크로 표시 — device-docs-data.js, device-docs-ui.js
- `ae1a456` 릴레이 예제: 명령 0일 때 LED 꺼짐으로 출력 — device-examples.js
- `b761ad0` 실행 로그: 시작 안내를 프로그램의 첫 출력보다 먼저 표시 — app.js
- `70323eb` 테스트: Docs 기존 배선 유지·혼잡 배선 경로, 보드별 예제 안내·검색 — tests/interp
- `07c1d95` Pinout 라벨: LABEL_Pin/LABEL_GPIO_Port를 시뮬레이터와 ARM 빌드(사용자 main.h 포함) 모두에서 사용 — desktop/native-build.cjs, session.js, tests/unit
- `82d13c2` Pinout: 핀 기능 선택 시 주변장치를 켜고, 꺼진 주변장치 핀·HAL 이름 라벨·F1 리맵 짝 핀 충돌을 안내 — mcu-config.js, pinout-ui.js, serial-config.js, tests/unit
- `87d22f6` .ioc 가져오기: GPIO_Analog, 16진수 값, PWM Pulse 읽기 — mcu-config.js
- `25c735c` Pinout: 동기 USART Last bit clock 기본값을 DISABLE로 (CubeMX와 동일) — pinout-ui.js
- `cbb764a` 시뮬레이터 PWM 2 kHz 한도 오류에 타이머·핀·현재 주파수와 대안 안내 — hal-timers.js
- `0e8a100` 단축키 설정: 글자 키·고정 키(F9, Ctrl+S 등) 지정을 막고 + 키 조합을 다시 실행 후에도 유지 — keybindings.js, shell.js, tests/unit
- `f5eb8c3` 상태 표시줄 문제 수: 빌드 오류만 있으면 빌드 패널을 엶 — shell.js
- `d039d67` 명령 팔레트: 전체 목록을 60개에서 자르지 않음 — shell.js
- `3a94a1f` 단축키를 바꾸면 실행·디버그·빌드 버튼 툴팁을 바로 갱신 — app.js
- `70b672c` 디버그 감시식: 선택한 호출 스택 프레임에서 계산하고, 일시정지 전에도 목록 표시 — debug-tools.js, ide-ui.js, tests/unit
- `07b7894` 새 프로젝트: F103 보드에서 보드 참조 템플릿 이름을 NUCLEO-F103RB로 표시 — ide-ui.js
- `bfbb67b` Pinout: 클록 안내·입력 범위를 보드 MCU에 맞춤 (F103 HSI 8 MHz, 8~64 MHz) — pinout-ui.js
- `1a2b64d` ARM 빌드: 꺼진 UART/타이머의 인터럽트는 빈 핸들러로 두고 Pinout에서 안내 — desktop/native-build.cjs, mcu-config.js, tests/unit
- `e4b3247` ARM 빌드: ST SDK 소스 경고를 빌드 문제 목록에서 제외 — desktop/native-build.cjs
- `3f7bfe1` 실행 환경을 바꾸면 빌드 문제 목록과 clangd 표시를 초기화 — native-ide-ui.js
- `f5c6af8` 메모리 패널: 0xFFFFFFFF를 넘겨 읽지 않음 — native-ide-ui.js
- `d300950` UART 예제: 수신 바이트를 버퍼에 담아 루프에서 에코해 연속 입력에서도 빠지지 않음 — hal-examples.js
- `b89481b` 부품 속성: 저장 후 다시 열 수 없는 값(소수 I²C 주소·baud)을 막고 항목 이름으로 안내, 열지 못한 저장 프로젝트는 보관 후 알림 — app.js
- `44e1b28` 회로: 화살표 이동이 같은 구멍으로 되돌아가면(빵판 중앙 홈) 더 멀리 이동 — app.js
- `00aad06` 예제 검색: F103에서 보이는 이름(NUCLEO-F103RB)으로도 찾기 — hal-example-search.js
- `0b620fb` 예제 안내: 계산 메모 주석 대신 배선 안내 표시 (수동 부저) — hal-examples.js
- `0af0b66` 회로 문제: L298 VSS(로직 5 V)와 모터 HAT 5V 핀을 잘못 경고하지 않음 — circuit-diagnostics.js
- `a8fac4f` Docs·붙여넣기: 한 칸 한 배선과 꽂힌 다리 규칙을 지키도록 같은 줄 빈 구멍으로 옮기고, 다른 회로의 부품은 재사용하지 않음 — circuit-edit.js, device-assistance.js, wire-ends.js, tests/unit
- `7ff91ee` Docs: 보드 제목에 현재 보드 이름, OV2640 안내에서 없는 DCMI 캡처 설명 정리 — catalog-defs.js, device-docs-data.js
- `050e373` 편집기: 되돌리기 커서 보존을 setValue 기반으로 바꿔 } 입력 시 블록 정렬이 다시 동작 — code-editor.js
- `61c2444` 단축키 설정: 키 입력 중 Ctrl+F/R/H가 찾기 막대를 열지 않고 고정 키 안내를 표시 — editor-search.js
- `112c934` 단축키 설정: 두 단계 키의 앞부분과 겹치는 키를 충돌로 표시하고 편집기 키(Shift+F3, F12, Ctrl+Space 등)를 보호 — keybindings.js
- `8e9670a` 코드 정렬: 공백 붙은 매크로 줄 이음, case N: { 블록, } T; 선언을 깨지 않음 — c-format.js, tests/unit
- `70e53b0` 코드 정렬을 입력 직후에 해도 되돌리기 한 단계로 분리 — app.js
- `8259819` 도움말·명령 팔레트 버튼의 단축키 표시를 사용자 설정에 맞춤 — index.html, app.js
- `8139bda` Pinout: 다른 보드에서 고른 핀(PH1, PB11)이 남아 적용이 막히지 않게 — pinout-ui.js
- `49cf393` Pinout: NVIC·숫자 칸·라벨을 바꾸면 문제 목록을 바로 갱신 — pinout-ui.js
- `f251e6d` Pinout: USARTx_CK를 고르면 동기 모드로 켜고 TX/RX도 지정 — pinout-ui.js
- `79362c8` 생성 코드: 콜백 매개변수에 UNUSED, 핀 없는 MX_GPIO_Init의 빈 구조체 제거 (-Wextra 경고), 시뮬레이터에서 UNUSED 지원 — hal-generator.js, hal.js
- `4ef1056` 에뮬레이터 디버그: 호출 스택은 실제 호출(BL 대상·예외 프레임)만 표시하고, 배열 감시식은 선언 타입 크기로 읽음 — firmware-session.js
- `ae3a05a` ARM 빌드: #if 0/#else/중첩 #if를 따라 사용자 IRQ 핸들러를 판단 (중복 정의 링크 오류 해소), 문서 정리 — desktop/native-build.cjs, tests/unit
- `dd9ffa4` 실행 환경·보드를 바꾸면 이전 빌드 결과 목록과 빌드 폴더 버튼도 초기화 — native-ide-ui.js
- `f83d9fa` 상태 표시줄 문제 수에서 GCC note 제외 — shell.js
- `44a08e0` Docs: 다른 장치 회로에 신호선으로 연결된 부품은 재사용하지 않아 기존 회로가 옮겨지거나 제거 시 끊기지 않음 — device-assistance.js, tests/unit
- `5bb8437` Docs: NUCLEO-F103RB에서는 F4 레지스터 예제(Bare-metal)를 막고 CMSIS 링크 이름을 보드 MCU로 표시 — device-assistance.js, device-docs-ui.js
- `90285d9` 예제 검색: F103에서 F446RE로 검색되지 않게 ID도 보드 이름으로 — hal-example-search.js
- `64b2a5c` 회로: 화살표 이동이 다른 줄로 미끄러지거나 여러 칸 건너 빵판 밖으로 빠지지 않게, 갈 곳이 없으면 안내 — app.js
- `779159f` 단축키: 사용자가 Ctrl+Shift+글자로 바꾼 명령은 코드 편집기 안에서도 실행 — shell.js
- `9813cc7` 도움말: 명령 팔레트·파일로 이동·패널 전환 키도 사용자 설정대로 표시 — index.html
- `a802707` 회로: 빵판 밖 부품도 화살표로 처음 꽂을 수 있게 (줄 유지 검사는 꽂힌 부품만) — app.js
- `90d7fa0` 에뮬레이터 디버그: 선언 타입대로 부호·float 값과 배열 전역을 표시 — firmware-session.js
- `775fba1` ARM 빌드: 위치가 있는 링크 오류(정의 없는 함수, 중복 정의)도 문제 목록에 표시 — desktop/native-build.cjs
- `5b48d20` 직렬 모니터: 빌드 중 보내면 내부 오류 대신 안내 문구 — monitor.js
- `44ff62e` 시뮬레이터: CubeMX main.h가 이미 정의한 LABEL_Pin/LABEL_GPIO_Port와 Pinout 라벨이 충돌하지 않게 — session.js
- `8d0f63f` ARM 빌드: 섹션 표시 없는 중복 정의 링크 오류도 빌드 목록에 표시 — desktop/native-build.cjs
- `e0392c5` Cube 폴더 가져오기: F1 SDK 템플릿(system_stm32f1xx.c, stm32f1xx_hal_conf.h)도 제외해 F103 시뮬레이터 실행이 막히… — desktop/main.cjs
- `09719fb` 시뮬레이터: CubeMX의 RCC_PLL_NONE 지원 — hal.js
- `c00b98d` Cube 폴더 가져오기: 프로젝트의 *_hal_conf.h를 유지해 HSE 8 MHz 설정의 ARM 빌드 시간이 맞게 — desktop/main.cjs
- `7fb3680` ARM 빌드: 프로젝트 conf 없이 SDK 템플릿을 쓸 때 NUCLEO의 HSE 8 MHz를 HSE_VALUE로 — desktop/native-build.cjs
- `7266fd7` 1.0.0: 실물 보드 연동을 뺀 전체 기능 점검 결과, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `27317f6`

## 1.1.0 (2026-10-22 ~ 2026-10-23)

- `bc74331` 업데이트: 새 버전이 있을 때만 제목 표시줄(테마 버튼 왼쪽)에 버튼 표시 — update-ui.js
- `1342341` 제목 표시줄·메뉴·설정 창 정리 — index.html, app.js, native-ide-ui.js, shell.css, shell.js
- `b6b3ce6` 실행 환경: 연결된 보드를 모델 이름(포트)으로 고르기 — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, native-ide-ui.js, shell.js 외 1
- `b4336cd` 패널 위치 옮기기와 새 창으로 분리 — desktop/main.cjs, app.js, popout.js, shell.css, shell.js
- `d68cb83` 화면 테마: 프로그램을 시작할 때마다 Windows 테마(Dark/White)를 따름 — ide-settings-ui.js
- `5242e84` E2E: 설정 창·패널 이동/분리·제목 표시줄·시작 테마 검사로 갱신 — tests/e2e
- `12484a9` 도움말·IDE 문서: 제목 표시줄, 설정 창, 연결된 보드 실행 환경, 패널 옮기기·분리, 시작 테마 — index.html
- `5704874` 1.1.0: 제목 표시줄·설정 창·패널 옮기기/분리·보드 선택·시작 테마, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `cc3f1e3`

## 1.1.1 (2026-10-23)

- `6718f97` 사이드바가 좁아도 보드 보기 버튼 글자가 넘쳐 깨지지 않게 (한 줄, 말줄임표·전체 이름 툴팁) — index.html, shell.css
- `b1c56b4` HAL 예제에 마우스를 올리면 부품 배치 미리보기 (보드별 회로를 작업 공간과 같은 그림으로) — app.js, example-preview-ui.js, part-preview.css, tests/e2e
- `2e6b88f` 빈 회로 안내 버튼에 현재 보드 이름 표시 (F103 프로젝트에서 F446RE로 나오던 문제) — app.js
- `fa98794` 1.1.1: 좁은 사이드바 글자 깨짐, HAL 예제 배치 미리보기, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `75d9d67`

## 1.2.0 (2026-10-23)

- `c23e6b5` 부품 추가: 카드를 누르면 바로 배치, 2핀 구멍 선택 설치와 크기 조절 기능 삭제 — index.html, app.js, resize-ui.js, tests/e2e
- `3ef6364` 부품 이름을 데이터시트에 적힌 이름으로 (78종, 옛 이름·모델명으로도 검색) — catalog-defs.js, catalog-examples.js, hal-example-search.js, part-datasheets.js, part-library.js
- `1c7250c` 부품을 데이터시트 크기로 그림 (핀 간격 유지, 한쪽 헤더 모듈은 핀 가장자리 고정, 예제 배치는 겹침에 실제 크기·구멍과 배선에 발자국 사용) — app.js, catalog-view.js, example-breadboard.js, example-layout.js, model-geometry.js 외 2
- `53322a6` 부품 카드에 마우스를 올리면 모형 이미지와 상세 모델명·제조사·크기 표시 — part-preview-ui.js, part-preview.css
- `16205fc` 부품 패널 안내와 사용법: 카드 클릭 배치, 데이터시트 크기·이름 — index.html
- `e9c2101` 1.2.0: 부품 바로 배치, 데이터시트 크기·이름·상세 모델명 미리보기, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `371b6e3`

## 1.2.1 (2026-10-23)

- `5ccd9f2` 패키지 검증: 삭제한 resize-ui.js를 필수 파일 목록에서 제거 — scripts/prepare-artifact.cjs
- `419ed19` IDE 사용 중에도 업데이트 감지: 30분마다, 창이 앞으로 올 때·절전 해제 시(10분 경과) 확인, 백그라운드 확인 실패는 찾은 업데이트 유지 — desktop/main.cjs, desktop/updater.cjs, tests/unit
- `b0029a3` 1.2.1: 사용 중 업데이트 감지, 업데이트 안내·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `cee06c2`

## 1.2.2 (2026-10-23 ~ 2026-10-26)

- `bfb3918` 제목 표시줄 업데이트 버튼이 보이지 않던 문제 (남아 있던 display:none!important 규칙 삭제) — shell.css, tests/e2e
- `fbc826f` 1.2.2: 업데이트 버튼 표시 수정, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `767222a`

## 1.2.3 (2026-10-26)

- `f61fff5` 보안 권고 대응: Electron 44.9.3, undici·fast-uri 패치 버전 (npm audit 0건) — 설정 파일
- `0182b48` 도움말 → 버전 정보: 메뉴에 현재 버전, 창에 현재·최신 버전·업데이트 상태·마지막 확인 시각 — desktop/updater.cjs, ide.css, shell.js, update-ui.js, tests/e2e 외 1
- `56ba375` 1.2.3: 도움말 버전 정보, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `743d5ad` `f8128cf`

## 1.2.4 (2026-10-26)

- `708a2dc` 부품 이름은 일반 이름(NTC 온도 센서), 마우스 오버 상세는 데이터시트 모델명(KY-013)만 표시 (78종) — part-datasheets.js, tests/unit
- `5798819` 모든 부품을 빵판 비율의 실측 크기로 (1.4:1 제한·2핀 축소 제거, 크기 없던 5종은 계열 일반 치수) — model-geometry.js, tests/unit
- `a3fcf3d` 1.2.4: 실측 크기·이름/모델명, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `26d518d` `29a86f2`

## 1.3.0 (2026-10-26 ~ 2026-10-27)

- `b2d5626` 기본 시작 보드를 NUCLEO-F103RB로 (첫 실행·새 회로·새 프로젝트 창; 보드 기록이 없는 기존 프로젝트는 F446RE 유지) — app.js, boards.js, ide-ui.js, project.js
- `8e693c4` 보드·빵판 실측 크기: NUCLEO-64 70×82.5 mm·헤더 위치(UM1724), BB400 54.3×84 mm·BB830 165.1×54.6 mm, 헤더… — example-layout.js, geometry.js, pins.js, render.js, wire-router.js 외 1
- `1161ba7` 부품 78종을 실제 모습의 윗면 사진으로 (Figma AI 생성·로고 없음, 데이터시트 실측 크기, 정확한 2.54 mm 패드, LED·화면·노브 등 실행 상태… — catalog-render.js, catalog-view.js, part-art.js, part-images.js, part-preview.css 외 3
- `ea5adf4` E2E: 새 회로 F103RB 시작, F446RE 전용 예제는 보드 전환 후 검사, 사진 LED 렌즈 선택 — tests/e2e
- `f76f7d3` 1.3.0: 실제 크기 보드·빵판·부품 사진, 시작 보드 F103RB, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `99be68b` `a978940`

## 1.3.1 (2026-10-27)

- `3c593dd` LED 색별 사진(초록·파랑·노랑 추가): 속성의 LED 색상에 따라 렌즈 사진이 바뀜 — part-art.js, part-images.js, tests/unit
- `8589ea6` 1.3.1: LED 색별 사진, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `019030e`

## 1.3.2 (2026-10-27)

- `cf77fa7` LED 다리 간격을 2피치로: 3칸만 차지 (카드 배치·예제 자동 배치) — app.js, components.js, example-layout.js, tests/unit
- `2c23217` 1.3.2: LED 3칸, 1.3.1 배포 검증 기록, 사용법·HANDOFF·작업 로그 — 설정 파일

## 1.3.3 (2026-10-27)

- `53f4e0c` 보드 구성 초기화: F103RB 프로젝트에 F446RE 핀 기본값을 넣어 실패하던 버그 (프로젝트 보드의 기본값 사용) — board-reset.js, tests/unit
- `606f3ff` 부품 사진: LED 4색을 옅은(꺼진) 렌즈로 다시 생성·켜짐 표시 진하게, 4핀 버튼 6×6 mm 사진 — catalog-view.js, part-art.js, part-datasheets.js, part-images.js
- `af6a3c9` 짧은 다리: 2핀 부품 간격 2~3피치, 한쪽 핀 부품은 몸체–핀 간격을 OLED 다리의 2/3로, 양쪽 핀 줄은 실제 몸체 폭에, 4핀 버튼 핀은 모서리(2×… — catalog-defs.js, components.js, model-geometry.js, tests/unit
- `b0c5228` 1.3.3: 짧은 다리·LED 옅은 렌즈·6 mm 버튼·보드 초기화 수정, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `05d902c`

## 1.4.0 (2026-10-27)

- `92cc829` 부품 설명: L298N 모듈·Multiwatt15·PowerSO20과 비슷한 이름 부품 구분, 간이 모델 기준 설명을 실물 부품 기준으로 — device-catalog-data.js, part-datasheets.js
- `a2cd5d7` 부품 목록: 실물과 핀이 같은 간이 부품 27종을 실물 카드로 합치고, 핀이 적은 7종에 실물 핀 수 설명, 모든 HAL 예제를 실물 부품으로 — catalog-examples.js, device-defs.js, device-docs-data.js, hal-examples.js, part-library.js 외 2
- `123b592` 핀 재배치: 사진의 단자에서 다리가 나오게(L298N·릴레이·매트릭스·RS485 등 21종), L298N·매트릭스·OLED·EEPROM·URM09 사진 다시 생… — catalog-defs.js, components.js, model-geometry.js, part-art.js, part-images.js 외 2
- `2d4364b` 1.4.0: 부품 설명·중복 정리·실물 예제·핀 재배치, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `13b78b7`

## 1.4.1 (2026-10-27)

- `7084890` 모듈 핀을 사진의 단자 자리로: L298N·모터 드라이버 HAT·릴레이·매트릭스 등 18종의 핀을 보드 아래 단자 위치(2.54 mm 격자)에 — catalog-defs.js, model-geometry.js, part-art.js, tests/unit
- `3d9575c` 1.4.1: 모듈 핀을 사진의 단자 자리로, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `359506a`

## 1.4.2 (2026-10-27)

- `6c7fc0f` 나사 단자·커넥터는 직접 배선: 빵판에 꽂지 않고 단자에 점퍼선을 바로 연결, 예제는 해당 모듈을 빵판 옆에 두고 보드 핀·빵판 줄로 배선 — catalog-defs.js, components.js, device-assistance.js, example-breadboard.js, example-layout.js 외 3
- `28fdf7a` 1.4.2: 나사 단자·커넥터 직접 배선, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `77cd683`

## 1.5.0 (2026-10-27 ~ 2026-10-28)

- `24eceb8` ESP32·라즈베리파이 보드, 고정 실행, 강의 실습 예제 10개 — index.html, app.js, buses.js, circuit-edit.js, code-editor.js 외 16
- `4121793` 1.5.0: 다른 보드·고정 실행·강의 실습 예제, 사용법·HANDOFF·작업 로그 — README.md
- 문서만 바꾼 커밋 2개: `613eb31` `ec1f77d`

## 1.6.0 (2026-10-28)

- `4ae1601` ESP32 스케치 실행: GPIO 번호·ADC·LEDC·Serial.printf·DHT·Wire 슬레이브, 강의 ESP32 예제는 스케치로 실행 — app.js, device-docs-ui.js, esp32-sketch.js, fixed-run.js, hal-stdio.js 외 5
- `de0d10b` 1.6.0: ESP32 스케치 실행, 사용법·HANDOFF·작업 로그 — README.md
- 문서만 바꾼 커밋 1개: `75f0078`

## 1.7.0 (2026-10-28)

- `5f9cbde` 여러 STM32 보드: 보드별 코드·핀 설정·소스, 편집 보드 바꾸기, 함께 실행·보드 간 UART, 보드별 ST-LINK 실물 기록 — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, index.html, app.js 외 18
- `324f164` 1.7.0: 여러 STM32 보드, 사용법·HANDOFF·작업 로그 — README.md
- 문서만 바꾼 커밋 1개: `056e536`

## 1.8.0 (2026-10-28)

- `bd30a9d` PWM LED 밝기: 듀티비에 따른 LED 전류와 밝기 표시 — catalog-render.js, catalog-view.js, engine.js, esp32-sketch.js, render.js 외 3
- `2a605fc` 강의 예제: 배선 정리, 강의 과제 8개, 이름 정리, 라즈베리파이 직렬 입력 — fixed-run.js, lecture-examples.js, monitor.js, tests/unit
- `37b2cd4` 예제 목록을 Raspberry Pi·STM32·ESP32로 분류 — index.html, app.js, shell.css, shell.js, tests/e2e
- `52ec3cf` 1.8.0: 강의 예제 정리·과제·PWM LED 밝기·예제 분류, 사용법·HANDOFF·작업 로그 — README.md
- 문서만 바꾼 커밋 1개: `041e1a3`

## 1.8.1 (2026-10-28)

- `3666270` 디버그 시작: 보드 연결 때의 정지를 일시정지로 알리지 않음 — desktop/gdb-mi.cjs, tests/unit
- `2bd6526` ARM 빌드: newlib 시스템 함수 약한 정의로 링커 경고 제거 — desktop/native-build.cjs
- `57d7cfb` 1.8.1: 실물 보드 확인 기록, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `95a393c`

## 1.9.0 (2026-10-28)

- `658a340` ESP32 실물 빌드·업로드: Arduino CLI 컴파일, COM 포트 업로드, 직렬 모니터 — desktop/esp32-build.cjs, desktop/main.cjs, desktop/native-build.cjs, desktop/native-ide.cjs, desktop/preload.cjs 외 4
- `ac42208` 1.9.0: ESP32 실물 빌드·업로드 사용법, HANDOFF, 작업 로그 — README.md
- 문서만 바꾼 커밋 1개: `5aae309`

## 1.9.1 (2026-10-28 ~ 2026-10-29)

- `9fd868c` ESP32 업로드 뒤 다운로드 모드 재부팅 안내 — desktop/esp32-build.cjs, desktop/native-ide.cjs, tests/unit
- `50ef6b3` 1.9.1: ESP32 BOOT 버튼 업로드 실물 확인, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `56f2777`

## 1.9.2 (2026-10-29 ~ 2026-11-02)

- `c0cadba` Raspberry Pi 5 GPIO19 설명을 PWM0으로 수정 — devboards.js
- `c782bb7` 배선이 연결된 핀에도 GPIO 번호 툴팁 표시 — app.js, tests/e2e
- `6bb0d09` 1.9.2: 배선이 연결된 핀의 GPIO 툴팁, 사용법·HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `208ccb9` `16aa8af`

## 1.10.0 (2026-11-02)

- `a303fcd` minimatch·glob 보안 권고 해결: 빌드 도구 의존성 overrides — 설정 파일
- `3af0798` 블루투스·Wi-Fi 모듈(HC-05·HC-06·ESP-01)과 보드 간 통신 예제 — app.js, buses.js, catalog-defs.js, catalog-electrical.js, catalog-model.js 외 22
- `fe8889c` 1.10.0: 블루투스·Wi-Fi 모듈, 사용법·HANDOFF·작업 로그 — README.md
- 문서만 바꾼 커밋 1개: `37feff1`

## 1.11.0 (2026-11-02 ~ 2026-11-03)

- `f9d0d4b` 배선이 연결된 STM32 핀도 우클릭으로 핀 설정 열기 — app.js, tests/e2e
- `44525b4` 문서의 오래된 수치와 설명 정리 — PRODUCT.md, README.md
- `d73f307` 장치 목록·갤러리 생성 스크립트와 JSON 원본 일치 — scripts/build-device-reference.mjs, scripts/build-model-gallery.mjs, tests/unit
- `990e9b8` 주간 보안·전체 예제 검사, Dependabot, 권한 없는 PC의 심볼릭 링크 검사 생략 — .github/dependabot.yml, .github/workflows/weekly-check.yml, tests/unit
- `cd22c7a` Electron 45.2.1, electron-builder 26.18.0, Playwright 1.64.1로 업데이트 — 설정 파일
- `03a74f6` 직렬 모니터에서 ESP32 스케치와 다른 STM32 보드로 입력 보내기 — app.js, esp32-sketch.js, monitor.js, stm32-boards.js
- `7d56c91` 펌웨어 에뮬레이터의 보드 간 UART — firmware-session.js, stm32-boards.js, tests/firmware
- `c9b9d64` STM32 보드끼리 I²C·SPI 통신과 예제 — app.js, buses.js, hal.js, stm32-boards.js, wireless-examples.js 외 1
- `06e4a7e` 로직 분석기에서 실행 중인 보드 고르기 — logic-analyzer.js, tests/e2e
- `a6834eb` 폴더 프로젝트에 다른 보드의 소스 파일 저장 — desktop/workspace.cjs, tests/unit
- `9892eca` 무선 통신 확장: 패킷 손실, ESP-01 패스스루, 스마트폰·공유기 PC, ESP32 자체 BluetoothSerial·WiFi — README.md, app.js, esp32-sketch.js, monitor.js, parser.js 외 7
- `8a0151c` 속성 패널을 inspector.js로 분리 — app.js, inspector.js
- `7939d15` 1.11.0: 업데이트 후보 반영, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `545cb96` `30b3c2b`

## 1.11.1 (2026-11-03)

- `5112e5d` Release 검증: 작성자 정정 뒤에도 같은 파일의 커밋이면 통과 — scripts/verify-release.ps1
- `fbfaa0b` 1.11.1: 커밋 작성자 정정 뒤 다시 게시, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 2개: `6659592` `9db312d`

## 1.12.0 (2026-11-03)

- `4f3483c` 속성 패널에서 바꾼 부품 값이 반영되지 않던 문제 수정 — inspector.js, tests/e2e
- `204a2c6` ESLint 정적 검사(정의되지 않은 이름·중복 키 등)와 CI 단계 — .github/workflows/build-windows.yml, eslint.config.js, sdcard.js, tests/unit
- `b1e122b` 주간 점검 워크플로 제거 — .github/workflows/weekly-check.yml
- `0c0a872` CI에서 예제 ESP32 스케치를 Arduino CLI·esp32 코어로 빌드 — .github/workflows/build-windows.yml, tests/toolchain
- `a9057ea` MIT 라이선스, 배포 묶음에 LICENSE 포함, Electron 고지 버전 갱신 — LICENSE, README.md, THIRD_PARTY_NOTICES.md, scripts/clean-build.cjs, scripts/prepare-artifact.cjs
- `a66d742` 펌웨어 에뮬레이터에서 보드 간 I²C·SPI(슬레이브 레지스터 동작) — emu/stm32f446, firmware-session.js, stm32-boards.js, tests/toolchain
- `d886ed6` 라즈베리파이 main.py를 Python으로 실행(gpiozero·RPi.GPIO) — app.js, fixed-run.js, inspector.js, lecture-examples.js, rpi-python.js 외 2
- `dca2364` 인터넷 쪽 MQTT 브로커·웹 서버, ESP32 HTTPClient·PubSubClient와 예제 — .github/workflows/build-windows.yml, app.js, esp32-sketch.js, parser.js, wireless-examples.js 외 3
- `1b8ea43` 회로 연결 구조를 실행 중 재사용해 여러 보드 시뮬레이션 성능 개선 — engine.js, tests/unit
- `6436567` 공통 함수($·esc·clamp)를 common.js 하나로 — app.js, board-picker.js, catalog-render.js, common.js, devboards.js 외 15
- `251eb77` main.py의 input() 프롬프트를 실행 로그에 표시, E2E 기대값을 Python 실행에 맞춤 — rpi-python.js, tests/e2e
- `11021af` app.js를 기능별 모듈로 분리: 상태 객체 state, 이벤트 처리 함수, 시작 연결만 남긴 app.js — app-canvas.js, app-circuit.js, app-core.js, app-editor.js, app-examples.js 외 6
- `d01ae2a` 1.12.0: 추가 개선 반영, HANDOFF·README·작업 로그 — README.md
- 문서만 바꾼 커밋 2개: `a86a7a1` `a2909a4`

## 1.12.1 (2026-11-03)

- `8c87163` ESLint 10.14.0으로 업데이트 (Dependabot PR #4) — 설정 파일
- `7aa9ae0` 예제 목록 항목을 한 줄로: 이름과 분류 태그를 같은 줄에 — shell.css, shell.js
- `dda7300` 강의·보드 간 통신 예제 코드의 들여쓰기를 4칸으로(들여쓰기만) — c-format.js, lecture-examples.js
- `6d6314d` 1.12.1: 예제 목록 한 줄, 예제 코드 4칸 들여쓰기, ESLint 10.14.0 — 설정 파일
- 문서만 바꾼 커밋 2개: `9466359` `14a3e04`

## 1.12.2 (2026-11-04)

- `3560681` 보드 기록 실패 시 OpenOCD 출력에서 원인과 할 일 안내(ST-LINK 드라이버 없음 등) — desktop/native-ide.cjs, tests/unit
- `42dc86b` 1.12.2: 보드 기록 실패 안내, HANDOFF·작업 로그 — 설정 파일
- 문서만 바꾼 커밋 1개: `3a4368e`

## 1.12.3 (2026-11-04)

- `7900b62` 빌드 구성 기본값을 Release로, 디버그 시작은 항상 Debug로 빌드 — native-ide-ui.js
- `2ea49e7` 실행 버튼 옆 실행 대상 메뉴, 연결된 실물 보드를 기본 실행 대상으로 — desktop/main.cjs, native-ide-ui.js, shell.css, shell.js, tests/e2e
- `e8cd91e` 1.12.3: 실행 대상 메뉴, 실물 보드 자동 선택, Release 기본 — 설정 파일

## 1.13.0 (2026-11-04)

- `0203021` 외부 UART 장치 예제를 USART1(D8/D2)로, USART 동기 예제는 USART1 CK PA8 — advanced-examples.js, app-editor.js, app-examples.js, app.js, catalog-advanced-examples.js 외 8
- `c7b2cb2` NUCLEO-64 회로도(MB1136 C-04) 기본 솔더 브리지와 LD2·B1 부하 반영 — app-canvas.js, devboards.js, device-assistance.js, engine.js, pins.js 외 2
- `498c53c` 1.13.0: NUCLEO-64 회로도 기본 연결, 1.12.3 공개 배포 검증 기록 — 설정 파일
- 문서만 바꾼 커밋 2개: `5cef82d` `8b9d370`

## 1.13.1 (2026-11-04)

- `9dc97e5` E2E는 숨긴 다크 창으로 실행, 기능 확인 방식 AGENTS.md에 기록 — AGENTS.md, desktop/main.cjs, tests/e2e
- `b7f7685` 실행 대상 메뉴를 버튼·바깥 클릭·Esc·창 전환에서 닫고, 새로 연결된 보드는 종류가 달라도 실행 대상으로 — native-ide-ui.js
- `1e007c9` HAL 코드 다시 생성 때 USER CODE BEGIN~END 구간 유지, 생성 코드에 사용자 구간 추가 — index.html, c-source-edit.js, hal-generator.js, pinout-ui.js, tests/unit
- `46972a2` 실행 중 예제를 고르면 정지하고 적용, 실행 중 편집기 읽기 전용 안내 — app-examples.js, app-view.js, code-editor.js
- `24856ec` 도움말 → 업데이트 로그 창: 최신순, 검색, 5개씩 페이지 — app.js, shell.css, shell.js, update-log-data.js, update-log-ui.js 외 3
- `1037d3d` 자동 완성 목록·툴팁 색을 테마에서 대비를 계산해 지정 — colorscheme.js, tests/unit
- `dd3d033` 1.13.1: 자동 완성 목록 색 대비 — update-log-data.js
- 문서만 바꾼 커밋 1개: `5cc758f`

## 1.13.2 (2026-11-04)

- `83e99a2` 시뮬레이터에 sprintf·snprintf와 문자열·메모리 복사 함수 추가 — hal-stdio.js, hal.js, tests/interp
- `84123c0` ARM 빌드 실패 메시지에 첫 컴파일 오류 표시 — desktop/native-build.cjs
- `322ac0f` 1.13.2: 시뮬레이터 sprintf·snprintf, 빌드 실패 첫 오류 — update-log-data.js
- 문서만 바꾼 커밋 2개: `504cef1` `2a6efd3`

## 1.14.0 (2026-11-04)

- `96f0765` 시뮬레이터를 ARM GCC 빌드로 실행, 도구가 없으면 설치 창 — app-run.js, ide-ui.js, native-ide-ui.js, shell.js, tests/e2e
- `8f9c742` 1.14.0: 시뮬레이터 ARM GCC 빌드, 1.13.2 공개 배포 검증 기록 — update-log-data.js

## 1.14.1 (2026-11-04)

- `65d7b97` 패키지 검사의 시뮬레이터 예제 실행을 내장 해석기로, 창 숨김 — tests/release
- `d35c134` CI를 병렬 작업으로 나누고 Arduino·Electron 다운로드 캐시 — .github/actions/arm-toolchain/action.yml, .github/workflows/build-windows.yml, tests/release
- `da57e3b` 실행 대상 메뉴: 더블클릭의 둘째 클릭은 무시 — native-ide-ui.js, tests/e2e
- `e3f0603` 1.14.1: 실행 대상 메뉴 더블클릭 — update-log-data.js
- 문서만 바꾼 커밋 3개: `56770c1` `b744bda` `883b40c`

## 1.14.2 (2026-11-04)

- `7d65cb8` E2E 창을 숨기지 않고 다른 창 뒤에 포커스 없이 표시 — tests/e2e
- `659902b` 닫힌 실행 대상 메뉴가 계속 그려지던 CSS 수정, 닫힌 팝오버 숨김 E2E — shell.css, tests/e2e
- `14ffe78` 1.14.2: 닫힌 실행 대상 메뉴 표시 수정 — update-log-data.js
- 문서만 바꾼 커밋 4개: `5abb219` `f5edae9` `9618bf9` `349b9cc`

## 1.15.0 (2026-11-04)

- `5331e16` UART를 켜면 NVIC 인터럽트도 켜고 main.c에 IRQ 핸들러 작성 — desktop/native-build.cjs, c-source-edit.js, hal-generator.js, irq-handlers.js, pinout-ui.js 외 3
- `cc22f0d` 1.15.0: UART 인터럽트와 IRQ 핸들러 자동 작성 — update-log-data.js
- 문서만 바꾼 커밋 1개: `f078f11`

## 1.16.0 (2026-11-04 ~ 2026-11-05)

- `760ec62` Pinout을 CubeMX처럼: NVIC 탭·주변장치 NVIC Settings, GPIO mode·속도, 핀 클릭 신호 메뉴 — index.html, device-assistance.js, gpio-config.js, hal-generator.js, hal.js 외 9
- `8931d25` 1.16.0(로컬): CubeMX식 NVIC·GPIO·핀 메뉴 문서와 버전 — update-log-data.js
- 문서만 바꾼 커밋 5개: `0a45d19` `0942c0e` `b024ed9` `2e2f463` `19233b0`

## 1.17.0 (2026-11-05)

- `5ed847f` 정의로 이동(Ctrl+클릭·F12): STM32Cube SDK 원본을 읽기 전용 탭으로, Alt+←/→, 코드 개요(Outline) — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, desktop/sdk-index.cjs, c-symbols.js 외 8
- `6ac4aa6` 1.17.0: 정의로 이동과 코드 개요 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 2개: `96c0a87` `cb7a0ae`

## 1.17.1 (2026-11-05)

- `69a75d8` 빌드 파일 읽기 전용 보기: Core · Startup(it.c·syscalls.c·sysmem.c·system·startup), 빌드와 같은 코드 — desktop/native-build.cjs, desktop/sdk-index.cjs, build-environment.js, code-editor.js, ide-ui.js 외 4
- `006e74f` 1.17.1: 빌드 파일 읽기 전용 보기 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `79945ee`

## 1.18.0 (2026-11-05)

- `729d517` Pinout System Core › SYS: Debug Serial Wire, Timebase SysTick, PA13/PA14를 SYS 신호로 표시 — pinout-ui.js, preferences.css, style.css, tests/e2e
- `72cf80e` 1.18.0: System Core › SYS 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `99db240`

## 1.18.1 (2026-11-05)

- `8bea558` 패널 글자 복사: 글자 선택이 있으면 Ctrl+C는 글자 복사, 패널 Ctrl+A, 오른쪽 클릭 복사 메뉴 — desktop/main.cjs, app-keyboard.js, tests/e2e
- `5e5ee77` 실행 때 하단 패널을 빌드 탭으로 바꾸지 않음(검사 실패는 출력에 안내) — app-run.js, native-ide-ui.js, tests/e2e
- `58b6db9` 1.18.1: 패널 복사·빌드 탭 자동 이동 제거 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `31856c6`

## 1.18.2 (2026-11-05)

- `23e402d` 자동완성에 STM32Cube SDK의 HAL·CMSIS 이름(HAL_TIM_Base_Start_IT 등) — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, desktop/sdk-index.cjs, code-editor.js 외 2
- `06dee04` 1.18.2: SDK 이름 자동완성 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `52a1e6b`

## 1.18.3 (2026-11-05)

- `5452244` 보드 구성 초기화가 main.c도 기본 설정의 초기 코드로 초기화 — index.html, app-circuit.js, board-reset.js, tests/e2e, tests/unit
- `853bf22` 1.18.3: 보드 구성 초기화 코드 포함 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `5ba44b8`

## 1.19.0 (2026-11-05)

- `1d190f0` 코드 개요: 한 선언의 여러 변수를 각각 표시 — c-symbols.js, tests/unit
- `fce41c2` 변수 그래프 탭(STM Studio 방식): 해석 실행·ELF 에뮬레이터의 전역 변수 값을 시간에 따라 표시 — app.js, debug-tools.js, firmware-session.js, project.js, session.js 외 9
- `d2f7b0f` 1.19.0: 변수 그래프 문서·버전 — README.md, update-log-data.js
- 문서만 바꾼 커밋 1개: `4fab605`

## 1.20.0 (2026-11-05 ~ 2026-11-06)

- `929ee2e` 에뮬레이터: Machine 버스 지정, Cortex-M33 MSPLIM/PSPLIM, 분기 추가 사이클 설정 — emu
- `ccb2a20` RA6E1 펌웨어 에뮬레이터: 메모리 맵·CGC·PORT/PFS·ICU/IELSR·FCACHE·RTC — emu/ra6e1
- `911cb71` Renesas FSP: RA6E1 프로필·RASC 방식 생성 파일·ARM GCC 빌드·도구 설치 — desktop/main.cjs, desktop/native-build.cjs, desktop/ra-build.cjs, desktop/tool-installer.cjs, desktop/tool-manifest-fsp.json 외 3
- `aab1840` FPB-RA6E1 보드: 프로젝트·헤더 핀·보드 부품·그림·실행 경로·Pins 설정·FSP 예제 — app-canvas.js, app-circuit.js, app-editor.js, app-examples.js, app-view.js 외 16
- `e93f30d` FPB-RA6E1 시험·고정 ELF·CI의 FSP 설치 — .github/actions/arm-toolchain/action.yml, .github/workflows/build-windows.yml, scripts/emu/build-ra6e1-fixtures.mjs, tests/e2e, tests/firmware 외 3
- `6c26147` 1.20.0: FPB-RA6E1 문서·버전 — README.md, update-log-data.js
- 문서만 바꾼 커밋 5개: `6441ad1` `3ec1495` `d8368a4` `3a5b082` `79d38a3`

## 1.21.0 (2026-11-06)

- `58d707b` ADC1 Continuous Conversion Mode: Pinout 설정·생성 코드·.ioc·해석기 연속 변환과 단일 모드 안내 — .github/workflows/build-windows.yml, hal-generator.js, hal.js, mcu-config.js, pinout-ui.js 외 3
- `b9ef3e9` 1.21.0: ADC 연속 변환 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 3개: `dfacf6f` `9fb884e` `d699a92`

## 1.22.0 (2026-11-06)

- `beb09d3` FPB-RA6E1 SCI UART: Pins 주변장치 모드·g_uartN 생성·SCI 에뮬레이터 모델·UART 부품 송수신·에코 예제 — scripts/emu/build-ra6e1-fixtures.mjs, app-editor.js, app-examples.js, emu/ra6e1, firmware-session.js 외 9
- `3530d60` FPB-RA6E1 GPT: GTIOC 핀·g_timerN(PWM·주기) 생성·GPT 에뮬레이터 모델·Pins GPT 설정·PWM 밝기 보드 LED·예제 — app-view.js, emu/ra6e1, ra-config.js, ra-examples.js, ra-generator.js 외 6
- `d32a335` 장치 Docs: FPB-RA6E1(FSP) 프로젝트에서 부품 선택 시 STM32 HAL 예제 생성 오류(PA0) 대신 안내 표시 — device-docs-ui.js
- `bd0271e` FPB-RA6E1 ADC12: AN 채널 핀·g_adc0 생성·ADC 에뮬레이터 모델·Pins ADC 설정·가변저항 예제 — emu/ra6e1, ra-config.js, ra-examples.js, ra-generator.js, ra-pinout-ui.js 외 4
- `7e4d27c` FPB-RA6E1 AGT: g_agtN 주기 타이머(PCLKB·LOCO) 생성·AGT 에뮬레이터 모델·예제, RA 클록 주파수 한계·비율 검증 — emu/ra6e1, ra-config.js, ra-examples.js, ra-generator.js, tests/firmware 외 2
- `5365154` RA Configuration 대화상자: Clocks 탭(HOCO·PLL·분주·한계)과 Stacks 탭(FSP 인스턴스 목록, AGT·주기 GPT 추가·삭제) — ra-pinout-ui.js, shell.css, tests/e2e
- `c00205d` FPB-RA6E1 IIC: SCL·SDA 핀·g_i2c_masterN 생성·RIIC 마스터 에뮬레이터 모델(I²C 부품 연결)·Pins IIC 설정·I²C 메모… — emu/ra6e1, ra-config.js, ra-examples.js, ra-generator.js, ra-pinout-ui.js 외 4
- `dd69762` 1.22.0: FPB-RA6E1 주변장치·Clocks·Stacks 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `d417ba5`

## 1.23.0 (2026-11-06)

- `05c5a8f` FPB-RA6E1 FSP 원본 색인: hal_entry.c에서 정의 이동(F12·Ctrl+클릭)과 자동완성이 Renesas FSP 폴더(ra/fsp·BSP·CM… — desktop/sdk-index.cjs, tests/e2e, tests/unit
- `5a75148` FPB-RA6E1 실물 보드: J-Link OB 감지·J-Link Commander로 기록·JLinkGDBServer로 디버그, 개발 도구에 SEGGER J-L… — desktop/gdb-mi.cjs, desktop/jlink.cjs, desktop/native-build.cjs, desktop/native-ide.cjs, native-ide-ui.js 외 1
- `e99e4b3` RA FSP 원본 E2E: 자동완성 확인 이름을 목록에 보이는 항목으로, 정규식 이스케이프 수정 — tests/e2e
- `bc9bdf0` USART Parameter Settings: Word Length·Parity·Stop Bits·Data Direction·Over Sampling(Pinou… — .github/workflows/build-windows.yml, firmware-session.js, hal-generator.js, hal.js, mcu-config.js 외 4
- `b2e58d2` SPI1 Parameter Settings: CPOL·CPHA(SPI mode 0~3)·Data Size 8/16·First Bit(Pinout·생성 코드·.i… — .github/workflows/build-windows.yml, hal-generator.js, hal.js, mcu-config.js, pinout-ui.js 외 3
- `8685030` 1.23.0: FSP 원본 색인·J-Link·USART/SPI 설정 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `021d563`

## 1.24.0 (2026-11-06)

- `4f7a8d0` TIM PWM 채널별 Pulse·CH Polarity·PWM mode 1/2와 I2C1 Parameter Settings(Primary Address·Fast … — .github/workflows/build-windows.yml, hal-generator.js, hal-timers.js, hal.js, mcu-config.js 외 4
- `e563039` 1.24.0: TIM PWM 채널별 설정·I2C1 Parameter Settings 문서·버전 — update-log-data.js
- 문서만 바꾼 커밋 1개: `29c1bac`

## 1.24.1 (2026-11-06)

- `9b074f2` ADC 단일 변환 안내를 ARM GCC 에뮬레이터(F446·F103)에도: Start 없이 DR을 다시 읽는데 입력이 바뀌면 한 번 알림, 안내를 출력 로그에 … — app-run.js, emu/stm32f103, emu/stm32f446, firmware-session.js, tests/e2e 외 1
- `5bc04ab` 1.24.1: GCC 엔진 ADC 단일 변환 안내 문서·버전 — update-log-data.js

## 1.25.0 (2026-11-06)

- `2669199` ARM 빌드 디버그 정보를 DWARF 4로(-gdwarf-4, 툴체인 libgcc는 디버그 정보를 뺀 사본으로 링크): STM Studio가 firmware.e… — .github/workflows/build-windows.yml, desktop/native-build.cjs, tests/toolchain
- `f86cd26` FPB-RA6E1 에뮬레이터 디버그: main.c 중단점을 src/hal_entry.c로 잇고, --gc-sections로 0번지에 남은 줄 정보가 실제 코드를… — emu, firmware-session.js, tests/firmware
- `973ba61` FPB-RA6E1 실물 보드 확인(J-Link V9.92): 서브클록 미연결(E25/E26 열림)로 BSP_CLOCK_CFG_SUBCLOCK_POPULATED … — desktop/gdb-mi.cjs, desktop/jlink.cjs, desktop/native-ide.cjs, ra-generator.js, tests/fixtures
- `d0b9dc1` 입력 중 자동완성: clangd isIncomplete 전달, 질의 전에 편집 내용 동기화, 치는 중인 단어와 Monaco 단어 목록을 후보에서 뺌 — code-editor.js, native-ide-ui.js, tests/e2e
- `18f3780` 기능 목록 4번: CubeIDE의 printf float(-u _printf_float) 프로젝트 설정 — 새 프로젝트는 꺼짐, 툴바 스위치, %f를 쓰는데 꺼… — .github/workflows/build-windows.yml, desktop/native-build.cjs, desktop/ra-build.cjs, app-run.js, device-assistance.js 외 10
- `7992dcf` 기능 목록 6번: main.c에 쓴 인터럽트 핸들러가 NVIC를 켠 줄이면(또는 SysTick_Handler) 문제 탭에 CubeIDE의 it.c와 중복(mul… — app-view.js, circuit-diagnostics.js, irq-duplicates.js, tests/e2e, tests/unit
- `6cff13b` 기능 목록 5번: STM32 핀 과전압 경고 — 5 V 비허용(TT·TTa) 핀에 3.6 V 초과, 5 V 허용(FT) 핀에 5.5 V 초과, ADC 모드 FT… — app-run.js, app-view.js, circuit-diagnostics.js, pin-tolerance.js, tests/e2e 외 1
- `0763259` 1.25.0: 기능 목록 2·4~8번 문서·버전(printf float, it.c 핸들러 중복 안내, 핀 과전압, 입력 중 자동완성, DWARF 4, FPB-R… — update-log-data.js
- 문서만 바꾼 커밋 5개: `63f8266` `a90a0b0` `b7ea664` `eae8c33` `37d5e9b`

## 1.26.0 (2026-11-06)

- `d53e6a7` 기능 목록 3번: CubeMX Clock Configuration(클록 트리) — Pinout Clock 탭에서 HSI/HSE(ST-LINK MCO BYPASS… — .github/workflows/build-windows.yml, index.html, catalog-peripherals.js, clock-tree.js, clock-ui.js 외 11
- `54e33d9` 기능 목록 3번: ADC1 Sampling Time(Rank 1) 선택 — Pinout ADC1 카드에서 고르고 한 번 변환 시간 표시, sConfig.Samp… — .github/workflows/build-windows.yml, hal-generator.js, mcu-config.js, pinout-ui.js, tests/e2e 외 2
- `79f13fc` 1.26.0 문서·버전: 클록 트리(Clock 탭)·ADC1 Sampling Time — HANDOFF, FEATURES 3번, CUBEMX-GAPS, CLOC… — update-log-data.js
- 문서만 바꾼 커밋 3개: `2f67d3b` `37179d7` `7821ff4`

## 1.27.0 (2026-11-06 ~ 2026-11-09)

- `1c247ff` 에뮬레이터 타이머: 채널 출력 켜기(CCxE)·비교/캡처 전환(CCxS)에도 핀 상태를 다시 알림 — 타이머 클록 전 MX_GPIO_Init로 AF가 된 채널 … — emu/stm32f446
- `8f9cd39` .ioc 가져오기: CubeMX가 Java properties로 이스케이프한 키(TIM2.Pulse-PWM\ Generation1\ CH1, ADC1.Sampl… — mcu-config.js
- `bb6b5e3` 기능 목록 3번: TIM Output Compare·Counter Mode — Pinout 타이머 카드에 출력 비교 모드(채널별 Mode Frozen/Activ… — .github/workflows/build-windows.yml, hal-generator.js, hal-timers.js, hal.js, mcu-config.js 외 7
- `1a1a5c6` printf float 칸 없앰: printf의 실수 출력을 늘 켬 — 툴바 printf float 칸, 실행 때 %f 안내, 예제 적용 때 켜기를 지움. AR… — .github/workflows/build-windows.yml, desktop/native-build.cjs, desktop/ra-build.cjs, app-run.js, device-assistance.js 외 10
- `bc3d163` DS3231 RTC 모듈(ZS-042) 부품과 DS3231 레지스터 모델 — 파란 기판에 왼쪽 6핀(32K·SQW·SCL·SDA·VCC·GND)·오른쪽 4핀(통… — buses.js, catalog-buses.js, catalog-defs.js, catalog-model.js, catalog-protocol-examples.js 외 14
- `99c13a8` 1.27.0 문서·버전: TIM Output Compare·Counter Mode, printf float 늘 켬(칸 제거), DS3231 ZS-042 모듈과 … — update-log-data.js
- 문서만 바꾼 커밋 1개: `d1540f9`

## 1.28.0 (2026-11-09)

- `801b15d` 기능 목록 3번: TIM6/TIM7 기본 타이머(NUCLEO-F446RE) — Pinout 카드(Prescaler·Period·TRGO Trigger Event… — .github/workflows/build-windows.yml, device-assistance.js, example-port.js, hal-generator.js, hal-nvic.js 외 13
- `5a21bf4` 부품 이름: 모델명이 숫자로 끝나면 번호를 붙여 쓰지 않음 — DS3231, DS3231-2 (전에는 DS32311, DS32312). MCP4725·ADS11… — app-circuit.js
- `87e2617` DS3231 ZS-042 모듈: 왼쪽 6핀 직각 헤더를 기판 밖 두 칸(5 mm)으로 내어 다리를 그리고, 오른쪽 통과 핀 4개(SCL·SDA·VCC·GND)를… — catalog-defs.js, catalog-topology.js, device-catalog-data.js, part-art.js, project.js 외 1
- `4f21d04` 1.28.0 문서·버전: TIM6/TIM7 기본 타이머, DS3231 모듈 다리·우측 핀 제거·이름 — 업데이트 기록·HANDOFF·IDE·FEATURES·CU… — update-log-data.js
- 문서만 바꾼 커밋 1개: `7afa623`

## 1.28.1 (2026-11-09)

- `f096016` ARM GCC 빌드 속도: 소스를 CPU 수만큼(최대 8개) 동시에 컴파일하고, 디버그 정보를 뺀 libgcc.a를 빌드마다 새로 만들지 않고 임시 폴더에 한 … — desktop/native-build.cjs
- `1604269` CI: E2E를 3묶음으로 나누고 node --test-shard로 파일을 고르게 나눔 — 고정 목록이라 새 파일이 모두 2묶음에 들어가 5.5분 대 1.5분으… — .github/workflows/build-windows.yml
- `16c556f` CI 패키지: electron-builder가 받는 7-Zip·NSIS를 캐시하고, 빌드가 실패하면 한 번 다시 시도 — 1.28.0 CI가 NSIS 다운로드 … — .github/workflows/build-windows.yml
- `290392b` Release 확인: 게시한 파일을 받아 보는 단계가 일시적인 502·503·504면 최대 4번 다시 시도 — 1.28.0은 Release가 게시된 뒤 이 확인… — scripts/verify-release.ps1
- `f165888` 1.28.1 문서·버전: ARM GCC 빌드 속도, CI E2E 3묶음·패키지 캐시·재시도, 게시 확인 재시도. 1.28.0 게시 확인 기록(GitHub 504… — update-log-data.js

## 1.28.2 (2026-11-09)

- `221b3d8` CI: Electron 실행 파일 받기를 일시적인 오류면 최대 4번 다시 시도 — 1.28.1 CI의 E2E 1/3이 GitHub 504로 시험 전에 실패한 것 — .github/workflows/build-windows.yml
- `060e47a` 부품 목록: 카드가 세로 flex 목록에서 줄어들지 않게 함 — 좁은 패널에서 접힌 이름·설명이 카드 밖으로 넘쳐 다음 카드와 겹치던 것 — shell.css, tests/e2e
- `e8a615d` 1.28.2 문서·버전: 부품 목록 카드 겹침 수정, CI Electron 받기 재시도. 1.28.1 게시 확인 기록 — update-log-data.js

## 1.29.0 (2026-11-09)

- `e74556e` 에뮬레이터 RTC: STM32F446 알람 A/B(ALRMAR/ALRMBR 마스크·WDSEL, 1 Hz마다 비교, EXTI 17)와 RTC_ISR[13:8] 플… — emu/stm32f103, emu/stm32f446
- `366e454` 기능 목록 3번: RTC(두 보드) — Pinout RTC 카드(클록 원본 LSE/LSI, 달력 시각·날짜, 알람 A와 F446 마스크, F446 WakeUp·… — .github/workflows/build-windows.yml, catalog-peripherals.js, hal-generator.js, hal-nvic.js, hal-rtc.js 외 15
- `cb92ce2` 시험: STM32F103RB 주변장치 목록에 RTC — tests/unit
- `bc3155c` 1.29.0 문서·버전: RTC(두 보드) — HANDOFF·IDE·FEATURES·CUBEMX-GAPS·WORKLOG — 설정 파일
- 문서만 바꾼 커밋 1개: `482d017`

## 1.30.0 (2026-11-09)

- `5ca7d4f` CI 툴체인: ARM GCC·STM32Cube 드라이버·FSP를 Actions 캐시에 두고(작업마다 GitHub Releases에서 받던 것), 받기와 git … — .github/actions/arm-toolchain/action.yml
- `cef5979` 에뮬레이터 DAC(STM32F446): 12비트 2채널(PA4·PA5, 3.3 V), DHR→DOR, TIM6/7/2/4/5/8 TRGO·EXTI9·소프트웨어 … — emu/stm32f446
- `8eefdf0` 기능 목록 3번: DAC(NUCLEO-F446RE) — Pinout DAC 카드(OUT1 PA4·OUT2 PA5, Trigger, Output Buffer, N… — .github/workflows/build-windows.yml, desktop/native-build.cjs, dac-config.js, dac-ui.js, gpio-config.js 외 14
- `1b21962` 1.30.0 문서·버전: DAC(NUCLEO-F446RE) — 업데이트 기록·HANDOFF·IDE·FEATURES·CUBEMX-GAPS·WORKLOG — update-log-data.js
- 문서만 바꾼 커밋 1개: `fbb7bf8`

## 1.30.1 (2026-11-09 ~ 2026-11-10)

- `8ec6c3f` .ioc만 가져올 때 main.c도 생성: Pinout 설정만 바뀌고 코드는 그대로라 적용이 안 된 것처럼 보이던 것 — Pinout의 코드 생성 버튼과 같은 … — app-editor.js, firmware-import.js, tests/e2e, tests/unit
- `1fab30c` 1.30.1 문서·버전: .ioc만 가져올 때 main.c도 생성 — update-log-data.js
- 문서만 바꾼 커밋 1개: `17f8be7`

## 1.31.0 (2026-11-10)

- `1d4b6d6` IWDG·WWDG(두 보드): Pinout 카드·설정 검사·MX_IWDG_Init/MX_WWDG_Init·WWDG_IRQHandler·Early wakeup 콜… — .github/workflows/build-windows.yml, emu/stm32f103, emu/stm32f446, hal-generator.js, hal-source.js 외 13
- `1194f3f` 1.31.0 문서·버전: IWDG·WWDG(두 보드) — update-log-data.js
- 문서만 바꾼 커밋 2개: `78768f6` `8b99fb6`

## 1.32.0 (2026-11-10)

- `404f66c` I2C2·SPI2(두 보드)와 I2C3·SPI3(F446RE): 핀 경로·AF(ST 핀 데이터 대조)·설정 검사·생성(hi2c2/hspi3, 인터럽트 핸들러)·… — .github/workflows/build-windows.yml, bus-config.js, emu/stm32f446, gpio-config.js, hal-generator.js 외 9
- `70b9414` 1.32.0 문서·버전: I2C2·SPI2(두 보드), I2C3·SPI3(F446RE) — 1.31.0 게시 확인 기록 포함 — update-log-data.js
- 문서만 바꾼 커밋 1개: `236b74f`

## 1.33.0 (2026-11-10)

- `616ddac` E2E peripheral-params: I2C1·SPI1 매개변수 선택자를 인스턴스로 한정(I2C2·SPI2 카드가 생겨 둘에 걸림) — tests/e2e
- `f949d71` 다시 생성할 때 USER CODE 구역 밖의 사용자 코드 유지(기능 목록 9번): 함수·전역·#include를 구역 안으로 옮긴 뒤 생성(#include→Inc… — app.js, c-source-edit.js, firmware-import.js, hal-examples.js, pinout-ui.js 외 2
- `443094e` 고급 타이머 TIM1(두 보드)·TIM8(F446RE): CH1~4·상보 출력 CHxN 경로, Repetition Counter·Dead Time, 갱신(TIM… — .github/workflows/build-windows.yml, hal-generator.js, hal-nvic.js, hal-source.js, hal-timers.js 외 9
- `2dd85be` E2E tim-advanced: 코드 교체 확인 창을 닫고 오류 문구 확인 — tests/e2e
- `540f34a` 1.33.0 문서·버전: 다시 생성할 때 사용자 코드 유지(9번), TIM1·TIM8 — 1.32.0 게시 확인 기록 포함 — update-log-data.js

## 1.34.0 (2026-11-10)

- `b6cb70d` 에뮬레이터 정확도: 없는 주변장치 주소 접근을 이름으로 안내(USB_OTG_FS 등), NUCLEO-F103RB는 실제 메모리 크기(플래시 128 KB·RAM … — .github/workflows/build-windows.yml, emu, emu/stm32f103, emu/stm32f446, firmware-session.js 외 1
- `9af134e` NRST 헤더 핀: 회로에서 LOW로 당기면 MCU 리셋(내장 풀업 40 kΩ, 두 실행 엔진, RCC_FLAG_PINRST만 설정) — emu/stm32f446, engine.js, firmware-session.js, session.js, tests/interp 외 1
- `a198c0a` ADC1 다채널(Number Of Conversion·Rank별 채널, Scan)과 외부 트리거(타이머 TRGO), 모든 타이머의 TRGO 선택·One Puls… — .github/workflows/build-windows.yml, adc-config.js, hal-generator.js, hal-timers.js, hal.js 외 6
- `3a59e4f` CI 속도: 툴체인 시험을 3개 작업으로 나눔(가장 긴 작업 6.4분), E2E 4개 작업, ESP32 코어 컴파일 결과를 캐시에 보관 — .github/workflows/build-windows.yml, tests/toolchain
- `cb0b445` 1.34.0 문서·버전: ADC 다채널·외부 트리거, 타이머 TRGO·One Pulse, NRST 리셋, 에뮬레이터 안내 — 1.33.0 게시 확인 기록 포함 — update-log-data.js

## 1.35.0 (2026-11-10)

- `9ced7cb` 워치독 리셋이 수 ms 안에 계속 반복되면(타임아웃이 초기화보다 짧음) '실행 한도' 대신 원인을 알리고 멈춤 — 무작위 설정 검사에서 찾음 — hal-wdg.js, tests/interp
- `a88ea81` 상보 출력: CHxN 핀만 잡은 채널도 ConfigChannel 생성, 해석기에서 CHxN 단독·출력 비교의 상보 출력(HAL_TIMEx_OCN_Start) 지… — hal-generator.js, hal-timers.js, tests/interp
- `b07a6eb` CubeIDE 프로젝트를 폴더 구조 그대로(기능 목록 10번): 소스 이름에 폴더 경로 허용(Core/Src/app.c), 폴더 가져오기가 프로젝트 전체(Dri… — .github/workflows/build-windows.yml, desktop/gdb-mi.cjs, desktop/main.cjs, desktop/native-build.cjs, desktop/native-ide.cjs 외 9
- `1abee6e` 드래그 앤 드롭으로 파일·폴더 추가(기능 목록 12번): 창에 .c/.h/.cpp/.hpp를 놓으면 소스에 추가(같은 이름은 교체), .ioc·main.c가 있… — desktop/main.cjs, app-editor.js, app.js, file-drop.js, shell.css 외 2
- `877c2d7` 읽기 전용이던 파일을 프로젝트로 복사해 수정(기능 목록 11번): 앱이 빌드에 넣는 파일(it.c·syscalls.c·sysmem.c)과 SDK 소스·헤더 보기… — .github/workflows/build-windows.yml, desktop/native-build.cjs, code-editor.js, hal-source.js, ide-ui.js 외 2
- `4e214dd` .ioc를 가져오면 회로 초안 만들기(기능 목록 13번): 핀 기능·라벨로 부품 제안(출력→LED+330 Ω·부저, 입력→버튼, ADC→가변저항, PWM→LED… — index.html, app-editor.js, app.js, ioc-circuit-ui.js, ioc-circuit.js 외 3
- `4a915f5` 기능 10~13번 오류 수정: 폴더에 든 소스가 있는 프로젝트를 프로젝트 폴더로 저장, 회로 초안에서 보드 헤더에 없는 핀(PA2·PA3) 제외, 파일 목록의 … — desktop/workspace-transaction.cjs, desktop/workspace.cjs, ide-ui.js, ioc-circuit.js, update-log-data.js 외 2
- `d5f4237` 1.35.0 문서·버전: 기능 목록 10~13번(폴더 구조, 드래그 앤 드롭, 모든 파일 수정, .ioc로 회로 초안)과 오류 수정 — 1.34.0 게시 확인 … — 설정 파일

## 1.36.0 (2026-11-10)

- `cd0cb29` Pinout 설정을 CubeMX .ioc로 내보내기: 핀·GPIO 속성·주변장치 매개변수·DMA·NVIC·클록 트리를 CubeMX 키 이름으로 저장(Pinout… — desktop/main.cjs, desktop/preload.cjs, index.html, app.js, ioc-export.js 외 3
- `ba919f7` CI 속도: ESP32 스케치 빌드를 2개 작업으로 나눔(1.35.0에서 가장 긴 작업 5.8분), 스케치별 빌드 시간 출력 — .github/workflows/build-windows.yml, tests/toolchain
- `a2f2e8b` 내장 해석기 C 문법: typedef struct(이름 없는 것·태그 있는 것·기존 구조체 별칭), 함수형 매크로(#define SQ(x) …) 전개, <mat… — c-expression-type.js, hal-source.js, parser.js, runtime.js, tests/interp 외 1
- `1d14d5f` 1.36.0 문서·버전: .ioc 내보내기, 해석기 C 문법 보강, ESP32 CI 분할 — 기능 목록 3번 닫음, 1.35.0 게시 확인 기록 포함 — update-log-data.js

## 1.37.0 (2026-11-10)

- `0b49eb1` 무작위 RTC·DAC 설정 검사에서 찾은 오류: 생성된 TIM6_DAC_IRQHandler의 HAL_DAC_IRQHandler를 해석기가 거부, .ioc 내보내… — hal-dac.js, ioc-export.js, tests/interp
- `144862a` CI 속도: 툴체인 시험을 측정 시간으로 균형 잡은 3묶음으로 실행(scripts/toolchain-shard.mjs) — --test-shard는 196·99… — .github/workflows/build-windows.yml, scripts/toolchain-shard.mjs, tests/unit
- `0bd9e58` 소스 이름 충돌: 놓은 Main.c·대소문자만 다른 이름·폴더와 겹치는 이름이 프로젝트에 들어가 다시 열 수 없던 것 수정(놓기·추가·이름 변경·가져오기·검증)… — file-drop.js, firmware-import.js, project.js, source-files.js, tests/unit
- `035a7ce` 내장 해석기 C 문법 2차: 쉼표 연산자(for의 초기·증감식, 식 문장), #if 식(비교·defined()·&&·||·매크로 값)과 #elif, 구조체 필드… — c-expression-type.js, hal-source.js, hal.js, parser.js, runtime.js 외 1
- `92e3c8e` 내장 해석기 HAL 관용구: GPIO_TypeDef * 변수·표·매개변수·구조체 필드, 구조체의 포인터 필드(const char *name, uint8_t *b… — hal-source.js, hal.js, parser.js, runtime.js, tests/interp
- `b5f061e` 1.37.0 문서·버전: 해석기 C 문법 2차·HAL 관용구, 소스 이름 충돌, .ioc 내보내기 보완, CI 툴체인 묶음 균형 — update-log-data.js
- 문서만 바꾼 커밋 1개: `e243a1d`

## 1.38.0 (2026-11-10)

- `46ad7a6` 내장 해석기 문자열·메모리 관용구: strchr·strrchr·strstr, strtol·strtoul·atof, <ctype.h>, putchar, print… — c-expression-type.js, hal-source.js, hal-stdio.js, hal.js, runtime.js 외 1
- `348b5d7` 1.38.0 문서·버전: 해석기 문자열·메모리 관용구, 1.37.0 게시 확인(CI 4.8분, 툴체인 묶음 균형 효과) 기록 — update-log-data.js

## 1.39.0 (2026-11-10)

- `6aba894` 내장 해석기 sscanf: %d·%i·%u·%x·%f·%s·%c, 폭, %*, 공백·글자 맞추기 — 맞지 않는 곳에서 멈추고 저장한 개수를 돌려줌 — hal-stdio.js, update-log-data.js, tests/interp
- `c31cdf7` 내장 해석기 HAL 조회 함수: HAL_RCC_GetHCLKFreq·GetSysClockFreq·GetPCLK2Freq와 SystemCoreClock, HAL_… — hal.js, session.js, tests/interp
- `cb145a2` 1.39.0 문서·버전: 해석기 HAL 조회 함수, 1.38.0 게시 확인(CI 4.4분) 기록 — update-log-data.js

## 1.40.0 (2026-11-10)

- `09ead29` 내장 해석기 지정 초기화: 구조체 .필드 = 값(순서 무관, 중첩, 구조체 배열, HAL Init 구조체)과 배열 [번호] = 값(enum으로 번호를 매긴 표,… — parser.js, runtime.js, tests/interp
- `b18617a` 내장 해석기 2차원 배열: 선언·초기화(행 묶음, 한 줄, 문자열 행, 행 수 생략), 요소·행 접근, 행을 포인터로 넘기기, 배열 매개변수(int m[][3]… — c-expression-type.js, hal-stdio.js, parser.js, runtime.js, tests/interp 외 1
- `679b358` 내장 해석기 함수 포인터: 변수·표·매개변수·typedef·구조체 필드, (*fn)()와 &함수, NULL 호출 안내 — parser.js, runtime.js, tests/interp
- `492f463` 1.40.0 문서·버전: 해석기 2차원 배열·지정 초기화·함수 포인터, 1.39.0 게시 확인 기록 — update-log-data.js

## 1.41.0 (2026-11-10)

- `2367727` 핸들러 중복 안내(6번) 보완: 문자열 안의 //·/* 뒤에 있는 핸들러를 놓치던 것 수정, 파일이 정의한 매크로로 쓴 #if·#elif·#ifndef 조건을 … — irq-duplicates.js, tests/unit
- `cc94959` 내장 해석기 타이머 Update 플래그 폴링: __HAL_TIM_GET_FLAG·__HAL_TIM_CLEAR_FLAG·__HAL_TIM_CLEAR_IT(TIM_… — hal-timers.js, hal.js, tests/interp
- `730b777` 1.41.0 문서·버전: 타이머 Update 플래그 폴링, 핸들러 중복 안내 보완, 1.40.0 게시 확인 기록 — update-log-data.js

## 1.42.0 (2026-11-10)

- `8cc3d13` 다시 생성(9번): 함수 포인터 표 (*const name[])의 이름을 const로 읽던 것 수정, 새 문법(2차원 표·지정 초기화·여러 줄 매크로)이 구역 … — c-source-edit.js, tests/unit
- `7f7a3ab` 시험: 실습용 전체 프로그램 5개(작업 스케줄러, 명령 파서, 패턴 재생, UART 줄 수신, 버튼 횟수)를 해석기에서 끝까지 실행 — tests/interp
- `13b3a97` 내장 해석기 union: 멤버가 같은 바이트를 나눠 씀(워드와 바이트, float와 비트), 초기값·복사·구조체 필드·포인터·배열 — 멤버는 숫자형과 그 배열,… — hal-stdio.js, parser.js, runtime.js, tests/interp
- `0d99e49` 1.42.0 문서·버전: 해석기 union, 다시 생성의 함수 포인터 표 이름 — update-log-data.js
- 문서만 바꾼 커밋 1개: `4f1936e`

## 1.43.0 (2026-11-10)

- `d8e0e1f` 실제 CubeMX .ioc 190개로 찾은 오류: NUCLEO-F103RB 보드 템플릿 프로젝트(PA3를 AF_PP로 초기화)가 내장 해석기에서 실행되지 않던 … — file-drop.js, firmware-import.js, hal.js, ioc-export.js, mcu-config.js 외 3
- `93bf8fa` 실제 CubeMX .ioc 2차: SPI 송신 전용(MISO 없음) 지원, PLL 소스 줄이 없는 파일의 HSE 판별, 다른 크리스털 보드의 클록 트리 제외, … — adc-config.js, buses.js, clock-tree.js, hal.js, mcu-config.js 외 3
- `1ada099` 1.43.0 문서·버전: 실제 CubeMX .ioc 190개로 검증한 가져오기, SPI Transmit Only Master — update-log-data.js
- 문서만 바꾼 커밋 1개: `5f140de`

## 1.44.0 (2026-11-10)

- `883052b` 15·16번: 새 창으로 꺼낸 사이드바가 활동 바 단추로 되돌아오지 않던 것 수정(단추를 누르면 본 창으로 복귀, 다른 경로로 부르면 그 창을 앞으로), 열린 … — shell.js
- `ce614ae` 17번: 회로의 부품·보드를 두 번 누르면 속성 패널 열기(닫아 둔 패널도 열림) — 부품에는 dblclick 이벤트가 오지 않아 같은 부품을 450 ms 안에… — app-canvas.js, app-core.js, tests/e2e
- `54dadba` 14번: 탐색기에 CubeIDE식 프로젝트 구조(.ioc, Core/Inc·Src·Startup, Drivers, 링커 스크립트) 트리 — 프로젝트 파일과 빌드… — desktop/native-build.cjs, build-environment.js, hal-source.js, ide-ui.js, ide.css 외 4
- `3427d1c` 1.44.0 문서·버전: 기능 목록 14~17번 완료(CubeIDE식 프로젝트 구조, 새 창 사이드바 되돌리기, 활동 바 다시 누르기, 부품 더블클릭 속성), … — update-log-data.js
- 문서만 바꾼 커밋 2개: `ab167f2` `6a9f3ae`

## 1.45.0 (2026-11-10)

- `1361a45` 18번 검증에서 찾은 오류: 인터럽트가 하나도 없는 RA 프로젝트(스위치 폴링)에서 FSP bsp_irq.c가 'excess elements in array i… — ra-generator.js
- `6a2fac1` 23번: 버튼 채터링 — 파형 탭의 '버튼 채터링'(2·5·10·20 ms)을 켜면 누르고 뗄 때 접점이 1 ms 간격으로 흔들림, 해석기와 에뮬레이터(STM3… — index.html, scripts/toolchain-shard.mjs, app.js, button-bounce.js, firmware-session.js 외 5
- `672c6ab` 19번: 새 프로젝트 창에서 FPB-RA6E1 템플릿(Bare Metal - Minimal / Blinky)과 FSP 예제 고르기 — RA 보드를 고르면 '지원… — ide-ui.js, ra-generator.js, tests/e2e
- `777cbc1` 18·24번: RA6E1 강의 Day5 실습 예제(S1 폴링 + 디바운스, Rising·irq_callback 인터럽트)와 도전 과제 예제(아두이노 헤더의 외부… — scripts/toolchain-shard.mjs, ra-examples.js, tests/toolchain
- `8126ef0` 1.45.0 문서·버전: 기능 목록 18·19·23·24번(RA6E1 강의 실습 검증·예제, Blinky·Minimal 템플릿, 버튼 채터링, 도전 과제) — update-log-data.js
- 문서만 바꾼 커밋 1개: `f236df3`

## 1.46.0 (2026-11-10)

- `c5850f3` 20번: FSP 프로젝트를 e² studio 프로젝트 탐색기와 같은 트리로 — src(hal_entry.c), ra_gen·ra_cfg·script(생성 파일,… — ide-ui.js, tests/e2e
- `48bb706` 21번: Developer Assistance — FSP 프로젝트의 Stack별 API 호출(g_ioport, BSP, g_external_irqN, g_uar… — code-editor.js, ide-ui.js, ra-assistance.js, tests/e2e, tests/unit
- `7d111c6` 22번: RA 설정 화면을 RASC 이름·흐름으로 — 탭 Summary·BSP·Clocks·Pins·Stacks, 핀 모드 Input mode/Output mo… — ra-config.js, ra-generator.js, ra-pinout-ui.js, tests/e2e, tests/unit
- `95b3b81` 20번: 새 FSP 프로젝트의 hal_entry.c에 e² studio 템플릿의 TrustZone 구간(template_nonsecure_callable) 추가 — ra-generator.js
- `85f5bc3` 1.46.0 문서·버전: 기능 목록 20·21·22번(e² studio 프로젝트 구조, Developer Assistance, RASC 이름·흐름) — update-log-data.js

## 1.46.1 (2026-11-10)

- `69051a5` 22번 시험: BSP 스택·힙 크기가 FSP 빌드에 반영되는지(큰 스택·힙 0, 작은 스택·큰 힙, 힙 크기에 따른 malloc 실패) — tests/toolchain
- `1a90fb3` 수정: Pinout·RA Configuration을 적용한 뒤 탐색기의 프로젝트 구조와 Developer Assistance, 열려 있는 생성 파일이 새 설정을… — ide-ui.js, tests/e2e
- `dac8597` 수정: Developer Assistance 항목을 편집기에 끌어 놓으면 코드 끝에 $0가 붙던 것 — 앱이 드롭을 처리해 놓은 자리에 넣음 — code-editor.js, ide-ui.js, tests/e2e
- `95b0293` 1.46.1 문서·버전: 설정 적용 뒤 탐색기 갱신, Developer Assistance 드롭 수정 — update-log-data.js

## 1.46.2 (2026-11-10)

- `770d3d6` CI 속도: 펌웨어 묶음 재분배(arm-examples를 보드별로 나눔, 185/122/123초 → 146/146/136초), ESP32 스케치를 빌드 시간으로… — .github/workflows/build-windows.yml, scripts/toolchain-shard.mjs, tests/toolchain, tests/unit
- `02b46a2` 수정: 버튼 채터링 2 ms를 골라도 접점이 흔들리지 않던 것(뒤집힘 횟수 계산) — 2 ms는 2번, 10 ms는 10번, 20 ms는 20번 뒤집힘 — button-bounce.js, tests/interp
- `f2e9058` 1.46.2 문서·버전: 채터링 2 ms 수정, CI 시간(작업별 측정과 재분배), 14~24번 오류 케이스 탐색 기록 — update-log-data.js
- 문서만 바꾼 커밋 1개: `97a3ea6`

## 1.46.3 (2026-11-10)

- `628105a` CI: 펌웨어 작업의 설치 스크립트 생략을 되돌려 비교(생략한 세 실행에서 빌드·실행 시험이 느렸음) — .github/workflows/build-windows.yml
- `0c9a989` 수정: .ioc로 내보냈다가 가져오면 핀 순서가 글자순(PA10이 PA5 앞)으로 바뀌어 생성 코드의 핀 순서와 기본 루프가 토글하는 핀이 달라지던 것 — 순서… — ioc-export.js, mcu-config.js
- `ff43da3` 수정: 시작 코드(.s)·링커 스크립트(.ld)를 창에 놓으면 '이름이 겹칩니다'로 거절되던 것 — 다른 소스처럼 추가. 예제 전체(247개 프로젝트) 교차 기… — file-drop.js, tests/unit
- `dac2b44` 수정: 내장 해석기 printf가 정확히 절반인 값을 올림하던 것(%.0f의 2.5 → 3, %.1f의 0.25 → 0.3) — C처럼 짝수 쪽으로(2, 0.2… — hal-stdio.js, tests/interp, tests/unit
- `61f2477` 수정: 빌드를 이어서 두 번 하면 정리 단계가 Electron 45의 electron_wer.dll을 모르는 파일로 보고 멈추던 것 — scripts/clean-build.cjs
- `0466838` 빌드·CI 속도: 포터블 EXE 압축 수준 5(이 PC에서 145초 → 63초, 크기 +1.7%), CI 작업 분할(검사 2, 펌웨어 4, ESP32 3, E2… — .github/workflows/build-windows.yml, scripts/build-package.cjs, scripts/toolchain-shard.mjs
- `63527db` 1.46.3 문서·버전: 1~13번 오류 탐색 수정 3건(.ioc 왕복 핀 순서, printf 반올림, .s/.ld 드롭), 패키지 빌드 시간, CI 작업 분할 — update-log-data.js
- 문서만 바꾼 커밋 3개: `1d72f8e` `0347620` `f4ae029`

## 1.46.4 (2026-11-10 ~ 2026-11-11)

- `cf4d0b4` CI: 펌웨어 작업이 러너의 CPU와 고정 벤치마크(JavaScript, ARM GCC) 시간을 출력 — 작업 시간을 러너 속도에 견주어 읽기 위함 — scripts/toolchain-shard.mjs
- `efb8d26` CI: 펌웨어 시험을 같은 CPU에서 잰 시간으로 5묶음(111~127초)으로 다시 나눔 — 1.46.2의 재분배는 서로 다른 속도의 러너에서 나온 시간으로 만… — .github/workflows/build-windows.yml, scripts/toolchain-shard.mjs
- `99a1647` CI: E2E 파일을 측정 시간으로 6개 작업에 나눔(무거운 파일 셋이 한 작업에 몰려 153초, 나머지는 68~99초였음) — .github/workflows/build-windows.yml, scripts/e2e-shard.mjs, tests/unit
- `137689a` 수정: FPB-RA6E1 핀 이름·콜백 이름에 C 예약어나 생성 코드의 이름(int, main, hal_entry, NULL, g_ioport, R_…)을 쓰면… — ra-config.js, tests/unit
- `5f422d4` 수정: 내장 해석기 ADC — 연속 모드에서 정지한 ADC를 '단일 변환 모드'로 안내하던 것, 단일 모드에서 HAL_ADC_Start 없이 다시 PollFor… — hal.js, tests/unit
- `ac597ca` 수정: 자동완성이 '.'·'->' 뒤에서 구조체 멤버 대신 관계없는 이름을 보이던 것 — 프로젝트와 SDK 헤더의 구조체 필드를 보여 줌(hadc1.Init.R… — desktop/main.cjs, desktop/native-ide.cjs, desktop/preload.cjs, desktop/sdk-index.cjs, c-struct-fields.js 외 3
- `6e54776` 1.46.4 문서·버전: 1·2·7·8·11번 오류 탐색(ADC, RA 이름, 멤버 자동완성 수정), E2E 분배, CI 측정 정정 — update-log-data.js
- 문서만 바꾼 커밋 2개: `9171913` `c801fe7`

## 1.46.5 (2026-11-11)

- `7068ca7` 수정: 내장 해석기에서 0.1f 같은 float 리터럴이 double 값으로 남던 것(printf에 직접 넘기면 9자리부터 실제와 다름) — c-types.js, tests/interp
- `a3f16ac` 수정: .ioc의 지원하지 않는 신호(CAN·I2S·DCMI 등, Reserved 핀)가 내보낼 때 사라지던 것 — 신호 이름을 기억해 되돌려 쓰고, 신호를 모… — app.js, ioc-export.js, mcu-config.js, tests/unit
- `66bed27` 자동완성: 구조체와 함께 선언한 변수(struct { … } name;)의 멤버도 제안 — c-struct-fields.js, code-editor.js, tests/e2e, tests/unit
- `c00ba07` 수정: CubeIDE 프로젝트 폴더를 가져올 때 프로젝트의 시작 코드(.s)와 링커 스크립트(.ld)가 말없이 빠지던 것 — 이 보드의 MCU 것은 함께 가져오… — desktop/main.cjs, file-drop.js, firmware-import.js, tests/unit
- `e049519` CI: ESP32 캐시에서 빌드하지 않는 칩(esp32s2·s3·c3 등)의 사전 컴파일 라이브러리를 뺌 — 1.7 GB 캐시의 내려받기·풀기가 작업마다 45~… — .github/workflows/build-windows.yml
- `9f45f00` CI: ESP32 캐시 — 다른 칩의 라이브러리는 esp32c3-libs 같은 별도 도구 폴더에 있어 앞 커밋이 아무것도 줄이지 못했음. 그 폴더들의 내용을 캐… — .github/workflows/build-windows.yml
- `a9db2b3` 1.46.5 문서·버전: 남은 한계 수정(묶음 선언 멤버 완성, float 리터럴, Reserved 핀 내보내기), 폴더 가져오기의 .s/.ld, 기능 24개 … — update-log-data.js
- 문서만 바꾼 커밋 4개: `35d2e22` `a8e47d8` `d12deed` `9cf672f`

## 1.46.6 (2026-11-11)

- `8a6c024` RA6E1 강의 화면과 대조해 맞춤: FSP 디버그는 리셋 핸들러 → main() 순서로 멈춤(강의의 'resume 2번'), 새 프로젝트 템플릿의 두 번째 T… — firmware-session.js, ra-config.js, ra-generator.js, tests/firmware, tests/toolchain
- `958faff` 예제의 Reserved 핀(CAN·I2S·MCO)에 CubeMX 신호 이름을 넣어 .ioc 내보내기에 포함 — advanced-examples.js, catalog-hardware-examples.js, tests/unit
- `812965c` 시험: 10·15·16·17·19·23번의 오류 케이스(가져오기 20가지, 채터링 설정값, 꺼낸 사이드바의 세 가지 복귀, 더블클릭이 열지 않는 경우, 새 프로… — tests/e2e, tests/unit
- `f2fb229` 시험: 모든 FSP 예제를 채터링 20 ms로 빌드·실행(18·24번과 23번) — tests/toolchain
- `aea7e5e` CI: 검사 3개·펌웨어 6묶음·E2E 7개로 분할, 펌웨어 작업의 설치 스크립트 생략, 게시 작업은 scripts만 체크아웃 — .github/workflows/build-windows.yml, scripts/toolchain-shard.mjs
- `be7fe60` 1.46.6 문서·버전: 강의 화면 대조(디버그 시작 순서, 템플릿, LED Drive), 오류 케이스 시험, CI 작업 분할 — update-log-data.js
- 문서만 바꾼 커밋 2개: `08d3d50` `381cb90`

## 1.47.0 (2026-11-11)

- `a8b5d34` CI: 펌웨어 7묶음 — '모든 FSP 예제 + 채터링' 시험(78초)을 따로 떼어 냄(1.46.6에서 그 묶음이 201초에 끝남) — .github/workflows/build-windows.yml, scripts/toolchain-shard.mjs
- `068e4b0` 31번: 시뮬레이터 빌드가 실패하면 실행 단추가 '빌드 취소'로 남고 누르면 다시 빌드되던 것 — 빌드가 끝나면(성공·실패) 단추를 다시 그림 — app-run.js, tests/e2e
- `8ac1d99` 27번: 탐색기 트리(프로젝트 구조, Developer Assistance)를 깊이마다 12px씩 들여쓰기 — 최상위도 제목보다 한 단계 안쪽, 폴더 안내선, … — ide.css, shell.css, tests/e2e
- `e860cda` 30번: FPB-RA6E1 보드 모델을 회로도에 맞춤 — S1에 10 kΩ 풀업(P205), LED 직렬 저항 10 kΩ, 아두이노 헤더의 RESET 핀(J2-… — engine.js, pins.js, ra-pinout-ui.js, tests/unit
- `b5f213f` 25·26·28번: 편집기 탭 닫기(×, 우클릭 메뉴의 닫기·다른 탭 닫기·오른쪽 탭 닫기·모두 닫기, Ctrl+K W, 빈 화면 안내)와 탐색기 '소스 파일'… — app.js, ide-ui.js, ide.css, keybindings.js, shell.css 외 2
- `2e360dd` 1.47.0 문서·버전: 기능 목록 25~28·30·31번(탭 닫기, 소스 파일 트리, 트리 들여쓰기, FPB-RA6E1 회로도, 빌드 실패 단추) — update-log-data.js
- 문서만 바꾼 커밋 1개: `0ead8a8`

## 1.48.0 (2026-11-11)

- `f3a734b` 29번: MCU 보드 회전 — 주 보드와 추가 STM32 보드를 90° 단위로 회전(R 키, 속성의 회전 단추), 핀·헤더에 꽂은 부품·배선 꺾임점이 함께 돌고… — app-canvas.js, app-circuit.js, example-layout.js, geometry.js, inspector.js 외 7
- `dca8270` 29번 시험: 숨긴 보드·보드와 빵판 사이 부품·90°가 아닌 각도의 오류 케이스 — tests/unit
- `62de3a9` CI 수정: 펌웨어 묶음에 통째 파일이 없으면 파일 없는 node --test가 모든 시험을 실행하던 것(1.47.0 묶음 1이 끝나지 않음) — shardRu… — scripts/toolchain-shard.mjs, tests/unit
- `04818c4` 1.48.0 문서·버전: 기능 목록 29번(MCU 보드 회전), 1.47.0 미게시 원인과 CI 수정 기록 — update-log-data.js

## 1.49.0 (2026-11-11)

- `4b0267a` CI: 동시에 도는 작업을 21개에서 20개로(단위 검사 3 → 2묶음) — 1.48.0에서 21번째 작업이 러너를 70초 기다려 전체 시간을 정함; 작업 수를… — .github/workflows/build-windows.yml, tests/unit
- `68c2943` 43번: STM32 주변장치별 .c/.h 분리 생성 — Pinout의 '주변장치별 .c/.h로 생성'(.ioc ProjectManager.CoupleFile),… — desktop/native-build.cjs, index.html, scripts/toolchain-shard.mjs, app.js, hal-source.js 외 10
- `5e718eb` 1.49.0 문서·버전: 기능 목록 43번(STM32 주변장치별 .c/.h 분리 생성) — update-log-data.js
- 문서만 바꾼 커밋 5개: `a846eb9` `d2377e7` `2f8051f` `44ad898` `423777f`

## 1.50.0 (2026-11-11)

- `afa3e98` 44번(진행): 해석기 printf·scanf를 프로젝트의 _write/_read로, 생성 코드와 예제의 printf를 USART2로 — c-source-edit.js, device-code-insertion.js, device-inline-example.js, hal-examples.js, hal-generator.js 외 4
- `8573941` 44번(진행): 예제 적용 시 USART2 콘솔 추가, UART 글자 UTF-8 표시, 시험 갱신 — app-core.js, lecture-examples.js, monitor.js, stm32-boards.js, uart-text.js 외 1
- `bfff260` 44번: 예제·생성 코드의 printf·scanf를 UART(USART2)로 — 시험(단위 stdio-uart, E2E stdio-uart), UART 글자 U… — uart-text.js, update-log-data.js, tests/e2e, tests/unit
- 문서만 바꾼 커밋 2개: `51584b9` `578949f`

## 1.51.0 (2026-11-11 ~ 2026-11-13)

- `80cf99d` 새 프로젝트 기본값도 UART: USART2(PA2/PA3) 콘솔과 _write/_read로 시작, 코드 초기화도 유지; Docs 적용이 콘솔 핀을 사용자 핀으… — code-reset.js, device-assistance.js, mcu-config.js, project.js, tests/e2e 외 3
- `3eb96ab` 에뮬레이터: USART RTS 핀은 하드웨어 흐름 제어(CR3 RTSE)일 때만 출력 — F103에서 USART2가 켜져 있으면 TIM2_CH2(PA1) 출력이… — emu/stm32f446, tests/toolchain
- `640f7c5` 45번: 프로젝트 구조의 모든 파일을 CubeIDE처럼 바로 고치기 — 고친 파일만 저장(origin/of/base), 다시 생성되는 파일은 USER CODE … — desktop/main.cjs, desktop/native-build.cjs, desktop/native-ide.cjs, desktop/workspace.cjs, index.html 외 17
- `b1683cd` 1.51.0 문서·버전: 기능 목록 45번, 새 프로젝트 기본값 UART, F103 USART RTS 수정 — update-log-data.js
- 문서만 바꾼 커밋 2개: `7c2a003` `053e2db`

## 1.52.0 (2026-11-13)

- `b1948db` 시험: copied-files가 CubeMX 구역이 들어간 it.c 보기에서 SysTick 구역에 줄을 넣게(1.51.0 첫 CI 실패) — tests/toolchain
- `049ac31` RA 모듈 준비(G1): FSP 매니페스트에 32~41번 드라이버(r_spi·r_sci_spi·r_iic_slave·r_rtc·r_wdt·r_iwdt·r_dma… — desktop/ra-build.cjs, desktop/tool-installer.cjs, desktop/tool-manifest-fsp.json, scripts/build-tool-manifest.mjs
- `dbb7599` 32번: RA SPI 설정과 ra_gen 생성 — SPI1(r_spi, D10~D13·P410~P413, PSEL SPI)·SCI9 Simple SPI(r_sc… — desktop/ra-build.cjs, ide-ui.js, ra-config.js, ra-generator.js
- `d8c4875` 32번: RA6E1 에뮬레이터 RSPI(SPI0/1)와 SCI Simple SPI — r_spi·r_sci_spi가 쓰는 레지스터, TXI/RXI/TEI·CEN… — emu/ra6e1
- `d655ab2` 32번: RA 설정 창의 SPI — Pins 탭 SPI1·SCI9 Simple SPI 카드(모드 선택, 비트레이트·위상·극성·비트 순서·콜백·우선순위), Sta… — ra-pinout-ui.js
- `e878192` 32번: Developer Assistance g_spi1·g_sci_spi9(Open·Write·Read·WriteRead·Close·콜백), 예제 ra_sp… — ra-assistance.js, ra-examples.js, tests/firmware, tests/fixtures, tests/unit
- `0751325` 42번: FPB-RA6E1(FSP) 프로젝트를 내장 해석기로 실행 — fsp-interp.js(FspAdapter, compileFsp) — debug-tools.js, fsp-interp.js, hal-source.js, parser.js, ra-generator.js 외 3
- `abd00b6` 42번: 툴체인 대조 시험 fsp-interp-parity — 모든 FSP 예제를 ARM GCC 빌드(RA6E1 에뮬레이터)와 내장 해석기로 함께 실행해 LED… — scripts/toolchain-shard.mjs, tests/toolchain
- `e5ce090` 32번: 시험 — ARM GCC+FSP로 r_sci_spi(SCI9)·r_spi(16/32비트, LSB 우선) 빌드·실행(MOSI–MISO 루프백) 툴체인 시험… — scripts/toolchain-shard.mjs, emu/ra6e1, tests/toolchain, tests/unit
- `3403086` 42번: FSP 프로젝트도 시뮬레이터 실행 방식(ARM GCC 빌드 / 내장 해석기)을 고름, ARM GCC·FSP가 없으면 그 실행만 한 줄 안내 후 내장 해… — app-run.js, app.js, ide-ui.js, native-ide-ui.js, tests/e2e
- `7fc4453` 32번: E2E — Stacks의 New Stack → Connectivity(r_spi·r_sci_spi)·속성·Pins 카드·Summary·Developer… — tests/e2e
- `a3eccd9` 42번 리뷰 수정: FSP 해석기의 반복문 시간·IIC·UART·GPT 주기·열거형 값·같은 이름 헤더 — fsp-interp.js, hal-source.js, runtime.js, tests/unit
- `4e9e63b` 42번 리뷰 수정: 도구가 없어 내장 해석기로 대체한 상태를 도구 설치·개발 도구 저장·프로젝트·대상 변경 때 다시 확인하고 표시에 반영; 20 ms 단계 실행… — app-run.js, app.js, ide-ui.js, native-ide-ui.js, tests/e2e
- `aa89ab5` 42번 재검증 수정: 4096번을 넘는 셈 반복문(조건이 읽는 변수를 본문·갱신식이 바꾸는 for/while)을 대기 반복으로 보지 않고 단계 시간만 씀; 단위… — runtime.js, tests/unit
- `f52abd3` 시험 수정: Docs 예제의 ARM GCC 빌드·실행 시험이 USART2(_write) 출력도 읽음(1.51.0부터 새 프로젝트 printf는 UART; 툴체인… — tests/unit
- `91c75e8` 1.52.0: 기능 목록 42번(RA 프로젝트를 내장 해석기로 실행)과 FSP 모듈 준비 — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 5개: `a62f032` `7d800f2` `99a3657` `c1e2feb` `6c595a4`

## 1.53.0 (2026-11-13 ~ 2026-11-16)

- `30532c2` 32번: 내장 해석기에서 RA SPI 실행 — R_SPI_*·R_SCI_SPI_*(Open·Write·Read·WriteRead·CallbackSet·Close) — fsp-interp.js, ra-generator.js, tests/unit
- `8707ca0` 42번 수정: FSP 프로젝트의 내장 해석기 대체 여부를 ARM GCC·FSP 경로로만 판단(설치 계획의 ARM GCC 항목은 GDB까지 요구해, GDB를 못 … — native-ide-ui.js
- `a6f9525` 32번: SPI 예제의 두 엔진 대조와 E2E — 해석기·에뮬레이터 LED·SCI9 출력 비교, ARM GCC 확인은 gcc 엔진으로 — scripts/toolchain-shard.mjs, tests/e2e, tests/toolchain
- `49a0fe7` 32번 리뷰 수정: RA6E1 RSPI 에뮬레이터에 RSPCK 자동 정지(SPCR2.SCKASE) — 빠른 비트레이트에서 수신 오버런으로 끝나지 않음 — emu/ra6e1, tests/emu, tests/toolchain
- `bf91e73` 32번 리뷰 수정: 해석기 SPI의 매개변수 검사 순서, 버퍼 원소 형식, p_context·SSL 극성, 8의 배수가 아닌 프레임과 LSB 우선 파형 — buses.js, fsp-interp.js, signals.js, tests/unit
- `a48e615` 32번 리뷰 수정: RA 콜백 이름 — 인자 형식이 다른 모듈끼리 같은 이름, FSP ISR·API 객체 이름을 거부 — ra-config.js, tests/unit
- `a16efa1` G3: RA6E1 에뮬레이터 리셋 배선·리셋 상태 레지스터·OFS0·이벤트 도우미 — emu/ra6e1, tests/unit
- `6f85d14` 32번 리뷰 수정: FSP 직렬 모니터 대상에서 Simple SPI(r_sci_spi) 모드의 SCI 채널을 뺌 — app-editor.js, ra-config.js, tests/e2e, tests/unit
- `bb24e9a` 32번 재검증 수정: 콜백 이름 검사 — 비활성 스택은 충돌 비교에서 빼고, API 객체 이름은 FSP 헤더의 목록만 거부 — ra-config.js, tests/unit
- `b3ce61c` 32번 재검증 수정: RA SPI 로직 분석기 폭을 전송 구간마다 기록하고, 회로 노이즈를 해석기 RA SPI에도 적용 — buses.js, fsp-interp.js, signals.js, tests/unit
- `55566ea` 32번 재검증 수정: 해석기 R_SPI_Open이 SSL0이 아닌 ssl_select를 SSL0으로 구동하지 않고 이유와 함께 멈춤 — fsp-interp.js, tests/unit
- `6fb3a1a` 35번: RA 워치독(r_wdt g_wdt0, r_iwdt g_iwdt0) — 설정 창·생성·에뮬레이터·내장 해석기 — scripts/toolchain-shard.mjs, emu/ra6e1, fsp-interp.js, ide-ui.js, ra-assistance.js 외 11
- `3c27eb5` 32번 재검증 수정: 로직 분석기 SPI 전송 구간 기록을 4분의 1씩 잘라내 4000번 넘는 전송에서 매번 배열 전체를 옮기지 않음(50k 전송 기록 522 … — signals.js
- `951c5e4` 34번: RA RTC(r_rtc g_rtc0) — 설정 창·생성·에뮬레이터·내장 해석기 — scripts/toolchain-shard.mjs, emu/ra6e1, firmware-session.js, fsp-interp.js, ide-ui.js 외 11
- `b4f6a63` 1.53.0: 기능 목록 32번(RA SPI r_spi·r_sci_spi) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 3개: `3ec3c8a` `05cccb1` `42b0682`

## 1.53.1 (2026-11-16)

- `476202c` 35·34번 병합 뒤 시험 수정: RA SPI E2E의 New Stack 분류 목록에 Monitoring · System(워치독·RTC) 추가 — tests/e2e
- `a062194` 35번 리뷰 수정: WDTCR.CKS는 4비트(b7:4) — 에뮬레이터가 0x3373으로 잘라 /8192가 /1, /128이 /2048로 돌던 것(분주 6개 모… — scripts/toolchain-shard.mjs, emu/ra6e1, tests/toolchain, tests/unit
- `f7a0b87` 35번 리뷰 수정: 해석기에서 창 밖 R_WDT_Refresh(Reset 출력)가 호출 안에서 r.restart()를 불러 TypeError로 죽던 것 — 호출… — fsp-interp.js, tests/toolchain, tests/unit
- `8bae808` 35번 리뷰 수정: 코어가 WFI로 자는 동안 난 리셋 요청(워치독)이 실행되지 않던 것 — cpu.run이 슬립 중에도 대기 중인 stop을 돌려주고 mach… — emu, tests/emu, tests/toolchain
- `f56f86d` 35번 리뷰 수정: Reset 출력 워치독의 콜백 — FSP Open은 p_callback이 NULL이어야 성공하므로 설정에서 이름을 비우고(생성 NULL, 설… — fsp-interp.js, ra-config.js, ra-pinout-ui.js, tests/toolchain, tests/unit
- `9b22663` 35번 리뷰 수정: 새로 고침 창 끝 경계를 두 엔진에서 같게 — 끝 위치 값(1024클록·75 %의 0x2FF)은 창 안, 해석기가 한 카운트 일찍 오류로 보… — emu/ra6e1, fsp-interp.js, tests/toolchain, tests/unit
- `8d1d1ab` 35번 리뷰 수정: OFS0에서 꺼진 IWDT가 IWDTRR 새로 고침으로 시작되던 것 — RA6E1의 IWDT는 레지스터 시작이 없어 새로 고침과 IWDTCR… — emu/ra6e1, tests/unit
- `9ed99f3` 35번 리뷰 수정: 해석기의 리셋 핀 리셋 뒤 RSTSR1 — FSP 프로젝트는 원인을 'PIN'으로 넘겨 플래그를 0으로(에뮬레이터와 같게, 전에는 STM32… — emu/ra6e1, fsp-interp.js, session.js, tests/unit
- `d908933` 35번 리뷰 수정: raOfs0가 검증 전 설정에서 기본값을 채우지 않아 OFS0이 달라지던 것(validateWdt와 같은 기본값) — ra-config.js, tests/unit
- `7fae2b5` 35번 리뷰 수정: NMIER가 꺼진 동안 세워진 NMISR — 나중에 NMIER를 켜면 NMI가 걸리게(에뮬레이터 ICU), 해석기도 Open 전에 난 언더플… — emu/ra6e1, fsp-interp.js, tests/toolchain, tests/unit
- `8a97293` 34번 리뷰 수정: RTC 인터럽트 대기(소스당 1비트)·알람/주기 순서·ErrorAdjustmentSet·CallbackSet 컨텍스트·RESET 중 달력·0… — emu/ra6e1, fsp-interp.js, tests/toolchain, tests/unit
- `08e5046` 33번: RA I2C 슬레이브(r_iic_slave) 설정·생성 — IIC0·IIC1의 Master/Slave 모드, Pins 카드·New Stack(Conne… — ide-ui.js, ra-assistance.js, ra-config.js, ra-generator.js, ra-pinout-ui.js
- `edc84ab` 33번: RA6E1 에뮬레이터 RIIC 슬레이브 — 주소 일치·RDRF/TDRE·ACKBT·TEND·NACKF·STOP·타임아웃, 내부 리셋(IICRST+ICE… — emu/ra6e1
- `89e7756` 33번: 내장 해석기 R_IIC_SLAVE_Open·Read·Write·CallbackSet·Close — r_iic_slave.c의 ISR 순서대로 콜백 이벤… — fsp-interp.js
- `63395c4` 33번: ESP32 스케치 Wire 마스터 — 주 보드의 I2C 슬레이브(해석기·에뮬레이터)와 다른 보드 슬레이브에 쓰기·읽기, 에뮬레이터 읽기는 클록 스트레칭… — buses.js, esp32-sketch.js, runtime.js, stm32-boards.js
- `d7c14f8` 33번: 예제 ra_iic_slave(ESP32 마스터 ↔ RA 슬레이브)와 시험 — 단위·픽스처·툴체인(샤드 배치)·두 엔진 대조·프렐류드 값·E2E — scripts/toolchain-shard.mjs, ra-examples.js, tests/e2e, tests/firmware, tests/fixtures 외 2
- `1273798` 부품 검색에 다른 보드(ESP32·라즈베리파이·STM32) 표시: 목록 끝 '다른 보드' 카드를 같은 검색으로 거르고 눌러 추가; 단위·E2E 시험, 기존 E2… — index.html, app-examples.js, app.js, part-library.js, part-preview.css 외 2
- `d2a99d1` 1.53.1: 부품 검색에 다른 보드 — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `2afe0a3` `d1c0eaa`

## 1.54.0 (2026-11-16)

- `b3f9635` 33번 리뷰 수정: 에뮬레이터에서 ESP32 마스터 쓰기를 바이트마다 진행 — 슬레이브 프로그램이 앞 바이트를 가져간 뒤의 ACKBT로 ACK/NACK을 정하고… — emu/ra6e1, esp32-sketch.js
- `95e79e2` 33번 리뷰 수정: 에뮬레이터 RIIC 슬레이브가 모듈 스톱(MSTPCRB b9-채널, R_IIC_SLAVE_Close 뒤) 상태에서는 주소에 응답하지 않음 — emu/ra6e1
- `d40526b` 33번 리뷰 수정: 해석기에서 R_IIC_SLAVE_Read 없는 쓰기의 그 바이트는 ACK(ACKBT는 콜백 전에 0) — 뒤에 바이트가 더 있을 때만 NACK — fsp-interp.js, tests/unit
- `8f189a2` 33번 리뷰 수정: 0바이트 쓰기(주소+STOP, 버스 스캔)를 보드 슬레이브에 전달 — 해석기 r_iic_slave도 FSP처럼 TX_COMPLETE를 냄 — buses.js, esp32-sketch.js, fsp-interp.js, stm32-boards.js
- `c8d854d` 33번 리뷰 수정: 해석기에서 콜백 안의 R_IIC_SLAVE_Close 뒤에는 그 전송의 남은 바이트를 받지 않고 이벤트도 내지 않음 — fsp-interp.js
- `1f54b8e` 33번 리뷰 수정: ESP32 스케치의 Wire.begin(sda, scl)(인자 2개)를 그 핀의 I2C 마스터로 인식 — esp32-sketch.js
- `e31bacd` 33번 리뷰 수정: ESP32 마스터가 보조 STM32 보드(시뮬레이터 세션)의 HAL I2C 슬레이브와 에뮬레이터 STM32 주 보드 슬레이브(slaveInf… — emu/stm32f446, esp32-sketch.js, stm32-boards.js
- `6212135` 1.54.0: 기능 목록 34·35번(RA RTC r_rtc · 워치독 r_wdt·r_iwdt) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `3ccd0e4` `bb6f1e8`

## 1.55.0 (2026-11-16 ~ 2026-11-17)

- `26e640a` 33번 리뷰 시험 보강: ESP32 마스터 경로의 NACK·중단·0바이트 쓰기·Wire.begin(sda, scl)를 두 엔진에서, Close 뒤 에뮬레이터 동… — tests/firmware, tests/toolchain, tests/unit
- `a961b7e` RA 저전력 모드(r_lpm) 설정·생성: g_lpm0, r_lpm_cfg.h, 실행 로그 문구 — ra-config.js, ra-generator.js, ra-lpm.js, tests/unit
- `426d61a` RA6E1 에뮬레이터 저전력 모드: Sleep · Software Standby · Deep Software Standby — emu, emu/ra6e1, firmware-session.js, tests/unit
- `38de368` 1.55.0: 기능 목록 33번(RA I2C 슬레이브 r_iic_slave · ESP32 Wire 마스터) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `2dd653a` `75d894f`

## 1.56.0 (2026-11-17)

- `3fb9273` 내장 해석기 R_LPM_*: 저전력 모드 진입·깨우기, 두 엔진 대조 시험 — scripts/toolchain-shard.mjs, fsp-interp.js, session.js, tests/fixtures, tests/toolchain 외 1
- `f9a97c3` RA 예제 ra_lpm_deep: Deep Software Standby와 S1(IRQ1-DS)로 깨우기 — scripts/toolchain-shard.mjs, ra-examples.js, tests/firmware, tests/fixtures, tests/toolchain 외 1
- `c7bb227` RA 설정 창의 Low Power Modes(r_lpm) 스택, Developer Assistance, 출력 로그 — app-run.js, ra-assistance.js, ra-pinout-ui.js, shell.css, tests/e2e 외 1
- `7fd4a02` RA 저전력 보완: 해석기의 __WFI 슬립에서 워치독 정지 제어, 리셋 때 멈춘 RTC 다시 세기 — emu/ra6e1, fsp-interp.js, tests/unit
- `70583e3` 39번 에뮬레이터: RA6E1 데이터 플래시와 플래시 시퀀서(FACI) 모델 — emu/ra6e1, ra-data-flash.js, tests/unit
- `a12ecc5` 39번 설정·생성: Stacks의 g_flash0(r_flash_hp)와 생성 파일 — ide-ui.js, ra-config.js, ra-generator.js, tests/unit
- `21aa497` 39번 해석기: R_FLASH_HP_*와 데이터 플래시를 포인터로 읽기 — fsp-flash.js, fsp-interp.js, hal-stdio.js, runtime.js, session.js 외 1
- `96af429` 39번 결정: 데이터 플래시 내용은 프로젝트에 저장해 다시 실행해도 남긴다 — app-examples.js, app-run.js, app.js, firmware-session.js, project.js 외 1
- `c56a028` 39번 예제·Developer Assistance: 데이터 플래시에 부팅 횟수 저장(ra_flash_counter) — ra-assistance.js, ra-examples.js, tests/firmware, tests/fixtures, tests/unit
- `d7981f9` 39번 툴체인 시험: 실제 r_flash_hp(에뮬레이터)와 해석기 비교, parity ra_flash_counter — scripts/toolchain-shard.mjs, tests/toolchain
- `7415f42` 39번 설정 창: New Stack의 Storage → Flash (r_flash_hp), 데이터 플래시 지우기, E2E — ra-pinout-ui.js, tests/e2e
- `1befb6e` RA6E1 저전력: 핀 리셋으로 Deep Standby가 끝나도 멈췄던 LOCO RTC가 다시 세게 — emu/ra6e1, tests/unit
- `4f978cb` RA 저전력: __WFE()는 두 엔진 모두 모드 진입이 아니게, 해석기의 이벤트 레지스터 — emu/ra6e1, fsp-interp.js, tests/fixtures, tests/toolchain, tests/unit
- `e5cc241` 에뮬레이터: 단계 실행(step)이 자는 동안 요청된 리셋을 놓치지 않게, Deep Standby 진입 로그 중복 제거 — emu, emu/ra6e1, tests/unit
- `aeaf41b` RA6E1 저전력: Software Standby · Deep Standby 동안 SysTick 정지 — emu/ra6e1, ra-lpm.js, tests/unit
- `70c3cde` RA6E1 저전력 로그: 깨운 인터럽트를 프로젝트 벡터 표의 이름으로 — emu/ra6e1, firmware-session.js, tests/fixtures, tests/toolchain, tests/unit
- `5969b1f` 내장 해석기 저전력: RTC를 열기만 한 Sleep에도 "깨울 수 있는 소스가 없습니다" 안내 — fsp-interp.js, tests/fixtures, tests/toolchain, tests/unit
- `af02372` 내장 해석기 저전력: 인터럽트 콜백 안의 진입, 대기 중인 요청이 있으면 진입하지 않기 — fsp-interp.js, tests/fixtures, tests/toolchain, tests/unit
- `7d2df26` 내장 해석기 저전력: IOKEEP 유지 중 시작한 GPT PWM이 핀에 나오지 않게, 해제 뒤에 나오게 — fsp-interp.js, tests/fixtures, tests/toolchain, tests/unit
- `b7bbb87` RA 저전력 설정: Deep Standby 카드의 AGT 안내, 꺼진 LPM 스택은 내용으로 거부하지 않기 — ra-config.js, ra-pinout-ui.js, tests/e2e, tests/unit
- `d674ebe` 내장 해석기: RSTSR0 플래그 지우기, DPSIFR0~3 읽기·지우기, R_BSP_RegisterProtect* — fsp-interp.js, tests/fixtures, tests/toolchain, tests/unit
- `921fc17` RA 저전력 회귀 시험: 검토 프로그램 agt · iwdt · rtc · wdt · hold를 두 엔진 대조로, 툴체인 묶음 재배치 — scripts/toolchain-shard.mjs, tests/fixtures, tests/toolchain
- `deb53de` 툴체인 묶음: ra-lpm 처음 네 시험의 패턴을 제목 처음에 맞춤 — scripts/toolchain-shard.mjs
- `636b78d` 39번 리뷰 2: &p[i]가 포인터의 시작 위치를 더하도록(p = buf + 4; &p[1]) — 해석기 runtime.js — runtime.js, tests/interp
- `4e153ae` 39번 리뷰 1: 데이터 플래시 포인터는 주소 — 다른 포인터 형으로 캐스트·선언·대입·인수에서 그 형으로 다시 읽고, 정수 캐스트는 주소, 비교·빼기는 주소로… — fsp-flash.js, runtime.js, tests/unit
- `05e2afe` 39번 리뷰 3: R_FLASH_HP_*의 주소 인자에 (uint32_t) 데이터 플래시 포인터·포인터 자체를 받고, 쓸 데이터가 데이터 플래시 포인터면 그 주… — fsp-flash.js, tests/unit
- `be10d87` 39번 리뷰 7: 데이터 플래시 포인터로 대입하면 두 엔진 모두 한 번 안내하고 무시한 채 계속(실칩처럼 쓰이지 않음) — emu/ra6e1, fsp-flash.js, runtime.js, tests/unit
- `cbe63ca` 39번 리뷰 8: 데이터 플래시 끝을 넘거나 걸치는 접근은 두 엔진 모두 '데이터 플래시(0x08000000~0x08001FFF) 밖' 안내 뒤 멈춤(에뮬레이터… — emu/ra6e1, fsp-flash.js, ra-data-flash.js, runtime.js, tests/unit
- `4dba7fd` 39번 리뷰 7 보강: 대입이 셀을 먼저 읽지 않도록(runtime.set의 수명 검사만) — 지운 곳에 대입할 때 안내 순서가 에뮬레이터와 같게 — runtime.js, tests/unit
- `d1479bf` 39번 리뷰 9: 쓸 데이터가 데이터 플래시인 R_FLASH_HP_Write는 해석기도 P/E 모드에서 읽었다고 안내(드라이버처럼 P/E 진입 뒤 원본을 읽음) — fsp-flash.js, tests/unit
- `a1301dc` 39번 리뷰 10: 데이터 플래시에서 읽는 char(멤버 포함)는 ARM GCC처럼 부호 없이; signed char는 int8_t로 읽어 구분(해석기) — fsp-flash.js, hal-stdio.js, parser.js, tests/unit
- `12f8f1e` 39번 리뷰 11: R_FLASH_HP_Write·BlankCheck·Erase의 크기 검사를 FSP처럼 uint32_t 산술로(flash_address + n… — fsp-flash.js, tests/unit
- `fa538d2` 39번 리뷰 12: 저장된 데이터 플래시의 붙어 있는 run을 불러올 때 하나로 합치고(첫 실행 뒤 '수정됨' 방지), dataFlash: null은 없는 것으로 — project.js, ra-data-flash.js, tests/unit
- `6cc4b79` 39번 기능 공백: 디버거 메모리 편집(bus.poke)이 데이터 플래시를 바꾸면 그 단위를 쓴 것으로 하고 changed로(실행 끝에 프로젝트에 저장) — emu/ra6e1, tests/unit
- `c99edc1` 39번 리뷰 6: enum은 ARM GCC(short enums)처럼 값에 맞춘 1·2·4바이트 — sizeof(형), 구조체 배치(typeLayout)와 바이… — hal-stdio.js, parser.js, runtime.js, tests/interp
- `c57b612` 39번 리뷰 4: 실행 취소·다시 실행이 데이터 플래시 내용을 옛 스냅숏으로 되돌리지 않도록 — '데이터 플래시 지우기'와 FSP 예제 적용 단계만 내용을 함께… — app-core.js, app-examples.js, app.js, ra-data-flash.js, tests/unit
- `3f28628` 39번 리뷰 5: 실행이 오류로 멈추면 그 실행의 데이터 플래시를 바로 프로젝트에 저장(다음 실행을 기다리지 않음), 창을 닫을 때·다른 프로젝트로 바꿀 때도 … — app-examples.js, app-run.js, app.js, tests/e2e
- `1c98c48` 39번 리뷰 시험: 두 엔진 대조(tests/toolchain/ra-flash) — 포인터 캐스트·(uint32_t) 주소 인자·구조체·enum·char 배치·… — tests/toolchain
- `1874b14` 툴체인 묶음 3의 ra-flash 시간 설명을 리뷰 시험 추가에 맞게 — scripts/toolchain-shard.mjs
- `1087aa5` E2E: RA New Stack 묶음 목록에 Power(저전력) 추가 — tests/e2e
- `e44b238` 1.56.0: 기능 목록 37번(RA 저전력 모드 r_lpm · IRQn-DS로 깨우기) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `27ba2a1` `18d4eb8`

## 1.57.0 (2026-11-17)

- `c96d98f` 1.57.0: 기능 목록 39번(RA 데이터 플래시 r_flash_hp) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 3개: `df79cc5` `9421eb5` `ec1fc9f`

## 1.57.1 (2026-11-17 ~ 2026-11-18)

- `ba3d977` 기능 36: ELC·DTC·DMAC 설정·생성과 RA6E1 에뮬레이터 모델 — desktop/ra-build.cjs, emu/ra6e1, ra-config.js, ra-generator.js
- `abcd5e0` 기능 36: 내장 해석기의 R_ELC·R_DTC·R_DMAC와 이벤트 경로 — fsp-interp.js, fsp-transfer.js, tests/unit
- `51dd700` 기능 36: 예제 ra_elc_adc_dtc, Developer Assistance·SDK 목록, 시험 — scripts/toolchain-shard.mjs, ide-ui.js, ra-assistance.js, ra-examples.js, ra-pinout-ui.js 외 4
- `6bb670a` 기능 36: 설정 창 New Stack → Transfer(r_dtc·r_dmac)·Event Link Controller, ADC ELC 트리거·UART DT… — ra-pinout-ui.js, tests/e2e
- `68dd6c6` 기능 36: 펌웨어 픽스처 ra_elc_adc_dtc와 에뮬레이터 시험(실제 r_elc·r_dtc·r_adc ELC 트리거·r_sci_uart DTC 송신) — tests/firmware, tests/fixtures
- `e71a360` 기능 36: 해석기의 DTC 체인과 .a.b = 값 지정 초기화 — fsp-interp.js, fsp-transfer.js, parser.js, runtime.js, tests/fixtures 외 2
- `c3765e7` 기능 36: DTC 모델 설명에 보안 레지스터 별칭 — emu/ra6e1
- `a6c066a` 기능 목록 46번: 편집기의 USER CODE 구역 밖 흐림 표시 제거(대체 표시 없음) — 흐림 데코레이션·호버 문구·CSS와 그것만 쓰던 isRegenera… — code-editor.js, ide-ui.js, ide.css, project-overrides.js, tests/e2e 외 1
- `54ec566` 1.57.1: 기능 목록 46번(편집기의 USER CODE 구역 밖 흐림 표시 제거) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `75561b2` `387c0d1`

## 1.57.2 (2026-11-18)

- `37717d8` 기능 목록 47번: 코드 생성 확인 창의 "지워질 줄" 목록과 "ARM GCC 빌드에서만 반영" 안내 제거 — showLoss·#hal-replace-loss·… — index.html, app-run.js, ide-ui.js, ide.css, pinout-ui.js 외 1
- `745749f` 1.57.2: 기능 목록 47번(생성 전 "지워질 줄" 목록과 "ARM GCC 빌드에서만 반영" 안내 제거) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 3개: `d0e247d` `96f5aea` `8b08d9e`

## 1.57.3 (2026-11-18)

- `2a80340` CI: 잠금 의존성 감사를 앱에 들어가는 의존성으로(npm audit --omit=dev) — 수정 버전 없는 빌드 도구 권고(picomatch)가 1.57.1… — .github/workflows/build-windows.yml
- `9891eab` 기능 36 수정 A1: ELC·DTC·DMAC 미지원 안내 로그 삭제(동작은 그대로) — emu/ra6e1, fsp-transfer.js, tests/toolchain, tests/unit
- `bfd0995` 기능 36 수정 A2: 해석기의 .a.b = 값 지정 초기화 지원 되돌림(parser·runtime을 75561b2로), 체인 시험 프로그램은 .transfer… — parser.js, runtime.js, tests/fixtures, tests/interp, tests/toolchain
- `ac963d9` 기능 36 수정 B1: 에뮬레이터 DMAC 소프트웨어 시작이 아무것도 옮기지 못하면 반복을 끝냄(Repeat-Block·8바이트에서 무한 반복) — emu/ra6e1, tests/unit
- `d620178` 기능 36 수정 B2: 해석기에서 주변장치 자신의 인터럽트를 그 이벤트가 만든 DMAC 끝 인터럽트보다 먼저 대기열에 — fsp-interp.js, fsp-transfer.js
- `b02c881` 기능 36 수정 B6: 해석기 R_DMAC_Open이 콜백을 설정값(p_extend->p_callback)으로 되돌림 — fsp-transfer.js
- `f893f48` 기능 36 수정 B3: 해석기의 IRQ 핀이 R_ICU_ExternalIrqOpen 전에도 하강 엣지마다 ICU_IRQn 이벤트를 냄 — fsp-interp.js
- `3564df5` 기능 36 수정 B4: 해석기 UART의 RXI·TXI·TEI·ERI 이벤트를 ELC·DMAC 소비자에게도 넘김(UART 자신의 DTC는 제외) — fsp-interp.js
- `7ee2650` 기능 36 수정 B5: 해석기 R_DTC_Reconfigure의 길이·모드 검사가 실패하면 FSP처럼 ASSERTION, 전송 정보는 그대로 — fsp-transfer.js
- `546ba65` 기능 36 수정 B7: 해석기 R_ELC_Open·R_DMAC_CallbackSet의 인자 검사 순서를 r_elc.c·r_dmac.c대로(NULL이 먼저 ASS… — fsp-transfer.js
- `3ae903c` 기능 36 수정 B8: 해석기 UART 수신 DTC를 R_SCI_UART_Abort(RX)로 멈춘 뒤 R_DTC_InfoGet의 남은 횟수가 그대로 남음 — fsp-interp.js
- `c3df7d6` 기능 36 수정 B9: DTC_COMPLETE를 DMAC 활성화 소스·ADC ELC Event 목록에서, ELC 소프트웨어 이벤트를 DTC 활성화 소스에서 뺌(… — ra-config.js, ra-pinout-ui.js, tests/unit
- `92332e5` 기능 36 수정 B11: 해석기 R_SCI_UART_Write가 DTC 송신이면 write_bytes_max(65536)까지 받음 — fsp-interp.js
- `daca3ea` 기능 36 수정 C: 리뷰 프로그램 9개(order·elc·dmac_ev·elc_sci·dtc_codes·dmac_sw·uart_rx·uart_long·rb)를… — scripts/toolchain-shard.mjs, tests/fixtures, tests/toolchain
- `ae97c80` 기능 목록 48번: RA RTC 시작 시각 기본값을 PC 시각(HOST_TIME)으로 — start가 없으면 HOST_TIME, 'SIMULATION'일 때만 … — emu/ra6e1, fsp-interp.js, ra-config.js, ra-generator.js, tests/e2e 외 1
- `c557556` 1.57.3: 기능 목록 48번(RA RTC 시작 시각 기본값을 PC 시각으로) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `7810483` `dd2363f`

## 1.58.0 (2026-11-18)

- `01f616d` 1.58.0: 기능 목록 36번(RA ELC·DTC·DMAC r_elc · r_dtc · r_dmac) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `bb34f39` `7f3577d`

## 1.59.0 (2026-11-18 ~ 2026-11-24)

- `6eb009b` 기능 목록 49번: ESP32·라즈베리파이 예제 삭제 — index.html, scripts/toolchain-shard.mjs, app-examples.js, app.js, lecture-examples.js 외 8
- `ce8c871` 기능 목록 49번: ESP32 실물 빌드·업로드와 Arduino CLI 도구, CI의 ESP32 작업 삭제 — .github/workflows/build-windows.yml, desktop/esp32-build.cjs, desktop/main.cjs, desktop/native-build.cjs, desktop/native-ide.cjs 외 4
- `06792a2` 기능 목록 49번: ESP32·라즈베리파이 보드 모델과 실행기, 앱 흐름 삭제 — app-circuit.js, app-editor.js, app-examples.js, app-run.js, app-view.js 외 23
- `f4b4904` 기능 목록 49번: 부품 검색 안내와 다른 보드 추가 안내에서 ESP32·라즈베리파이 삭제 — index.html
- `23df578` 기능 목록 49번: ESP32·라즈베리파이 보드가 있는 예전 프로젝트 열기 — desktop/workspace.cjs, index.html, app-files.js, app.js, ide-ui.js 외 2
- `920e6f3` 기능 목록 49번: STM32 보드 E2E 시험을 stm32-boards로 옮기고 devboards E2E 삭제 — scripts/e2e-shard.mjs, tests/e2e
- `f9f6f9e` 기능 목록 49번: 뺀 보드 없이 실행 대상만 esp32였던 프로젝트는 알리지 않음 — app-files.js, tests/e2e, tests/unit
- `edcfaf2` 기능 목록 49번: devboards 단위 시험에서 남는 예제·공통 보드 함수 시험을 되살림 — tests/unit
- `c9ac731` 기능 목록 49번: E2E 분배 시간 표의 stm32-boards를 이번 실행 시간(30초)으로 — scripts/e2e-shard.mjs
- `c897ec4` 1.59.0: 기능 목록 49번(ESP32·라즈베리파이 지원 삭제, STM32와 FPB-RA6E1만) — 문서·버전·업데이트 로그 — PRODUCT.md, README.md, update-log-data.js
- 문서만 바꾼 커밋 2개: `e96461c` `b4cac83`

## 1.60.0 (2026-11-24)

- `9a0e4ad` 기능 목록 41번: USB PCDC 빌드 경로 — g_basic0 설정·생성(hal_data, 벡터 USBFS_INT·RESUME, r_usb_basic_cfg… — desktop/ra-build.cjs, ra-config.js, ra-generator.js, ra-usb-descriptor.js
- `5ec9483` 기능 목록 41번: 에뮬레이터 USBFS 모델과 가상 호스트 — USBCKCR, 레지스터·FIFO·파이프 버퍼, 열거 순서, 직렬 모니터 바이트(usb:pcdc) — emu/ra6e1, firmware-session.js
- `6be3df7` 기능 목록 41번: 내장 해석기 R_USB_* — r_usb_basic·r_usb_pcdc를 같은 USBFS 모델 위로 옮김(이벤트 큐·인터럽트 기록·파이프·요… — fsp-interp.js, fsp-usb.js, session.js
- `c10fbc2` 기능 목록 41번: 직렬 모니터 대상 'USB 가상 COM (PCDC)' — USB 스택이 있을 때 SCI 대상 뒤에, 장치가 보낸 글자 표시 — app-editor.js, monitor.js
- `9dee602` 기능 목록 41번: 설정 창 New Stack → Connectivity의 USB PCDC(g_basic0 카드·Summary), 추가할 때 r_usb_pcdc… — app.js, ide-ui.js, ra-assistance.js, ra-pinout-ui.js, ra-usb-descriptor.js
- `0e29023` 기능 목록 41번: 예제 ra_usb_cdc_echo(USB 가상 COM 에코, r_usb_pcdc_descriptor.c 포함)와 펌웨어 픽스처·시험, 예제로… — scripts/emu/build-ra6e1-fixtures.mjs, app-examples.js, ide-ui.js, ra-examples.js, tests/firmware 외 3
- `9402f48` 기능 목록 41번: 시험 — 단위 ra-usb(설정·생성·USBFS 모델·호스트 순서·해석기·디스크립터), 툴체인 ra-usb(두 엔진 대조: 에코·반환 코드·… — scripts/toolchain-shard.mjs, fsp-usb.js, tests/toolchain, tests/unit
- `3f83b30` 기능 목록 41번: E2E ra-usb(스택 카드·안내 문장·Summary·디스크립터 파일·모니터 대상, 예제 에코를 해석기와 ARM GCC 엔진에서), E2E… — scripts/e2e-shard.mjs, tests/e2e
- `bcb3b33` 기능 목록 41번: E2E ra-spi의 Connectivity 항목 기대값에 USB PCDC 추가(묶음 목록은 그대로) — tests/e2e
- `1c3f488` 기능 목록 41번 수정(U1): USB 스택 검증 문구를 'USB: 설정을 확인하세요.' 하나로 — ra-config.js, tests/unit
- `1661ac6` 기능 목록 41번 수정(U3): 해석기 SUPPORTED 목록 끝에 R_USB_* — fsp-interp.js
- `55e3ecc` 기능 목록 41번 수정(1): USB 스택이 없는 RA 프로젝트의 ARM 빌드는 남은 r_usb_pcdc_descriptor.c를 컴파일하지 않음(모듈 감지에서… — desktop/native-build.cjs
- `55af80c` 기능 목록 41번 수정(2): 해석기 usb_cfg_t에 p_usb_apl_callback, g_basic0_cfg 초기화에 콜백, R_USB_Open이 넘겨받… — fsp-usb.js
- `381cb08` 기능 목록 41번 수정(3): 해석기 프렐류드에 r_usb_basic_api.h·r_usb_pcdc_api.h의 공개 매크로·enum·typedef(usb_ap… — fsp-usb.js, tests/unit
- `ca1317e` 기능 목록 41번 수정(4): 가상 호스트가 열거 뒤의 클래스 요청은 STALL이면 바로, 응답이 없으면 100 ms 뒤 포기하고(CTSQ·DCP 버퍼 정리) … — emu/ra6e1
- `f809fbe` 기능 목록 41번 수정(5): USBFS 모델 — 없는 파이프(CURPIPE·PIPESEL 10~15)와 블록 밖으로 걸친 접근은 읽기 0·쓰기 무시 — emu/ra6e1, tests/unit
- `4b8503b` 기능 목록 41번 수정(6): DCP의 BCLR와 버스 리셋이 DCP 버퍼(보내지 못한 패킷 포함)를 비움(추측) — emu/ra6e1, tests/unit
- `48364c4` 기능 목록 41번 수정(10): 예제와 Developer Assistance가 R_USB_EventGet에 별도 usb_event_info_t 변수를 넘김, 픽… — ra-assistance.js, ra-examples.js, tests/fixtures, tests/unit
- `6b1c8e4` 기능 목록 41번 수정(시험): 리뷰 케이스(리셋·PullUp·요청 무시/STALL·Read 크기·Write·cfg 사본 콜백·스택 삭제)를 두 엔진 대조 툴체… — scripts/toolchain-shard.mjs, tests/toolchain
- `eb1fed2` 기능 목록 41번 수정(시험): 스택 추가 → 실행 취소 → 다시 실행, 저장·불러오기 왕복에서 r_usb_pcdc_descriptor.c와 peripheral… — tests/e2e
- `263e1b0` 1.60.0: 기능 목록 41번(RA USB PCDC 가상 COM r_usb_basic · r_usb_pcdc) — 문서·버전·업데이트 로그 — update-log-data.js
- 문서만 바꾼 커밋 2개: `3cc2463` `8ce93b3`

## 1.61.0 (2026-11-24 ~ 2026-11-25)

- `126374d` 기능 목록 40번: CAN 빌드 경로 — g_can0 설정·검증(공통 문구), 비트 타이밍(PCLKB), 생성(hal_data, 메일박스 32개·마스크 8개, … — ra-config.js, ra-generator.js
- `86697d1` 기능 목록 40번: 에뮬레이터 CAN0 모델과 가상 CAN 노드 — 메일박스·MCTL·CTLR 모드·STR·MSSR 검색·수락 필터와 마스크·메시지 유실·테스트… — emu/ra6e1, firmware-session.js
- `d87c212` 기능 목록 40번: 내장 해석기 R_CAN_* — r_can.c를 같은 CAN0 모델 위로 옮김(Open·Close·Write·Read·ModeTransitio… — fsp-can.js, fsp-interp.js, session.js
- `61fcf16` 기능 목록 40번: 직렬 모니터 대상 'CAN 가상 노드' — CAN 스택이 있을 때 USB 대상(없으면 SCI 대상) 뒤에, 보드가 보낸 프레임을 한 줄씩, … — app-editor.js, app.js, monitor.js
- `df61533` 기능 목록 40번: 설정 창 New Stack → Connectivity의 CAN (r_can) — g_can0 카드(Bit Rate·ID Mode·MB0~MB… — ide-ui.js, ra-assistance.js, ra-pinout-ui.js
- `ad3e0fe` 기능 목록 40번: 예제 ra_can_loopback(CAN 내부 루프백: 500 ms마다 MB0 송신, MB1 수신, 콜백이 송수신 수·첫 바이트·LED)와 … — ra-examples.js, tests/firmware, tests/fixtures
- `9393604` 기능 목록 40번: 시험 — 단위 ra-can(설정 검증·비트 타이밍·생성물·CAN 없는 생성물 불변·Assistance·CAN0 모델·가상 노드 줄 형식·해석… — tests/unit
- `efa3489` 기능 목록 40번 수정: 해석기에서 함께 대기 중인 CAN 인터럽트를 NVIC처럼 IRQ 번호 순(오류 → 수신 → 송신)으로 처리 — fsp-can.js
- `b140ccb` 기능 목록 40번: 시험 — 툴체인 ra-can(두 엔진 대조: 루프백 예제·반환 코드·InfoGet·CallbackSet·Close 뒤 재Open·필터와 마스… — scripts/toolchain-shard.mjs, tests/toolchain
- `745f77d` 기능 목록 40번: 시험 — E2E ra-can(스택 카드 라벨·선택값·안내 줄 없음·공통 문구·Summary, 모니터 대상, 실행 취소/다시 실행·저장/불러오… — scripts/e2e-shard.mjs, tests/e2e
- `087836f` 기능 목록 40번 수정(7): CAN0 모델 — 원격 프레임은 데이터 없이 나가고, 받는 메일박스에는 ID·DLC만 쓰고 데이터 바이트는 그대로 — emu/ra6e1
- `d5c3414` 기능 목록 40번 수정(8): CAN0 모델 — 모듈 스톱 중에 끝난 프레임도 메일박스의 TRMACTIVE를 내림 — emu/ra6e1
- `eafaabe` 기능 목록 40번 수정(9): 가상 CAN 노드의 송신 대기열을 1000개로 제한(넘치면 가장 오래된 것을 버림) — emu/ra6e1
- `097e92b` 기능 목록 40번 수정(1): 해석기 R_CAN_Close가 대기 중인 CAN 인터럽트를 지움(R_BSP_IrqDisable과 같게) — fsp-can.js
- `95a671e` 기능 목록 40번 수정(2): 해석기 CAN ISR이 끝날 때 그 인터럽트가 다시 대기 중이면(재펜딩·ISR 중 새 이벤트) 더 낮은 번호의 CAN 인터럽트가 … — fsp-can.js
- `bb71451` 기능 목록 40번 수정(4): 해석기 can_callback_args_t에 buffer 멤버(mailbox와 같은 값), 콜백 인자 구조체 멤버를 실제 r_ca… — fsp-can.js, tests/unit
- `ab5fd15` 기능 목록 40번 수정(6): 해석기 R_CAN_Open이 mailbox_count 밖의 메일박스 항목은 읽지 않고 MCTL 0으로(4개짜리 배열을 쓴 cfg … — fsp-can.js
- `f2fda60` 기능 목록 40번 수정(11b): CAN 카드의 ID·Mask 칸에 16진수가 아닌 값을 넣으면 값을 바꾸지 않고 이전 값을 다시 보임 — ra-pinout-ui.js
- `41cde1a` 기능 목록 40번 수정(U2): CAN 카드에서 ID Mode를 바꾸면 Mask를 새 모드의 전체 비교값으로(Extended 0x1FFFFFFF, Standar… — ra-pinout-ui.js
- `a1a95fa` 기능 목록 40번 수정(U1): 직렬 모니터의 CAN 가상 노드에 형식이 틀린 줄을 보내면 '프레임 형식을 확인하세요. 예: 123 01 02 03 (ID와 데… — monitor.js
- `b5b584e` 기능 목록 40번 수정(시험): 리뷰 케이스(Close 뒤 대기 인터럽트·함께 대기한 인터럽트 순서·overrun·buffer·4개 메일박스 배열·원격 프레임 … — scripts/toolchain-shard.mjs, tests/toolchain
- `a4a253c` 기능 목록 40번 수정(시험): 단위 — 모듈 스톱 중 끝난 프레임의 TRMACTIVE, 노드 대기열 1000개, CAN 카드의 16진수가 아닌 입력 유지와 I… — tests/unit
- `0182695` 기능 목록 40번 수정(시험): E2E ra-can — CAN 가상 노드에 형식이 틀린 줄을 보낼 때의 문구, 카드의 16진수가 아닌 ID 입력 유지, ID M… — tests/e2e
- `adb92d9` 기능 목록 50번: 다시 생성한 뒤 "고친 줄을 지웠습니다" 문구 없애기(핀 설정 생성 로그·.ioc 가져오기 경고), 시험 추가 — app.js, firmware-import.js, pinout-ui.js, tests/e2e, tests/unit
- `883c794` 기능 목록 53번: FPB-RA6E1에서 다른 보드로 바꾸지 못하던 오류 — MCU 계열의 GPIO 핀 목록을 Rust(rust/stm-core, WebAsse… — .github/workflows/build-windows.yml, .gitignore, index.html, rust/rust-toolchain.toml, rust/stm-core/Cargo.lock 외 10
- `aa84111` 기능 목록 52번: 한 파일로 생성한 뒤 "주변장치별 .c/.h"로 다시 생성하면 MX_*_Init·핸들·프로토타입이 main.c의 USER CODE로 남던 오… — rust:csource.rs, rust:lib.rs, rust:regen.rs, c-source-edit.js, firmware-import.js 외 3
- `b531341` 기능 목록 52번 시험: E2E — 한 파일로 생성 → 칸을 켜고 "설정 적용" → 나중에 생성해도 MX_*_Init·huart2가 main.c에 남지 않음 — tests/e2e
- `92212b4` RA CAN: ID Mode 처리로 끊긴 설정 카드 값 변환 사슬 복구(RTC·LPM 등 문자열 설정이 NaN이 되던 회귀) — ra-pinout-ui.js
- `e379fe7` 1.61.0: RA CAN(r_can) — 루프백, 가상 CAN 노드, 메일박스 설정, 예제(기능 목록 40번) — update-log-data.js
- 문서만 바꾼 커밋 9개: `41165b8` `a52b3be` `63a7471` `bf00b94` `b074504` `834560e` `64a3056` `0f13336` `63b9244`

## 1.61.1 (2026-11-25)

- `691bdc6` 1.61.1: FPB-RA6E1에서 보드 전환 오류(53번), 주변장치별 .c/.h 전환 시 MX_ 코드가 USER CODE로 남던 오류(52번), 다시 생성 … — update-log-data.js
- 문서만 바꾼 커밋 2개: `d87f463` `b4ec1f4`

## 1.62.0 (2026-11-25)

- `9811d87` 부품 Docs 영역 설치·제거(installDeviceRegions·removeDeviceRegions·moduleNeeds)를 Rust(rust/stm-cor… — rust:docs_regions.rs, rust:family.rs, rust:lib.rs, device-code-insertion.js, rust-core.js
- `b4b5796` 기능 목록 51번: 새 STM32 프로젝트와 예제를 주변장치별 .c/.h로 시작 — Docs 적용은 초기화 코드를 gpio.c 등 생성 파일에(main.c에는 … — rust:couple.rs, rust:docs_regions.rs, rust:lib.rs, device-assistance.js, hal-examples.js 외 5
- `c5761d2` 1.62.0: STM32 주변장치별 .c/.h 생성을 기본값으로 — 새 프로젝트·예제, 부품 Docs 적용(기능 목록 51번) — update-log-data.js
- 문서만 바꾼 커밋 4개: `85560e8` `953ffdf` `acf73db` `df19620`

## 1.62.1 (2026-11-25)

- `ac6c81f` 기능 목록 54번: 편집 → 설정에 "빌드 수준" 탭 — CubeIDE Optimization level을 Debug·Release마다 프로젝트에 저장, 기본 … — desktop/native-build.cjs, rust:build_level.rs, rust:lib.rs, scripts/toolchain-shard.mjs, app.js 외 8
- `4cbd174` 1.62.1: 편집 → 설정의 "빌드 수준" 탭 — CubeIDE Optimization level, 기본 -O0(기능 목록 54번), 1.62.0 게시 기록 — update-log-data.js, tests/unit

## 1.62.2 (2026-11-25)

- `61c3d41` 기능 목록 55번: HAL 코드 생성 확인 창에서 설명 문구 삭제(제목과 버튼만), 시험 — index.html, tests/e2e
- `717d849` 1.62.2: HAL 코드 생성 확인 창의 설명 문구 삭제(기능 목록 55번) — update-log-data.js
- 문서만 바꾼 커밋 3개: `4864fe0` `c9d70da` `e9f6c05`

## 1.63.0 (2026-11-25)

- `07309dc` 기능 목록 56번: 탐색기 — 프로젝트 전체를 한 트리로(Includes·it.h·hal_msp.c), .ioc는 Pinout 창, 구분 표시·안내 문구 삭제,… — rust:explorer.rs, rust:lib.rs, build-environment.js, ide-ui.js, ide.css 외 5
- `7236f33` 1.63.0: 탐색기 — 프로젝트 전체를 한 트리로, 모든 파일을 바로 고침(기능 목록 56번) — update-log-data.js
- 문서만 바꾼 커밋 2개: `658a72d` `4967ad0`

## 1.63.1 (2026-11-25)

- `f15a674` 기능 목록 57번: 코드로 빠르게 켜고 끄는 GPIO 출력을 화면 갱신 사이의 듀티로 표시 — LED가 무작위로 깜빡이지 않고 평균 밝기로(두 엔진, STM32… — rust:duty.rs, rust:lib.rs, scripts/toolchain-shard.mjs, firmware-session.js, pin-duty.js 외 5
- `26c70b9` 1.63.1: 코드로 빠르게 켜고 끄는 GPIO 핀의 LED를 듀티로 표시(기능 목록 57번) — update-log-data.js
- 문서만 바꾼 커밋 3개: `71484a6` `e6013ef` `613afdc`

## 1.63.2 (2026-11-25 ~ 2026-11-26)

- `6cadb51` 의존성 업데이트(기능 목록 58번, PR #7과 같은 변경): electron 45.4.1, dompurify 3.4.18, eslint 10.15.0, glo… — THIRD_PARTY_NOTICES.md
- `514e223` 1.63.2: 의존성 업데이트(기능 목록 58번) — Electron 45.4.1(보안 수정), DOMPurify 3.4.18 등 — update-log-data.js
- 문서만 바꾼 커밋 9개: `c08cebc` `7890c7b` `b8c22ab` `57a9732` `f4f7017` `f25ff8d` `831b8bb` `e316171` `25e314b`

## 1.63.3 (2026-11-26)

- `ac7a207` 클록 트리 계산을 Rust로 옮김(기능 목록 62번 1단계) — rust:clock.rs, rust:lib.rs, clock-tree.js
- `25fdd88` 클록 트리: 1.63.2의 JavaScript 답과 비교하는 기록 시험, 표의 키 순서 유지 — clock-tree.js, tests/fixtures, tests/unit
- `404fe96` 1.63.3: Rust 마이그레이션 시작(62번), 회귀 검증 기준선·점검표(63번) — AGENTS.md, update-log-data.js
- 문서만 바꾼 커밋 15개: `47d9bf6` `f9b0190` `97ca511` `c06225e` `0903b22` `921ca27` `b9627fc` `d9e50c5` `87918c8` `cde927e` `cca363d` `1050af9` `dcedea6` `628d906` `ddc9eb7`

## 1.63.4 (2026-11-26)

- `74e54c6` 타이머·UART·I2C/SPI·GPIO 설정 계산을 Rust로 옮김(기능 목록 62번 1단계) — rust/stm-core/Cargo.lock, rust/stm-core/Cargo.toml, rust:lib.rs, rust:periph.rs, bus-config.js 외 7
- `acbe420` 계열 프로필·NVIC·ADC·DAC·워치독·RTC 설정 계산을 Rust로 옮김(기능 목록 62번 1단계) — rust:lib.rs, rust:mcu.rs, adc-config.js, dac-config.js, mcu-family.js 외 6
- `c64d723` 1.63.4: Rust 마이그레이션 1단계 완료(62번) — 핀·주변장치 설정 계산 — update-log-data.js
- 문서만 바꾼 커밋 1개: `c704ee2`

## 1.63.5 (2026-11-26)

- `1856b0d` C 코드 정렬·C 심볼·구조체 필드 읽기를 Rust로 옮김(기능 목록 62번 2단계) — rust/stm-core/Cargo.lock, rust/stm-core/Cargo.toml, rust:cformat.rs, rust:csymbols.rs, rust:jsre.rs 외 5
- `e346e40` C 소스 편집·소스 파일 목록·IRQ 핸들러를 Rust로 옮김(기능 목록 62번 2단계) — rust:csedit.rs, rust:csource.rs, rust:lib.rs, c-source-edit.js, irq-handlers.js 외 2
- `8bbbf37` 1.63.5: Rust 마이그레이션 2단계(62번) — C 소스 도구 — update-log-data.js
- 문서만 바꾼 커밋 1개: `661a9c7`

## 1.63.6 (2026-11-26)

- `fb3760d` HAL main.c 생성기를 Rust로 옮김(기능 목록 62번 3단계) — rust:clock.rs, rust:halgen.rs, rust:lib.rs, rust:mcu.rs, hal-generator.js 외 1
- `343f536` Pinout 설정의 검사·문제 목록·표를 Rust로 옮김(기능 목록 62번 3단계) — rust:halgen.rs, rust:lib.rs, rust:mcuconfig.rs, mcu-config.js, tests/fixtures
- `85fb3f4` 1.63.6: Rust 마이그레이션 3단계 시작(62번) — HAL 생성기, Pinout 설정 검사 — update-log-data.js
- 문서만 바꾼 커밋 1개: `6c39be3`

## 1.63.7 (2026-11-26)

- `40c412a` 주변장치별 .c/.h 나누기와 generateHal을 Rust로 옮김(기능 목록 62번 3단계) — rust:lib.rs, rust:pfiles.rs, mcu-config.js, peripheral-files.js, tests/fixtures
- `8c3ff8f` .ioc 가져오기와 UART 콘솔 설정을 Rust로 옮김(기능 목록 62번 3단계) — rust:ioc.rs, rust:lib.rs, mcu-config.js, tests/fixtures
- `598f571` 1.63.7: Rust 마이그레이션 3단계(62번) — 주변장치별 파일, generateHal, .ioc 가져오기 — update-log-data.js
- 문서만 바꾼 커밋 1개: `045a15c`

## 1.63.8 (2026-11-26 ~ 2026-11-27)

- `58b7d8f` Rust 마이그레이션 3단계(62번): .ioc 내보내기와 빌드 환경을 Rust로 — rust:buildenv.rs, rust:iocout.rs, rust:lib.rs, build-environment.js, ioc-export.js 외 1
- `a3054c9` 1.63.8: Rust 마이그레이션 3단계(62번) — .ioc 내보내기, 빌드 환경 — update-log-data.js
- 문서만 바꾼 커밋 1개: `c4f5cf2`

## 1.63.9 (2026-11-27)

- `beba49b` Rust 마이그레이션 3단계(62번): RA 설정(ra-config)을 Rust로 — rust:lib.rs, rust:raconfig.rs, ra-config.js, rust-core.js, tests/fixtures
- `30f8280` 1.63.9: Rust 마이그레이션 3단계(62번) — RA 설정 — update-log-data.js
- 문서만 바꾼 커밋 1개: `aaf99a1`

## 1.63.10 (2026-11-27)

- `729ec49` Rust 마이그레이션 3단계(62번): RA 생성기(ra-generator)를 Rust로 — rust:lib.rs, rust:raconfig.rs, rust:ragen.rs, rust:ragen_text.rs, ra-generator.js 외 1
- `302edea` 1.63.10: Rust 마이그레이션 3단계(62번) — RA 생성기 — update-log-data.js
- 문서만 바꾼 커밋 1개: `aefac67`

## 1.63.11 (2026-11-27)

- `2e53497` Rust 마이그레이션 4단계(62번): 고친 생성 파일의 재생성 처리(project-overrides)를 Rust로 — rust:lib.rs, rust:overrides.rs, project-overrides.js, tests/fixtures
- `2cb31a9` 1.63.11: Rust 마이그레이션 4단계(62번) — 고친 생성 파일의 재생성 처리 — update-log-data.js
- 문서만 바꾼 커밋 1개: `b9a6e11`

## 1.63.12 (2026-11-27)

- `a77b402` Rust 마이그레이션 4단계(62번): 보드 표와 장치 정의를 Rust로, Math 함수는 호스트 것을 씀 — rust:boards.rs, rust:data/device_defs.json, rust:devdefs.rs, rust:jsmath.rs, rust:lib.rs 외 4
- `b7ad366` Rust 마이그레이션 4단계(62번): 부품 카탈로그 자료와 파생 표를 Rust로 — rust:catalog.rs, rust:data/catalog_tables.json, rust:data/device_catalog.json, rust:data/l298.json, rust:data/part_datasheets.json 외 9
- `880e665` 1.63.12: Rust 마이그레이션 4단계(62번) — 보드·장치 정의·부품 카탈로그 표 — update-log-data.js
- 문서만 바꾼 커밋 1개: `a29bfeb`

## 1.63.13 (2026-11-27)

- `41828b8` Rust 마이그레이션 4단계(62번): 부품 정의와 단자 위치 계산(components)을 Rust로 — rust:catalog.rs, rust:data/basic_parts.json, rust:jsmath.rs, rust:lib.rs, rust:parts.rs 외 5
- `5a70bab` 1.63.13: Rust 마이그레이션 4단계(62번) — 부품 정의와 단자 위치 — update-log-data.js
- 문서만 바꾼 커밋 1개: `592f78e`

## 1.63.14 (2026-11-27)

- `f848b19` Rust 마이그레이션 4단계(62번): 좌표·행렬 계산(geometry)을 Rust로, 소수 읽기·찍기를 정확히 — rust/stm-core/Cargo.toml, rust:geom.rs, rust:jsmath.rs, rust:lib.rs, rust:mcu.rs 외 3
- `e7b2cad` Rust 마이그레이션 4단계(62번): 헤더 핀·브레드보드 구멍 표(pins)를 Rust로 — rust:lib.rs, rust:pins.rs, pins.js, tests/fixtures
- `0c728b9` 1.63.14: Rust 마이그레이션 4단계(62번) — 좌표·행렬 계산, 핀·구멍 표 — update-log-data.js
- 문서만 바꾼 커밋 1개: `7df1094`

## 1.63.15 (2026-11-27)

- `63d8354` Rust 쪽 자체 hypot(hypot_fast)과 Math.hypot 대조 시험(62번 4단계 준비) — rust:jsmath.rs, tests/unit
- `fca673e` Rust 마이그레이션 4단계(62번): 꽂을 자리 찾기와 브레드보드 이동(placement, breadboards)을 Rust로 — rust:geom.rs, rust:lib.rs, rust:pins.rs, rust:place.rs, breadboards.js 외 4
- `8f213ff` 1.63.15: Rust 마이그레이션 4단계(62번) — 꽂을 자리 찾기, 브레드보드 이동 — update-log-data.js
- 문서만 바꾼 커밋 1개: `d60902e`

## 1.63.16 (2026-11-27)

- `8c967a0` Rust 마이그레이션 4단계(62번): 추가 보드 부품(devboards)의 핀·넷·자리를 Rust로 — rust:devboards.rs, rust:lib.rs, devboards.js, tests/fixtures
- `6d130ad` 1.63.16: Rust 마이그레이션 4단계(62번) — 추가 보드 부품 — update-log-data.js
- 문서만 바꾼 커밋 1개: `6ba55db`

## 1.63.17 (2026-11-27)

- `5400090` Rust 마이그레이션 4단계(62번): 프로젝트 검사와 빈 프로젝트(project)를 Rust로 — rust:csedit.rs, rust:lib.rs, rust:place.rs, rust:project.rs, project.js 외 1
- `86a807f` 1.63.17: Rust 마이그레이션 4단계(62번) — 프로젝트 검사와 빈 프로젝트 — update-log-data.js
- 문서만 바꾼 커밋 1개: `5704fe7`

## 1.63.18 (2026-11-27)

- `917ed79` Rust 마이그레이션 4단계(62번): 프로젝트 도구(코드·보드 초기화, CubeIDE 가져오기, Pinout 회로, USB 디스크립터)를 Rust로 — rust:data/usb_descriptor.json, rust:lib.rs, rust:project.rs, rust:ptools.rs, board-reset.js 외 6
- `b2df8e4` 1.63.18: Rust 마이그레이션 4단계(62번) — 프로젝트 도구 — update-log-data.js

## 1.63.19 (2026-11-27)

- `0213942` Rust 마이그레이션 4단계(62번): 크기 조절·보드 이동/회전·표면 제거(resize, surface-move, surfaces)를 Rust로 — rust:edit.rs, rust:lib.rs, rust:place.rs, components.js, resize-apply.js 외 4
- `d6dc1ea` 1.63.19: Rust 마이그레이션 4단계(62번) — 크기 조절·보드 이동/회전·표면 제거 — update-log-data.js

## 1.63.20 (2026-11-27)

- `66823d3` Rust 마이그레이션 4단계(62번): 회로의 넷 구성과 풀이(engine)를 Rust로 — rust:circuit.rs, rust:lib.rs, catalog-electrical.js, catalog-topology.js, circuit-topology.js 외 5
- `45fc32f` 1.63.20: Rust 마이그레이션 4단계(62번) — 회로의 넷 구성과 풀이 — update-log-data.js

## 1.63.21 (2026-11-27 ~ 2026-12-07)

- `c247826` 시험 창을 3번 디스플레이의 맨 뒤에서 띄우기(실행 규칙) — AGENTS.md, tests/e2e
- `bfc17bf` Rust 마이그레이션 4단계(62번): 자동 배선(wire-router)과 핀 허용 전압(pin-tolerance)을 Rust로 — rust:lib.rs, rust:pins.rs, rust:route.rs, rust:tolerance.rs, pin-tolerance.js 외 3
- `a5dabb5` 1.63.21: Rust 마이그레이션 4단계(62번) — 자동 배선, 핀 허용 전압 — update-log-data.js
- 문서만 바꾼 커밋 3개: `e23c69b` `498ef8a` `451f10d`

## 1.63.22 (2026-12-07)

- `32fc991` Rust 마이그레이션 4단계(62번): 끝점 조회, 배선 끝(wire-ends), 회로 편집의 상자 선택·꺾임점·붙여넣기를 Rust로 — rust:cedit.rs, rust:devboards.rs, rust:ends.rs, rust:lib.rs, rust:pins.rs 외 7
- `4b40686` 1.63.22: Rust 마이그레이션 4단계(62번) — 끝점 조회, 배선 끝, 회로 편집 — update-log-data.js
- 문서만 바꾼 커밋 1개: `086289b`

## 1.63.23 (2026-12-07)

- `a2ef866` Rust 마이그레이션 5단계 ①(62번): 에뮬레이터의 CPU 코어, 메모리, SCS·NVIC를 Rust로 — rust:emu, rust:lib.rs, emu, emu/ra6e1, rust-core.js
- `24fccfe` 1.63.23: Rust 마이그레이션 5단계 ①(62번) — CPU 코어, 메모리, SCS·NVIC — update-log-data.js
- 문서만 바꾼 커밋 1개: `994ac4f`

## 1.63.24 (2026-12-07)

- `9f452e5` Rust 마이그레이션 5단계 ②(62번): ELF 읽기(심볼, 디버그 줄 정보)를 Rust로 — rust:emu, rust:lib.rs, emu, rust-core.js
- `0692eab` 1.63.24: Rust 마이그레이션 5단계 ②(62번) — ELF 읽기 — update-log-data.js
- 문서만 바꾼 커밋 1개: `822ca28`

## 1.63.25 (2026-12-07)

- `69656ef` Rust 마이그레이션 5단계 ③-1: 주변장치 모델의 틀, RCC와 시스템 블록을 Rust로 이전 — rust:emu, rust:emu/stm32, emu/stm32f103, emu/stm32f446, rust-core.js 외 2
- `d607482` 1.63.25: Rust 마이그레이션 5단계 ③-1(62번) — 주변장치 모델의 틀, RCC와 시스템 블록 — update-log-data.js
- 문서만 바꾼 커밋 2개: `670f65a` `e8a69e9`

## 1.63.26 (2026-12-07)

- `21cc62d` Rust 마이그레이션 5단계 ③-2: 타이머 모델을 Rust로 이전 — rust:emu, rust:emu/stm32, emu/stm32f446, tests/emu, tests/fixtures
- `1078e83` 1.63.26: Rust 마이그레이션 5단계 ③-2(62번) — 타이머 — update-log-data.js
- 문서만 바꾼 커밋 1개: `1f66bb0`

## 1.63.27 (2026-12-07)

- `bdf3d76` Rust 마이그레이션 5단계 ③-3: DAC, DMA, ADC 모델을 Rust로 이전 — rust:emu, rust:emu/stm32, emu/stm32f103, emu/stm32f446, tests/emu 외 1
- `5785517` 1.63.27: Rust 마이그레이션 5단계 ③-3(62번) — DAC, DMA, ADC — update-log-data.js
- 문서만 바꾼 커밋 1개: `70ada92`

## 1.63.28 (2026-12-07)

- `29c7e04` Rust 마이그레이션 5단계 ③-4: RTC와 F103 시스템 블록을 Rust로 이전, ADC 껍데기의 빠진 메서드 보완 — rust:emu, rust:emu/stm32, emu/stm32f103, emu/stm32f446, tests/emu 외 1
- `4b667c7` 1.63.28: Rust 마이그레이션 5단계 ③-4(62번) — RTC, F103 시스템 블록 (1.63.27의 CI 실패 수정 포함) — update-log-data.js

## 1.63.29 (2026-12-07)

- `ce7ce53` Rust 마이그레이션 5단계 ③-5: 신호 기록(선, 잡음, 해석, UART 수신 탐색)을 Rust로 이전 — rust:emu/stm32, emu/stm32f446, tests/emu, tests/fixtures
- `115a223` 1.63.29: Rust 마이그레이션 5단계 ③-5(62번) — 신호 기록 — update-log-data.js
- 문서만 바꾼 커밋 1개: `2c6c9b0`

## 1.63.30 (2026-12-07)

- `dcd7188` Rust 마이그레이션 5단계 ③-6: USART 모델의 레지스터와 송수신 상태를 Rust로 이전 — rust:emu, rust:emu/stm32, emu/stm32f446, tests/emu, tests/fixtures
- `a7abcbe` 1.63.30: Rust 마이그레이션 5단계 ③-6(62번) — USART — update-log-data.js

## 1.63.31 (2026-12-07)

- `e3a4c34` Rust 마이그레이션 5단계 ③-7: SPI 모델의 레지스터와 프레임 상태를 Rust로 이전 — rust:emu, rust:emu/stm32, emu/stm32f446, tests/emu, tests/fixtures
- `816d3b7` 1.63.31: Rust 마이그레이션 5단계 ③-7(62번) — SPI — update-log-data.js

## 1.63.32 (2026-12-07)

- `2ce1654` Rust 마이그레이션 5단계 ③-8: I2C 모델의 레지스터와 순서 제어를 Rust로 이전 — rust:emu, rust:emu/stm32, emu/stm32f446, tests/emu, tests/fixtures
- `30259c3` 1.63.32: Rust 마이그레이션 5단계 ③-8(62번) — I2C — update-log-data.js

## 1.63.33 (2026-12-07)

- `90dccf0` Rust 마이그레이션 5단계 ③-9: CAN 모델을 Rust로 이전 — rust:emu, rust:emu/stm32, emu/stm32f446, tests/emu, tests/fixtures
- `fc6344d` 1.63.33: Rust 마이그레이션 5단계 ③-9(62번) — CAN — update-log-data.js

## 1.63.34 (2026-12-07)

- `fb27aa3` SD 카드와 SDIO 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/stm32, emu/stm32f446, rust-core.js, tests/emu 외 1
- `351d19b` 1.63.34: SD 카드·SDIO 모델 이전 기록과 버전 올림 — update-log-data.js

## 1.63.35 (2026-12-07)

- `fb3268b` DCMI 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/stm32, emu/stm32f446, tests/emu, tests/fixtures
- `f3054eb` GPIO 포트와 ADC 공통 레지스터 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/stm32, emu/stm32f103, emu/stm32f446, tests/emu 외 1
- `cab3cb6` RA CAN E2E 시험이 대상 목록을 기다린 뒤 확인하도록 고침 — tests/e2e
- `225e2c4` 1.63.35: DCMI·GPIO 포트·ADC 공통 레지스터 이전 기록과 버전 올림 — update-log-data.js

## 1.63.36 (2026-12-07)

- `bb42e4e` 칩의 스케줄러와 시간 기준을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/stm32, emu/ra6e1, emu/stm32f103, emu/stm32f446 외 2
- `b6f0d3e` 1.63.36: 칩의 스케줄러·시간 기준 이전 기록과 버전 올림 — update-log-data.js

## 1.63.37 (2026-12-07)

- `fe94c5c` RA6E1의 ELC와 AGT 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `30739af` RA6E1의 워치독(WDT·IWDT)과 GPT 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `2ecfda3` RA6E1의 ADC12와 DTC 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `e1f43e9` 1.63.37: RA6E1 ELC·AGT·워치독·GPT·ADC12·DTC 이전 기록과 버전 올림 — update-log-data.js

## 1.63.38 (2026-12-07 ~ 2026-12-08)

- `ab84ec8` RA6E1의 DMAC와 RTC 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `2e62d6c` RA6E1의 SCI와 RSPI 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `388cdf8` 1.63.38: RA6E1 DMAC·RTC·SCI·RSPI 이전 기록과 버전 올림 — update-log-data.js
- 문서만 바꾼 커밋 1개: `fa6ae30`

## 1.63.39 (2026-12-08)

- `bac51e7` RA6E1의 RIIC와 플래시 시퀀서 모델을 Rust로 옮기고, RTC 기록 시험이 시간대를 타지 않게 고침 (기능 62, 5단계 ③) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `5407902` 1.63.39: RA6E1 RIIC·플래시 시퀀서 이전 기록과 버전 올림 (1.63.38의 내용을 함께 게시) — update-log-data.js

## 1.63.40 (2026-12-08)

- `2e0994f` RA6E1의 CAN 모델을 Rust로 옮김 (기능 62, 5단계 ③) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `9de1a05` Clock 탭: 원하는 클록 값을 적고 "반영"으로 설정 맞추기 (기능 64) — rust:clock.rs, rust:lib.rs, clock-tree.js, clock-ui.js, preferences.css 외 3
- `d346461` 1.63.40: RA6E1 CAN 이전과 Clock 탭 "반영"(기능 64) 기록, 버전 올림 — update-log-data.js

## 1.63.41 (2026-12-08)

- `c8607ab` Clock 탭: 적은 클록 값을 적는 즉시 판단 — 만들 수 없는 값은 빨간 취소선, 표 아래에 사유와 가까운 값 (기능 64) — rust:clock.rs, clock-tree.js, clock-ui.js, preferences.css, style.css 외 2
- `6c576b8` 코드 지도 추가: 기능별 코드 위치와 커밋 번호(docs/CODEMAP.md), 첫 버전부터의 버전 순 커밋 이력 — AGENTS.md, CLAUDE.md, scripts/build-codemap.mjs
- `98e1c74` 1.63.41: 적은 클록 값을 적는 즉시 판단(기능 64 2차)과 코드 지도 기록, 버전 올림 — update-log-data.js

## 1.63.42 (2026-12-08)

- `0d865b5` Clock 탭: "반영" 버튼을 "설정으로 HAL 코드 생성"과 같은 색으로, 오른쪽에 두고 옆의 안내 문구를 없앰 (기능 64) — clock-ui.js, preferences.css, style.css, tests/e2e
- `b7047f0` 1.63.42: "반영" 버튼의 모양과 자리(기능 64 3차) 기록, 버전 올림 — scripts/build-codemap.mjs, update-log-data.js
- 문서만 바꾼 커밋 1개: `a62fae7`

## 1.63.43 (2026-12-08)

- `d7ed4e6` CAN을 Pinout 주변장치로 추가하고 내장 해석기에서 단일 보드 CAN 통신을 실행 (기능 65, 1차) — rust:canconfig.rs, rust:couple.rs, rust:csedit.rs, rust:halgen.rs, rust:ioc.rs 외 22
- `a79dae4` CAN 버스를 에뮬레이터에도 연결하고 CAN 예제 세 개를 추가 (기능 65, 2차) — rust:data/catalog_tables.json, advanced-examples.js, can-bus.js, emu/stm32f103, emu/stm32f446 외 7
- `3a758e9` 1.63.43: STM32 CAN(기능 65) 기록과 버전 올림 — scripts/build-codemap.mjs, update-log-data.js

## 1.63.44 (2026-12-08)

- `60f1bfa` 한 회로의 STM32 보드끼리 CAN 통신 (기능 66): F446RE ⇄ F103RB 예제 — can-bus.js, firmware-session.js, hal-can.js, session.js, stm32-boards.js 외 4
- `95c629b` 1.63.44: 한 회로의 STM32 보드끼리 CAN(기능 66) 기록과 버전 올림 — scripts/build-codemap.mjs, update-log-data.js, tests/e2e, tests/toolchain

## 1.63.45 (2026-12-08)

- `b6a02d1` 1.63.45: 의존성과 CI 도구를 최신으로 (기능 67, 보안) — .github/workflows/build-windows.yml, THIRD_PARTY_NOTICES.md, update-log-data.js

## 1.63.46 (2026-12-08)

- `de67239` 프로젝트를 폴더로: 시작 화면(최근 프로젝트·만들기·열기), 기본 폴더, 폴더 자동 저장 (기능 68) — desktop/main.cjs, desktop/preload.cjs, desktop/projects.cjs, desktop/workspace.cjs, app-core.js 외 9
- `d66132c` 1.63.46: 프로젝트를 폴더로(기능 68) 기록과 버전 올림 — scripts/build-codemap.mjs, update-log-data.js

## 1.63.47 (2026-12-08)

- `53bdfec` 1.63.47: 보드 간 CAN 툴체인 시험 수정, 1.63.46의 내용 게시 — update-log-data.js, tests/toolchain

## 1.63.48 (2026-12-08)

- `942a137` 회로 파일 가져오기: 여러 개 한 번에, 마지막으로 가져온 폴더에서 열기 (기능 69) — desktop/main.cjs, desktop/preload.cjs, desktop/projects.cjs, app-files.js, app.js 외 3
- `1cf5f0f` E2E ra-can: 불러오기 뒤 열린 프로젝트의 내용까지 기다리도록 고침 — tests/e2e
- `a6859b4` 1.63.48: 문서·버전 — 회로 파일 여러 개 가져오기, 가져온 폴더 기억 (기능 69) — scripts/build-codemap.mjs, update-log-data.js
- 문서만 바꾼 커밋 4개: `3a43783` `9ef7d84` `47c958e` `bdeb68b`

## 1.63.49 (2026-12-08)

- `bb14e30` RA 프로젝트가 열린 상태에서 HAL 예제를 NUCLEO 핀으로 만들도록 고침 — hal-examples.js
- `1c46995` 시작 화면과 새 프로젝트 화면을 피그마 시안대로, 시작 화면 창은 작게 (기능 70) — desktop/main.cjs, desktop/preload.cjs, ide-ui.js, ide.css, project-folder-ui.js 외 1
- `31f5223` 1.63.49: 문서·버전 — 시작 화면·새 프로젝트 화면을 시안대로, 시작 화면 창 크기, RA에서의 HAL 예제 수정 (기능 70) — update-log-data.js
- 문서만 바꾼 커밋 1개: `a0cd7ae`

## 1.63.50 (2026-12-08)

- `fbd4dcb` Rust 이전(62번, 5단계 ③-17): RA6E1의 USBFS 모델과 그 PC를 Rust로 — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `bc31e73` 1.63.50: 문서·버전 — RA6E1의 USBFS 모델을 Rust로 (62번 5단계 ③-17) — update-log-data.js

## 1.63.51 (2026-12-08 ~ 2026-12-09)

- `b9cb774` 프로젝트 폴더에 CubeMX 설정 파일(.ioc) 쓰기 (기능 71, 게시 전) — desktop/workspace.cjs, rust:iocout.rs, ide-ui.js, ioc-export.js, tests/e2e 외 1
- `823f5f4` 프로젝트 폴더를 CMake 프로젝트로: CMakeLists.txt와 빌드에 드는 파일 쓰기 (기능 72) — desktop/workspace.cjs, rust:buildenv.rs, scripts/toolchain-shard.mjs, build-environment.js, ide-ui.js 외 3
- `0354f77` 1.63.51: 문서·버전 — 프로젝트 폴더에 .ioc와 CMake 프로젝트(CLion) (기능 71·72) — update-log-data.js
- 문서만 바꾼 커밋 2개: `d7cc9b5` `737cff6`

## 1.63.52 (2026-12-09 ~ 2026-12-14)

- `a2edc32` .ioc 내보내기를 STM32CubeMX가 그대로 받아들이는 형식으로 (기능 73) — rust:iocout.rs, scripts/toolchain-shard.mjs, tests/fixtures, tests/toolchain, tests/unit
- `a5af801` 1.63.52: 문서·버전 — .ioc 내보내기를 CubeMX의 형식으로 (기능 73) — update-log-data.js
- 문서만 바꾼 커밋 1개: `1cba495`

## 1.63.53 (2026-12-14)

- `a53d2f9` 시작 화면 창 크기를 1280×960으로 — desktop/main.cjs, tests/e2e
- `e4f2cd7` 32비트 타이머(TIM2·TIM5)에서 최상위 비트가 선 ARR·CNT·CCR이 음수가 되던 결함 수정 — rust:emu/stm32, tests/emu
- `07badda` 1.63.53: 문서·버전 — 32비트 타이머 결함 수정, 시작 화면 창 1280×960 — update-log-data.js
- 문서만 바꾼 커밋 1개: `c89ce29`

## 1.63.54 (2026-12-14)

- `fd89fa5` 타이머: 주기(ARR)보다 큰 카운터(CNT)가 폭 끝까지 세도록 수정 — rust:emu/stm32, tests/emu, tests/fixtures, tests/interp
- `c0ede99` .ioc: 동기식 USART의 클록 설정과 카메라 예제의 DCMI를 CubeMX가 받아들이도록 수정 — rust:halgen.rs, rust:iocout.rs, advanced-examples.js, hal.js, tests/toolchain 외 1
- `dc236cd` E2E: 시작 화면 창의 처음 크기(1280×960) 자동 시험 추가 — tests/e2e
- `1a804d1` 1.63.54: 문서·버전 — 남겨 둔 결함 정리(CNT > ARR, 동기식 USART, 카메라 DCMI) — update-log-data.js
- 문서만 바꾼 커밋 1개: `d0802de`

## 1.63.55 (2026-12-14)

- `48d1b5c` E2E: 시작 창 크기 시험을 작은 화면(CI 러너)에서도 맞게 — tests/e2e
- `bc06d49` Rust 이전(62번) 5단계 ③-18: RA6E1 칩의 자체 블록(시스템·ICU·포트·레지스터 파일) — rust:emu, rust:emu/ra6e1, emu/ra6e1, emu/stm32f446, tests/emu 외 1
- `caec292` 1.63.55: 문서·버전 — Rust 이전 5단계 ③-18(RA6E1 칩의 자체 블록) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.56 (2026-12-14)

- `c8531c7` Rust 이전(62번) 5단계 ③-19: RA6E1의 저전력 모델 — rust:emu, rust:emu/ra6e1, rust:raconfig.rs, emu/ra6e1, emu/stm32f446 외 2
- `92b3929` 1.63.56: 문서·버전 — Rust 이전 5단계 ③-19(RA6E1의 저전력 모델) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.57 (2026-12-14)

- `1694cdb` Rust 이전(62번) 5단계 ④-1: 코어가 주변장치 레지스터를 Rust 안에서 바로 읽고 쓴다 — rust:emu, emu, emu/ra6e1, emu/stm32f103, emu/stm32f446 외 2
- `738ea0a` 직접 접근 앞의 예약 이벤트에서 난 폴트도 코어에 넘긴다 — emu
- `2c1f7aa` 1.63.57: 문서·버전 — Rust 이전 5단계 ④-1(코어의 직접 레지스터 접근) — update-log-data.js
- 문서만 바꾼 커밋 1개: `93740bf`

## 1.63.58 (2026-12-14)

- `2e4dea8` Rust 이전(62번) 5단계 ④-2: 모델의 예약 이벤트·시각·클록을 Rust 안에서 답한다 — rust:emu, emu, emu/ra6e1, emu/stm32f446
- `2451d42` 1.63.58: 문서·버전 — Rust 이전 5단계 ④-2(모델의 예약 이벤트·시각·클록) — update-log-data.js

## 1.63.59 (2026-12-14)

- `e856df5` Rust 이전(62번) 5단계 ④-3: machine.run의 조각 루프를 Rust에서 돈다 — rust:emu, emu, emu/ra6e1, emu/stm32f103, emu/stm32f446 외 2
- `3578caa` 1.63.59: 문서·버전 — Rust 이전 5단계 ④-3(실행 루프) — update-log-data.js

## 1.63.60 (2026-12-14)

- `abdf646` Rust 이전(62번) 5단계 ④-4: 칩의 인터럽트 선 묶음과 타이머가 묻는 것을 Rust에서 — rust:emu, emu, emu/ra6e1, emu/stm32f446
- `12b8f9e` 1.63.60: 문서·버전 — Rust 이전 5단계 ④-4(인터럽트 선 묶음, 타이머가 묻는 것) — update-log-data.js

## 1.63.61 (2026-12-14)

- `b0442f3` Rust 이전(62번) 6단계 ①: 내장 인터프리터의 C 파서 — rust:cparse.rs, rust:lib.rs, parser.js, tests/unit
- `5f89d46` 1.63.61: 문서·버전 — Rust 이전 6단계 ①(C 파서) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.62 (2026-12-14)

- `1a4ae43` Rust 이전(62번) 6단계 ②: 인터프리터의 전처리기와 중복 핸들러 검사 — rust:cprep.rs, rust:irqdup.rs, rust:lib.rs, hal-source.js, irq-duplicates.js 외 1
- `aa57603` 1.63.62: 문서·버전 — Rust 이전 6단계 ②(전처리기, 중복 핸들러 검사) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.63 (2026-12-14)

- `688377a` Rust 이전(62번) 6단계 ③: HAL 프로젝트 컴파일(compileHal)과 예제 보조 함수 펼치기(c-inline) — rust:chal.rs, rust:cinline.rs, rust:cparse.rs, rust:cprep.rs, rust:lib.rs 외 4
- `e7e8c8f` 1.63.63: 문서·버전 — Rust 이전 6단계 ③(compileHal, c-inline) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.64 (2026-12-14)

- `7da969a` Rust 이전(62번) 6단계 ④: 내장 인터프리터의 실행기 — rust:interp/abi.rs, rust:interp/exec.rs, rust:interp/mod.rs, rust:interp/tree.rs, rust:lib.rs 외 6
- `0932c1e` 1.63.64: 문서·버전 — Rust 이전 6단계 ④(인터프리터의 실행기) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.65 (2026-12-14)

- `616d649` Rust 이전(62번) 6단계 ⑤: 실행 중인 프로그램의 C 라이브러리(printf, 문자열 함수, 바이트 변환) — rust:interp/abi.rs, rust:interp/mod.rs, rust:interp/stdio.rs, rust:interp/tree.rs, rust:lib.rs 외 4
- `cabe2e9` 1.63.65: 문서·버전 — Rust 이전 6단계 ⑤(C 라이브러리) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.66 (2026-12-14)

- `24ed111` Rust 이전(62번) 6단계 ⑥: 버퍼를 바이트로 다루기(hal-memory) — rust:interp/abi.rs, rust:interp/bytes.rs, rust:interp/mod.rs, hal-memory.js, runtime.js 외 2
- `61e5e06` Rust 이전(62번) 6단계 ⑦: HAL 인터프리터의 NVIC 모델(hal-nvic) — rust:halnvic.rs, rust:lib.rs, hal-nvic.js, tests/interp, tests/unit
- `6b7f1e0` 1.63.66: 문서·버전 — Rust 이전 6단계 ⑥·⑦(버퍼의 바이트 보기, NVIC 모델) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.67 (2026-12-14)

- `2d69f1c` Rust 이전(62번) 6단계 ⑧: 워치독 어댑터(hal-wdg) — Rust 쪽에서 도는 첫 어댑터 — rust:interp/abi.rs, rust:interp/halwdg.rs, rust:interp/mod.rs, rust:interp/stdio.rs, rust:lib.rs 외 4
- `f87fba6` 저장: 파일 저장 뒤에 폴더 자동 저장이 "파일 저장됨"을 덮어쓰지 않게 — app-core.js, app-files.js
- `3765518` 1.63.67: 문서·버전 — Rust 이전 6단계 ⑧(워치독 어댑터), 저장 상태 경합 수정 — scripts/build-codemap.mjs, update-log-data.js

## 1.63.68 (2026-12-14 ~ 2026-12-15)

- `ab36c74` Rust 이전(62번) 6단계 ⑨: RTC 어댑터(hal-rtc) — rust:interp/abi.rs, rust:interp/halrtc.rs, rust:interp/mod.rs, rust:lib.rs, hal-rtc.js 외 2
- `01aedd1` 1.63.68: 문서·버전 — Rust 이전 6단계 ⑨(RTC 어댑터) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.69 (2026-12-15)

- `dc0c1a8` 시험: RTC 실행 기록을 인터럽트가 켜진 프로그램으로 다시 남김, 타이머 프로그램의 실행 기록 추가 — tests/fixtures, tests/interp
- `cfdfe3b` Rust 이전(62번) 6단계 ⑩: 타이머 어댑터(hal-timers) — rust:interp/abi.rs, rust:interp/haltim.rs, rust:interp/mod.rs, hal-timers.js, runtime.js 외 1
- `b88bf58` 1.63.69: 문서·버전 — Rust 이전 6단계 ⑩(타이머 어댑터) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.70 (2026-12-16)

- `4d47578` Rust 이전(62번) 6단계 ⑪: DMA 전송 엔진과 HAL_DMA_* 함수(hal-dma) — rust:interp/abi.rs, rust:interp/exec.rs, rust:interp/haldma.rs, rust:interp/mod.rs, rust:lib.rs 외 3
- `c41cc84` 1.63.70: 문서·버전 — Rust 이전 6단계 ⑪(DMA 전송 엔진) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.71 (2026-12-16)

- `3d1f4df` Rust 이전(62번) 6단계 ⑫: DAC 어댑터(hal-dac) — rust:interp/abi.rs, rust:interp/haldac.rs, rust:interp/haldma.rs, rust:interp/mod.rs, rust:lib.rs 외 3
- `ce3b37f` Rust 이전(62번) 6단계 ⑬: 동기 USART 어댑터(hal-usart) — rust:interp/abi.rs, rust:interp/haldma.rs, rust:interp/halusart.rs, rust:interp/mod.rs, hal-usart.js 외 2
- `ac07b05` 폴더 프로젝트: 이미 고른 충돌을 다시 묻던 결함 수정 — project-folder-ui.js, tests/e2e
- `419b905` CAN 모델 결함 수정: 송신 메일박스 3개, 송신 순서, 중단, 절전 — rust:emu/stm32, emu/stm32f446, hal-can.js, tests/emu, tests/fixtures 외 1
- `c7035bf` Rust 이전(62번) 6단계 ⑭: CAN 드라이버(hal-can) — rust:interp/abi.rs, rust:interp/halcan.rs, rust:interp/mod.rs, rust:lib.rs, hal-can.js 외 1
- `4a05d77` 1.63.71: 문서·버전 — Rust 이전 6단계 ⑫~⑭(DAC, 동기 USART, CAN), 결함 수정 2건 — scripts/build-codemap.mjs, update-log-data.js

## 1.63.72 (2026-12-16)

- `e823eda` Rust 이전(62번) 6단계 ⑮: 카메라 인터페이스(hal-dcmi) — rust:interp/abi.rs, rust:interp/haldcmi.rs, rust:interp/haldma.rs, rust:interp/mod.rs, hal-dcmi.js 외 2
- `d6ffe70` Rust 이전(62번) 6단계 ⑯: SD 카드(sdcard, hal-storage) — rust:interp/abi.rs, rust:interp/haldma.rs, rust:interp/halrtc.rs, rust:interp/halsd.rs, rust:interp/mod.rs 외 7
- `98fc511` 1.63.72: 문서·버전 — Rust 이전 6단계 ⑮⑯(카메라 인터페이스, SD 카드) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.73 (2026-12-16)

- `85d55e7` Rust 이전(62번) 6단계 ⑰: HAL 본체 첫 부분(GPIO, 클록, ADC, 표준 함수) — rust:interp/abi.rs, rust:interp/halcore.rs, rust:interp/mod.rs, hal-dma.js, hal.js 외 2
- `a01ed98` Rust 이전(62번) 6단계 ⑱: HAL의 UART, I2C, SPI(기다리는·인터럽트·DMA 전송, 슬레이브) — rust:interp/abi.rs, rust:interp/halbus.rs, rust:interp/haldma.rs, rust:interp/mod.rs, hal-dma.js 외 3
- `c0aa059` 1.63.73: 문서·버전 — Rust 이전 6단계 ⑰⑱(HAL 본체의 GPIO·클록·ADC, UART·I2C·SPI) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.74 (2026-12-16)

- `535100a` Rust 이전(62번) 6단계 ⑲: HAL의 인터럽트 대기열, NVIC 함수, 초기화 검사, 표준 입출력 훅, PWM DMA — rust:halnvic.rs, rust:interp/abi.rs, rust:interp/exec.rs, rust:interp/halbus.rs, rust:interp/halcan.rs 외 27
- `0d156d9` 1.63.74: 문서·버전 — Rust 이전 6단계 ⑲(HAL의 인터럽트 대기열과 초기화, STM32 HAL 어댑터의 끝) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.75 (2026-12-16)

- `e34827f` Rust 이전 6단계 ⑳: FSP 대리 헤더와 프로젝트 컴파일을 Rust로 이전 — .gitattributes, rust:chal.rs, rust:data/fsp/can.h, rust:data/fsp/flash.h, rust:data/fsp/lpm.h 외 14
- `cc73d31` 1.63.75: 문서·버전 — Rust 이전 6단계 ⑳(FSP 대리 헤더와 프로젝트 컴파일) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.76 (2026-12-16)

- `5149ab0` 데이터 플래시: 기다릴 수 없는 콜백에서 부른 R_FLASH_HP 호출이 앱을 멈추던 오류 수정 — rust:emu/ra6e1, emu/ra6e1, fsp-flash.js, tests/unit
- `e15d9a5` Rust 이전 6단계 ㉑: FSP의 데이터 플래시와 CAN 드라이버를 Rust로 이전 — rust:interp/abi.rs, rust:interp/fsp/can.rs, rust:interp/fsp/flash.rs, rust:interp/fsp/mod.rs, rust:interp/mod.rs 외 5
- `390e493` FSP 내장 해석기: 구조체가 아닌 주소를 넘겼을 때의 안내에 "null"이 나오던 문구 수정 — fsp-interp.js
- `69c107c` Rust 이전 6단계 ㉒: FSP의 USB(PCDC) 드라이버를 Rust로 이전 — rust:interp/fsp/mod.rs, rust:interp/fsp/usb.rs, fsp-interp.js, fsp-usb.js, tests/fixtures 외 1
- `d515c4b` 시험: CAN 수신 마스크의 위쪽 비트를 보는 FSP 실행 기록 추가 — tests/fixtures, tests/interp
- `8ac31f6` FSP 전송: 변수 하나를 지나간 DTC 전송이 거절되지 않던 오류 수정, 나머지 드라이버의 실행 기록 추가 — fsp-transfer.js, runtime.js, tests/fixtures, tests/interp
- `81eb6c0` 1.63.76: 문서·버전 — Rust 이전 6단계 ㉑㉒(FSP의 데이터 플래시·CAN·USB 드라이버) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.77 (2026-12-16)

- `bc33633` Rust 이전 6단계 ㉓: FSP 어댑터의 나머지(핀·ICU·UART·타이머·ADC·IIC·SPI·RTC·워치독·저전력·전송)를 Rust로 이전 — rust:interp/abi.rs, rust:interp/exec.rs, rust:interp/fsp/adc.rs, rust:interp/fsp/can.rs, rust:interp/fsp/flash.rs 외 20
- `f47a139` Rust 이전 6단계 ㉔: c-types.js 삭제(C 형 변환의 계산을 Rust 하나로 정리) — rust:cparse.rs, rust:lib.rs, runtime.js, tests/unit
- `08fdb46` FSP 기록 시험 보강: 배선이 연결되지 않던 프로그램 수정, 프로그램 19개 추가 — tests/fixtures, tests/interp
- `fb6f1ee` 1.63.77: 문서·버전 — Rust 이전 6단계 ㉓㉔(FSP 어댑터의 나머지와 c-types, 6단계 완료) — update-log-data.js

## 1.63.78 (2026-12-24 ~ 2026-12-28)

- `60f116c` Rust 이전(62번) 7단계 ①: 신호 기록기·파형 인코더·디코더·잡음(signals)을 Rust로 — rust:lib.rs, rust:wave.rs, signals.js, tests/fixtures, tests/interp
- `3c2dd98` Rust 이전(62번) 7단계 ②: I2C·SPI 부품 모델(device-buses, catalog-buses, lcd, ds3231)을 Rust로 — rust:devices.rs, rust:lib.rs, rust:wave.rs, catalog-buses.js, device-buses.js 외 7
- `e7d1ff2` Rust 이전(62번) 7단계 ③: 시간을 두고 회로를 보는 부품(초음파·부저·모터·인코더·표시기·단선 센서)과 버튼 튐을 Rust로 — rust:lib.rs, rust:observers.rs, button-bounce.js, catalog-motion.js, catalog-singlewire.js 외 6
- `d7c7c33` 1.63.78: 문서·버전 — Rust 이전 7단계 ①~③(신호 기록기와 부품 모델) — scripts/build-codemap.mjs, update-log-data.js
- 문서만 바꾼 커밋 4개: `02d86da` `52cb41a` `51a30f6` `103589d`

## 1.63.79 (2026-12-28)

- `3d047c0` Rust 이전(62번) 7단계 ④: 파형·변수 그래프 기록기와 디버그 도구의 값 읽기를 Rust로 — rust:interp/abi.rs, rust:interp/inspect.rs, rust:interp/mod.rs, rust:interp/tree.rs, rust:jsmath.rs 외 12
- `330670c` Rust 이전(62번) 7단계 ⑤: UART·I2C·SPI 선과 256바이트 메모리(buses)를 Rust로 — rust:bus.rs, rust:devices.rs, rust:interp/halbus.rs, rust:lib.rs, rust:wave.rs 외 9
- `e9730e9` Rust 이전(62번) 7단계 ⑥: 무선 모듈·CAN 줄·예전 CAN/I2S 예제의 HAL을 Rust로 — rust:air.rs, rust:air/internet.rs, rust:canline.rs, rust:catalog.rs, rust:interp/abi.rs 외 14
- `e06929a` 1.63.79: 문서·버전 — Rust 이전 7단계 ④~⑥(기록기·버스·무선 모듈) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.80 (2026-12-28)

- `c318ff2` Rust 이전(62번) 7단계 ⑦-1: 부품 카탈로그의 시뮬레이터 모델과 ELF 디버거를 Rust로 — rust:catmodel.rs, rust:cedit.rs, rust:emu, rust:lib.rs, catalog-model.js 외 6
- `5f9d34b` Rust 이전(62번) 7단계 ⑦-2: 내장 해석기의 보드 함수·예약 이벤트·핀 인터럽트를 Rust로 — rust:interp/abi.rs, rust:interp/board.rs, rust:interp/fsp/adc.rs, rust:interp/fsp/lpm.rs, rust:interp/fsp/ports.rs 외 15
- `e63544b` Rust 이전(62번) 7단계 ⑦-3: 보드 여러 개의 이름·교환, HAL 상수, 세션의 계산을 Rust로 — rust:data/hal_constants.json, rust:devboards.rs, rust:lib.rs, rust:stmboards.rs, catalog-peripherals.js 외 12
- `8a1c6ba` 1.63.80: 문서·버전 — Rust 이전 7단계 ⑦(부품 모델·보드·세션), 7단계 완료 — scripts/build-codemap.mjs, update-log-data.js

## 1.63.81 (2026-12-28)

- `a7273f1` Rust 이전(62번) 8단계 ①: 예제 회로의 빵판 배치와 전선 경로를 Rust로 — rust:ends.rs, rust:layout/arrange.rs, rust:layout/mod.rs, rust:layout/plan.rs, rust:layout/wires.rs 외 8
- `20bbaed` Rust 이전(62번) 8단계 ②·③: 예제의 회로·코드·F103 이식을 Rust와 자료 파일로 — rust:data/examples/advanced.json, rust:data/examples/basic.json, rust:data/examples/boards.json, rust:data/examples/core.json, rust:data/examples/device.json 외 35
- `bec5da9` 1.63.81: 문서·버전 — Rust 이전 8단계 ①~③(예제 배치·예제·F103 이식) — scripts/build-codemap.mjs, update-log-data.js

## 1.63.82 (2026-12-28)

- `4907d6e` 패키지 확인 목록에서 지운 예제 파일을 뺌 — scripts/prepare-artifact.cjs
- `0e8c9d4` Rust 이전(62번) 8단계 ④: Docs 도구와 RA Developer Assistance를 Rust로 — rust:data/docs/api-help.json, rust:data/docs/register-helpers.c, rust:docs/apply.rs, rust:docs/circuit.rs, rust:docs/legacy.rs 외 20
- `3202984` Rust 이전(62번) 8단계 ⑤: 회로 진단과 카메라의 화면·센서 바이트를 Rust로 — rust:camera.rs, rust:cdiag.rs, rust:lib.rs, rust:parts.rs, rust:tolerance.rs 외 4
- `c572726` 1.63.82: 문서·버전 — Rust 이전 8단계 ④·⑤(Docs 도구·RA Assistance·회로 진단·카메라) — scripts/build-codemap.mjs, update-log-data.js

## 1.64.0 (2026-12-28)

- `cda56d3` Tauri 전환(59번) ①: 데스크톱 로직을 Rust로(rust/stm-desktop) — .gitattributes, .gitignore, rust:buildenv.rs, rust/stm-desktop/Cargo.lock, rust/stm-desktop/Cargo.toml 외 44
- `58f1d48` clangd를 켠 직후 HAL·FSP 이름이 자동 완성에 나오지 않던 문제 수정 — rust/stm-desktop/src/clangd.rs
- `29782e3` Tauri 전환(59번) ②: 앱의 창을 Tauri(WebView2)로(rust/app) — index.html, rust/app/Cargo.lock, rust/app/Cargo.toml, rust/app/build.rs, rust/app/gen/schemas/acl-manifests.json 외 10
- `80ada00` Tauri 전환(59번) ③: Electron을 빼고 빌드·패키지·CI를 Tauri로 — .github/actions/arm-toolchain/action.yml, .github/workflows/build-windows.yml, PRODUCT.md, README.md, THIRD_PARTY_NOTICES.md 외 26
- `7e704be` 1.64.0: 문서·버전 — 앱 틀을 Electron에서 Tauri로(59번), Rust 이전 9단계 — scripts/build-codemap.mjs, update-log-data.js

## 1.65.0 (2026-12-28 ~ 2026-12-29)

- `ed9c7b2` 모듈화(60번): 작업대 셸(shell.js)을 역할별 파일로 — clock-ui.js, shell.js, shell/activity-bar.js, shell/commands.js, shell/dock.js 외 8
- `a2169ee` 모듈화(60번): 코드 화면(ide-ui.js)을 역할별 파일로 — app.js, ide-ui.js, ide/assistance.js, ide/chrome.js, ide/debug-view.js 외 6
- `95923bb` 모듈화(60번): 실제 보드 화면(native-ide-ui.js)을 역할별 파일로 — native-ide-ui.js, native/boards.js, native/chrome.js, native/debug-view.js, native/file-names.js 외 3
- `18090e5` 모듈화(60번): 코드 편집기(code-editor.js)를 역할별 파일로 — code-editor.js, code-editor/completion.js, code-editor/files.js, code-editor/language-service.js
- `25d5ff7` 모듈화(60번): 핀 설정 화면 둘을 역할별 파일로 — pinout-ui.js, pinout/fields.js, pinout/nvic-dma.js, pinout/peripheral-cards.js, pinout/pin-settings.js 외 7
- `3009256` 모듈화(60번): 펌웨어 세션(firmware-session.js)을 역할별 파일로 — firmware-session.js, firmware/bus-adapters.js, firmware/circuit-side.js, firmware/debugging.js, firmware/environment.js 외 1
- `60c8055` 모듈화(60번): 시작 파일(app.js)이 갖던 공용 객체를 app-ui.js로 — app-canvas.js, app-circuit.js, app-core.js, app-editor.js, app-examples.js 외 11
- `9952352` 모듈화(60번): 자바스크립트 값 처리 함수를 jsval.rs 하나로 — rust:air.rs, rust:air/internet.rs, rust:buildenv.rs, rust:camera.rs, rust:canconfig.rs 외 73
- `3c4c6cd` 모듈화(60번): 큰 Rust 파일 아홉 개를 역할별 모듈로 — rust:air.rs, rust:air/bluetooth.rs, rust:air/commands.rs, rust:air/exports.rs, rust:air/hub.rs 외 52
- `44c767c` 보드 사이 통신 시험이 PC가 바쁠 때 실패하던 것 수정 — tests/toolchain
- `fab3a2d` 1.65.0: 문서·버전 — 코드 모듈화(60번) — scripts/build-codemap.mjs, update-log-data.js

## 1.66.0 (2026-12-29)

- `5a9aab3` 최적화(61번) ①: 앱이 켜질 때 Rust 모듈을 푸는 시간 408 → 9 ms — rust-core.js
- `8a83fae` 최적화(61번) ②: 회로 풀이 — 같은 상태는 다시 보내지도 풀지도 않게 — rust:circuit/kept.rs, rust:circuit/solve.rs, engine.js
- `ed87c3a` 최적화(61번) ③: 예제 목록을 한 번에 만들어 앱 시작을 0.6초쯤 줄임 — rust:docs/apply.rs, rust:docs/circuit.rs, rust:ends.rs, rust:examples/mod.rs, rust:examples/port.rs 외 8
- `aa81bd4` 최적화(61번) ④: 펌웨어 빌드에서 바뀌지 않은 SDK 소스는 다시 컴파일하지 않음 — rust/stm-desktop/src/lib.rs, rust/stm-desktop/src/native_build.rs, rust/stm-desktop/src/objects.rs, tests/toolchain
- `902886c` 자동 완성 E2E가 PC가 바쁠 때 가끔 실패하던 것 수정(시험만) — tests/e2e
- `4bbb2a3` 1.66.0: 문서·버전 — 기능 최적화(61번) — scripts/build-codemap.mjs, update-log-data.js

## 1.66.1 (2026-12-29 ~ 2026-12-30)

- `a08c844` 직렬 모니터에 로그가 쌓이지 않던 것 수정 — rust:air.rs, rust:air/bluetooth.rs, rust:air/internet.rs, rust:air/outside.rs, rust:stmboards.rs 외 10
- 문서만 바꾼 커밋 1개: `ce65ae6`
