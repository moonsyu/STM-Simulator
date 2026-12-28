# 저작권·상표 및 저장소 공개 범위 검토

검토일: 2026-09-06. 대상: STM Simulator 소스, 개발 참고 자료, Windows 배포 구성.

## 현재 공개 방침: Public

2026-09-16 저장소 소유자의 요청에 따라 저장소를 공개합니다. 공개 전환은 참고 사진·핀맵과 보드 외관 표현의 권리 관계가 모두 확인되었다는 의미가 아닙니다. 참고 미디어와 ST 원문 자료의 제외 방침을 유지하며, README에 권리 관련 문제 또는 법적 문제가 확인되면 저장소를 삭제 조치하겠다는 안내와 신고 경로를 추가했습니다.

## 확인한 자료와 조치

| 대상 | 확인 내용 | 이번 업로드 및 EXE 조치 |
|---|---|---|
| 판매 페이지의 보드 사진 | 로컬 출처 기록에 Amazon 이미지 URL이 있으나 재배포 라이선스는 없음 | `assets/` 전체를 Git 및 EXE에서 제외. 원본은 로컬에 보존 |
| 사용자 제공 보드 사진·핀맵 | 제공되었다는 사실만으로 원저작자의 재배포 허락을 확인할 수 없음 | 같은 방식으로 제외 |
| 사진을 참고한 생성 이미지 | 원본 사진·로고와의 권리 관계를 확인하지 못함 | 같은 방식으로 제외 |
| SVG의 장식용 ST 표기 | ST 로고를 연상시키는 이탤릭 ST 글자가 포함되어 있었음 | 일반 기능 표기 DBG/GPIO로 교체. 부품 카드의 ST 표기도 F4로 교체 |
| 과거 앱 스크린샷 | 이전 ST 표기가 남아 있음 | `docs/*.png`를 Git 및 EXE에서 제외. 과거 검증 문서의 경로는 로컬 기록으로만 유지 |
| 보드 명칭·핀 정보 | NUCLEO-F446RE/STM32 제품 식별과 UM1724 핀 기능을 참고한 자체 코드 | 명칭을 제품 식별에만 사용하고 비공식 프로젝트임을 명시. 외관 표현까지 자유롭게 재배포할 수 있다는 보증은 하지 않음 |
| MCU 펌웨어 | 업로드 대상에서 STM32 HAL/CMSIS/ST 펌웨어 원문이나 바이너리 복사본은 발견하지 못함 | 자체 스케치 인터프리터와 회로 모델만 포함 |
| 부품 사진 (1.3.0) | 2026-10-26 Figma AI 이미지 생성(gpt-image)으로 부품 78종의 윗면 사진을 새로 만듦. 실제 사진·판매 페이지 이미지는 입력으로 쓰지 않고 부품 외형을 글로 설명한 프롬프트만 사용 | `src/part-images.js`에 WebP로 포함. 생성 결과에 제조사 로고·상표·인증 마크(ST, Microchip, Adafruit, Waveshare, DFRobot, Seeed/Grove, SONGLE, UL/CQC 등)가 그려진 22종은 로고 없이 다시 생성. 부품 번호(24LC02B, L298N 등)는 제품 식별용으로만 남김 |
| 무선 모듈 사진 (1.10.0) | 2026-11-02 Figma AI 이미지 생성(gpt-image-2.5-flare)으로 HC-05·HC-06·ESP-01의 윗면 사진 3장을 새로 만듦. 실제 사진·판매 페이지 이미지는 입력으로 쓰지 않았고, 프롬프트에서 글자·로고를 뺐다. | 앱에 포함 |
| 앱 아이콘 | 2026-09-22 참고 이미지 없이 내장 image_gen으로 제작한 칩·신호 모양 | desktop/icons의 PNG·ICO만 포함. 제작 프롬프트는 [APP-ICON.md](APP-ICON.md)에 기록 |
| Tauri와 Rust crate | crate마다 라이선스가 있음(MIT·Apache-2.0·BSD·MPL-2.0 등) | 실행 파일에 든 crate의 목록과 라이선스 원문을 빌드가 모아 다운로드의 `RUST-LICENSES.txt`로 첨부. WebView2 런타임은 배포하지 않음 |

## 판단 근거

- [ST 웹사이트 이용약관](https://www.st.com/content/st_com/en/about/terms-of-use.html): 웹사이트의 사진·그림·문서 등은 보호되는 자료이며, 별도 허용 조건이나 서면 허락 없이 복제·재배포할 수 있는 포괄적 허락을 제공하지 않습니다. 판매 페이지 사진의 권리자는 별도로 확인해야 합니다.
- [ST 로고·브랜드 자료 이용 조건](https://www.st.com/content/dam/st-crew/media-library/STMicroelectronics%20Media%20Resources.%20Terms%20and%20Conditions%20of%20use.pdf): 언론 목적의 제한된 허용을 설명하며, 일반 앱 배포에 대한 허락으로 해석할 근거는 확인하지 못했습니다. 이 조건이 이 프로젝트에 실제로 적용되는 범위와 별도로, 로고 사용 허락이 있다는 증거도 없습니다.
- [ST 상표 목록](https://www.st.com/content/st_com/en/about/st-trademark-list.html): ST 및 STM32 관련 상표 권리는 ST에 있습니다. 제품 식별과 로고 사용은 구분해서 검토해야 합니다.
- [UM1724 공식 매뉴얼](https://www.st.com/resource/en/user_manual/um1724-stm32-nucleo64-boards-mb1136-stmicroelectronics.pdf): 핀 기능 대조 출처입니다. 매뉴얼 PDF·표 이미지 자체는 저장소에 복제하지 않았습니다.
- Tauri·Rust crate와 빌드 도구의 고지는 [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md)에 정리했습니다. 제3자 라이선스를 이 프로젝트 전체에 적용하지 않습니다.

## 남은 권리 확인

원본 사진·핀맵과 보드 외관 표현의 권리 관계에 대한 확인은 남아 있습니다. 문제가 확인되면 README에 명시한 삭제 방침에 따라 대응합니다. 제외된 자료는 허락 확인 없이 재추가하지 않습니다. 소스 공개·재배포 라이선스는 소유자가 별도로 결정해야 하며 이번 작업에서 임의의 오픈소스 라이선스를 부여하지 않았습니다.

STM Simulator는 STMicroelectronics의 공식 제품이 아니며, ST의 후원·승인·제휴를 주장하지 않습니다. STM32, NUCLEO 및 ST 관련 상표는 각 권리자의 자산입니다.
