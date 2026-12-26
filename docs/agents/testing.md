# 검증 기준

[개발 준비](development.md) · [CI 설정](../../.github/workflows/ci.yml)

## 실행 전

보드, 시리얼 포트, 프레임 서버가 연결된 환경을 가정합니다. 테스트에서 실제 연결 객체를 만들기 전에 의존성을 주입합니다. 실패 경로와 변형 시험에서도 같은 조건을 지킵니다. 실제 호스트 실행 명령과 기기를 사용하는 녹화는 검사 대상에서 제외합니다. 모의 객체는 해당 화면과 요청에서 가능한 응답만 반환합니다.

## 변경 범위별 검사

모든 PR에서 저장소 루트의 `git diff --check`와 `py tools/ci/hygiene.py`를 실행합니다. 위생 검사는 Git에 등록된 파일을 읽으므로 새 파일을 스테이징한 뒤 다시 실행합니다. Windows 이외에서는 `py`를 `python3`으로 바꿉니다.

| 변경 범위 | 추가 검사 |
| --- | --- |
| 문서 | 상대 링크, 명령과 실제 경로, 공개하면 안 되는 값 확인 |
| `host/`, Gradle | `./gradlew :host:test --rerun --console=plain` 및 테스트 결과 XML의 건수 확인 |
| `firmware/` | `pio run -d firmware`로 두 환경의 빌드 결과 확인 |
| Python | `py -m compileall -q tools mac-capture` |
| `tools/ci/` | `py -m unittest discover tools/ci/tests` 추가 |
| `core/` | 아래 Rust 검사 전체 |
| `ios/` | 아래 서명 없는 빌드의 실행 여부 확인 |
| CI, 공용 설정 | 영향을 받는 모든 영역과 변경 경로 필터 확인 |

`core/`에서 실행합니다.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --target aarch64-apple-ios -p vision -p automata -p scripts
cargo deny check
```

macOS에서 저장소 루트를 기준으로 실행합니다.

```sh
xcodebuild -project ios/FGAProbe/FGAProbe.xcodeproj -scheme FGAProbe -configuration Debug -destination 'generic/platform=iOS' CODE_SIGNING_ALLOWED=NO build
```

CI의 `gate`에는 현재 `ios`가 포함되지 않습니다. Xcode 27을 찾지 못하면 iOS 작업 안에서 빌드 단계가 생략됩니다. 검토 시 해당 단계가 실제 실행됐는지 확인합니다.

## 새 테스트의 검출력

| 바뀐 동작 | 요구하는 근거 |
| --- | --- |
| 입력 좌표와 순서, 아이템 소비와 상한, 전투 판단과 종료, 이미지 매칭 임계값 | 각 위험 동작을 일부러 깨뜨려 해당 테스트가 실패하고 복원 후 통과하는지 확인 |
| 설정 해석, 오류 및 예외 처리 | 실행 여부, 잘못된 입력, 소비 또는 종료에 영향을 주는 경계에서 변형 시험 수행 |
| 단순 데이터 구조, UI 배치와 문구 | 변경에 맞는 직접 검증. 동작 위험이 있으면 위 기준 적용 |
| 문서만 변경 | 변형 시험 생략 |

변형은 격리된 복사본에서 한 번에 하나씩 수행합니다. 실패가 컴파일 오류 때문에 발생하면 검출 근거로 세지 않습니다. 변형을 되돌리고 원본과 일치하는지 확인한 뒤 다시 실행합니다. 살아남은 변형과 비교하지 못한 경로를 기록합니다.

Kotlin과 대조할 때 입력, 서버, 해상도와 설정을 맞추고 첫 동작 차이를 기록합니다. 기준값을 변경해야 한다면 원본 실행 근거와 변경 이유를 별도로 검토합니다. 실계정 자료는 사용하지 않습니다.

## 결과 보고

커밋, 실행 명령, 통과·실패·무시 건수, 생략한 검사와 사유를 남깁니다. 테스트 실행 로그에서 실제 재실행을 확인합니다. CI에서 이전 커밋의 성공과 현재 커밋의 결과를 구분합니다.
