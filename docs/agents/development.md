# 개발 환경과 작업 절차

[공통 규칙](../../AGENTS.md) · [검사 방법](testing.md) · [진행 상황](../progress.md)

## 작업 시작

1. `git status --short --branch`, `git worktree list`, `git remote -v`로 현재 작업과 저장소를 확인합니다. 원격은 `puruuun/FGA-apple`입니다.
2. 기준 브랜치를 확인합니다. 일반 작업은 `git fetch origin main` 후 `origin/main`에서 시작합니다. 기존 PR을 검토할 때는 PR의 정확한 커밋을 사용합니다.
3. 이미 할당된 전용 worktree가 있으면 그곳을 사용합니다. 직접 만들 때는 아래처럼 저장소 밖에 별도 폴더를 둡니다. 예시의 경로와 브랜치를 작업마다 바꿉니다.

```sh
git worktree add --no-track -b task/example ../FGA-apple-example origin/main
cd ../FGA-apple-example
git status --short --branch
git rev-parse HEAD
```

작업 위치, 담당 경로, 완료 조건과 검증할 커밋을 공유합니다. 서로 다른 작업에서 임시 파일이나 빌드 출력 경로를 공유하지 않습니다.

## 도구

| 영역 | 준비 |
| --- | --- |
| Rust | [고정 도구 버전과 타깃](../../core/rust-toolchain.toml), cargo-deny. `core/`에서 실행합니다. |
| Kotlin 호스트 | JDK 21과 저장소의 Gradle wrapper를 사용합니다. Windows에서는 `.\gradlew.bat`을 실행합니다. |
| Python | Windows에서는 `py`, macOS와 Linux에서는 `python3`을 사용합니다. |
| 펌웨어 | PlatformIO의 빌드 명령만 사용합니다. 업로드와 포트 탐색은 개발 검사에서 제외합니다. |
| Swift | macOS와 iOS 27 SDK를 포함한 Xcode가 필요합니다. 서명 없이 빌드합니다. |

## Kotlin 및 Rust 검사 전 확인

`host/`는 Kotlin 원본을 사용하고 일부 Rust 테스트는 원본 템플릿을 읽습니다. [좌표 테스트](../../core/scripts/tests/golden_location_tables.rs)는 템플릿이 없으면 비교를 건너뜁니다. 새 worktree마다 다음을 확인합니다.

- 읽기 전용 의존성을 준비할 때에만 빈 서브모듈을 `git submodule update --init -- fga`로 체크아웃합니다. 기존 내용이 있으면 먼저 상태를 확인하고 변경이 있거나 버전이 다르면 덮어쓰지 않습니다. 문서만 변경할 때는 초기화할 필요가 없습니다.
- `git rev-parse HEAD:fga`와 `git -C fga rev-parse HEAD`가 같고 `git -C fga status --porcelain`이 비어 있는지 확인합니다. `fga/app/src/main/assets/En/battle_menu.png`가 있어야 합니다.
- 불일치하면 영향을 받는 검사를 보류하고 사유를 기록합니다. `fga/`에서 임시 코드 작성, 버전 변경, 초기화 해제, 파일 정리를 하지 않습니다.

## 제출과 정리

1. [영역별 검사](testing.md)를 실행하고 스테이징한 파일을 `git diff --cached --stat`과 `git diff --cached --check`로 확인합니다. 개인 데이터와 임시 파일을 제외합니다.
2. 작업 브랜치만 푸시합니다. PR에 변경 이유, 검증 결과 및 미검증 범위를 기록합니다. 수정할 때마다 새 커밋 기준으로 검증 범위를 다시 평가합니다.
3. 검토가 끝나면 자신의 작업 폴더에서 `git status --short --ignored --untracked-files=all`과 `git log --oneline @{upstream}..HEAD`를 확인합니다. PowerShell에서는 범위를 작은따옴표로 감쌉니다. upstream이 없거나 로컬 자료가 남았으면 보존합니다.
4. 다른 폴더에서 자신의 경로를 다시 확인한 후 `git worktree remove <path>`를 사용합니다. 서브모듈이나 남은 자료로 거절되면 위치와 사유를 보고합니다. 자동 강제 삭제와 일괄 정리를 하지 않습니다.
