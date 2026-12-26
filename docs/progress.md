# 개발 진행 상황

기준은 [PR #72 반영 시점](https://github.com/puruuun/FGA-apple/commit/c7a8c584d013f597e1027fee85b2f64228f9c576)입니다. 변경을 이어갈 때는 최신 코드와 PR을 다시 확인합니다. 단계별 완료 조건은 [설계 4절](design/0001-rust-core.md)에 있습니다.

첫 목표는 iPhone과 ESP32로 본가 FGA의 스크립트 반복 주회를 실행하는 것입니다. 서버 전용 편의 기능, 티포트·스톰 포드 사용은 보류합니다. 현재 Rust의 [회복 설정 검사](../core/scripts/src/modules/unsupported_settings.rs)는 회복을 끄거나 동사과만 지정하는 경우를 지원합니다.

| 단계 | 저장소에서 확인할 수 있는 내용 | 남은 확인 |
| --- | --- | --- |
| M0 | [호스트 녹화 형식](recording.md), [비교 데이터](../core/testdata/golden/README.md), CI | 실계정 녹화 자료는 저장소 밖에 보존 |
| M1–M3 | [이미지 처리](../core/vision/src), [자동화 API](../core/automata/src), [설정과 전투 모델](../core/scripts/src) | 이식 범위와 성능 기준을 구분해 검증 |
| M4 | [AutoBattle](../core/scripts/src/entrypoints/auto_battle.rs), 서포트·전투·결과·반복 처리, [합성 화면 비교](../core/testdata/traces/README.md) | [Rust CLI](../core/cli/src/main.rs)는 버전만 출력. 녹화 재생과 PC 실행기 통합, Kotlin 동작 대조가 남음 |
| M5 | [Swift 검증 앱](../ios/FGAProbe) | Rust 연동, 설정 UI, 알림과 프레임 감시 |
| M6 | [이전 실험 기록](../README.md) | 통합 앱의 장시간 실행과 중단 복구 검증 |

## 인계 시점에 열린 작업

- [PR #73](https://github.com/puruuun/FGA-apple/pull/73)과 [#70](https://github.com/puruuun/FGA-apple/issues/70)은 두 추가 해상도에서 합성 화면 비교 범위를 확장합니다. 제출된 커밋과 미제출 후속 작업을 구분합니다.
- [#51](https://github.com/puruuun/FGA-apple/issues/51), [#60](https://github.com/puruuun/FGA-apple/issues/60), [#62](https://github.com/puruuun/FGA-apple/issues/62)는 후속 PR에서 해결된 항목을 확인해 남은 검증 범위를 정합니다.

작업을 시작할 때 [공통 규칙](../AGENTS.md), [개발 절차](agents/development.md), [검증 기준](agents/testing.md)을 확인합니다.
