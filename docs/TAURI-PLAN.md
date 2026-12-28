# Tauri 전환 (기능 목록 59번, Rust 이전 62번의 9단계)

2026-11-26 사용자 "그럼 일단 타우리로 전환까지 하자". 창을 띄우는 틀을 Electron에서 Tauri(WebView2)로 바꾸고, 데스크톱 쪽 로직(`desktop/*.cjs`)을 Rust로 옮긴다. 화면(`index.html`, `src`)과 사용법은 그대로다.

## 구조

| 자리 | 하는 일 |
|---|---|
| `rust/stm-desktop` | 데스크톱 로직(라이브러리): 빌드, OpenOCD·J-Link·GDB·clangd 실행, 프로젝트 폴더, 도구 설치, 진단, 업데이트. 창을 모른다. 창이 필요한 일(파일 창, 탐색기, 사이트, 시작 화면, 종료)은 `commands.rs`의 `Shell` trait으로 부탁한다 |
| `rust/stm-desktop/src/commands.rs` | 화면이 부르는 요청 이름과 처리. 같은 순서로 처리해야 하는 요청은 도착한 순서대로 줄을 세운다(`line.rs`) |
| `rust/stm-desktop/src/legacy_storage.rs` | Electron 판의 `localStorage`를 한 번 읽어 옮긴다 |
| `rust/stm-desktop/src/bin/stm-desktop-rpc.rs` | 같은 로직을 한 줄 JSON으로 부르는 프로그램. 시험과 스크립트가 `scripts/desktop.cjs`를 거쳐 쓴다. 배포하지 않는다 |
| `rust/app` | 창. `main.rs`(창·크기·닫기·업데이트 뒤 재시작), `win.rs`(파일 창·탐색기·글자 메뉴·WebView2 설정·절전 해제), `assets.rs`(화면 파일), `page.js`(화면이 쓰는 `window.desktop`·`nativeIde`·`appUpdates`·`localDiagnostics`), `test_channels.rs`(시험용 프로필에서만 열리는 요청) |
| `desktop/` | 아이콘, 도구 목록(JSON), 업데이트 도우미(PowerShell). 실행 파일에 들어간다 |

- 화면과의 통신은 Tauri 명령 하나(`desk`)다. 파일 내용처럼 큰 답은 바이트로 보낸다.
- 화면 파일은 `scripts/build-web.mjs`가 `work/web`에 모으고, 빌드가 실행 파일 안에 넣는다. 주소는 `http://tauri.localhost`다.

## 정한 것 (구현 세션, 2026-12-28)

- **버전**: 1.64.0.
- **실행 파일**: `STM-Simulator.exe` 하나. 압축을 풀어 임시 폴더에서 실행하던 포터블 방식 대신 바로 실행된다. 파일 이름과 Release 자산 5개, 업데이트 매니페스트는 그대로다.
- **WebView2**: Windows 11과 업데이트된 Windows 10에는 들어 있다. 없는 PC에서는 앱이 열리지 않고, 런타임을 어디서 받는지 알려 주는 창이 뜬다. 실행 파일에 설치 프로그램을 넣지 않는다.
- **사용자 데이터**: `%APPDATA%\STM32 Circuit Lab` 그대로(최근 프로젝트, 도구 경로, 진단, 업데이트 설정). WebView2의 자료는 그 안의 `WebView2`에 둔다.
- **화면 설정과 자동 저장 회로**: Electron은 `localStorage`를 Chromium 폴더(`Local Storage/leveldb`)에 두었다. 처음 켤 때 그 폴더의 사본을 읽어 새 화면에 넣고, 끝나면 `storage-moved` 표시를 남긴다. 옛 자료는 지우지 않는다.
- **업데이트**: 1.63.82의 업데이트가 받는 것도, 새 앱이 받는 것도 같은 매니페스트와 같은 도우미다.
- **라이선스**: Electron·Chromium 고지 대신 실행 파일에 들어간 Rust crate의 라이선스 원문을 `RUST-LICENSES.txt`로 다운로드 묶음에 넣는다(`scripts/rust-licenses.mjs`).

## 확인한 것

VERIFICATION.md 1.64.0에 적는다. 실물 보드 확인(63번 ⑥)은 사용자가 한다.
