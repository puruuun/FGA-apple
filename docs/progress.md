# 개발 진행 상황

[PR #77](https://github.com/puruuun/FGA-apple/pull/77)까지의 회귀 검증과 이 브랜치의 PC 실행기 기준입니다. 단계별 완료 조건은 [설계 4절](design/0001-rust-core.md)에 있습니다.

첫 목표는 iPhone과 ESP32로 본가 FGA의 스크립트 반복 주회를 실행하는 것입니다. 서버 전용 편의 기능, 티포트·스톰 포드 사용은 보류합니다. Rust [코어의 회복 설정](../core/scripts/src/modules/unsupported_settings.rs)은 오프라인에서 동사과 시나리오를 검증합니다. PC 실행기의 두 연결 모드는 AP 회복, 마스터 스킬과 오더 체인지가 필요한 설정을 시작 전에 거부합니다. [실행기 제한](pc-runner.md#기기-연결-경계)에 간접 호출 조건과 이유를 정리했습니다.

| 단계 | 저장소에서 확인할 수 있는 내용 | 남은 확인 |
| --- | --- | --- |
| M0 | [호스트 녹화 형식](recording.md), [비교 데이터](../core/testdata/golden/README.md), CI | 실계정 녹화 자료는 저장소 밖에 보존 |
| M1–M3 | [이미지 처리](../core/vision/src), [자동화 API](../core/automata/src), [설정과 전투 모델](../core/scripts/src) | 이식 범위와 성능 기준을 구분해 검증 |
| M4 | [AutoBattle](../core/scripts/src/entrypoints/auto_battle.rs), 서포트·전투·결과·반복 처리, [합성 화면 비교](../core/testdata/traces/README.md), [PC 실행기와 녹화 재생](pc-runner.md) | 실제 Kotlin 녹화와 첫 입력 차이 대조, 감독하에 11-23 두 설정의 기기 검증 |
| M5 | [Swift 검증 앱](../ios/FGAProbe) | Rust 연동, 설정 UI, 알림과 프레임 감시 |
| M6 | [이전 실험 기록](../README.md) | 통합 앱의 장시간 실행과 중단 복구 검증 |

## M4 검증 범위

- [#60](https://github.com/puruuun/FGA-apple/issues/60)의 서포트 선택과 [#70](https://github.com/puruuun/FGA-apple/issues/70)의 추가 해상도 비교를 반영했습니다. [#62](https://github.com/puruuun/FGA-apple/issues/62)의 턴 전 대기는 1280×720, 2622×1206, 2400×1080에서 Kotlin 기준과 비교합니다.
- [#51](https://github.com/puruuun/FGA-apple/issues/51)에서는 쓰기 중 읽기 거부와 해제 후 복구 검사를 반영했습니다. 빈 이미지 중복 처리 정리가 남았고, 확대와 축별로 방향이 다른 크기 변경은 필요한 기능을 이식할 때 원본과 비교합니다.
- [합성 녹화 시험](../core/cli/tests/replay.rs)은 세 해상도에서 JPEG 입력을 재생하고 Kotlin 기준의 탭 순서와 종료 결과를 비교합니다. 프레임 서버와 보드 통신은 가짜 장치로 검사합니다. 실제 기기와 실계정 녹화 결과는 포함하지 않습니다.

작업을 시작할 때 [공통 규칙](../AGENTS.md), [개발 절차](agents/development.md), [검증 기준](agents/testing.md)을 확인합니다.
