# 정답 파일 (위치 표의 빈틈)

`locations/`의 정답 파일이 다루지 못하는 것들의 Kotlin 원본 값입니다. 손으로 고치지 않습니다. 값은 FGA-Modified의 클래스를 직접 실행해서 얻었고, 내보낸 코드는 저장소에 두지 않습니다(`host/` 아래에 임시로 만들어 Dagger 구성과 `-XX:-OmitStackTraceInFastThrow`로 실행한 뒤 지웠습니다). 같은 입력으로 두 번 실행해 파일이 한 바이트도 달라지지 않는 것을 확인했습니다. `:host:golden`은 이 파일들을 다시 만들지 않습니다.

- `long_swipe_off.json`: `canLongSwipe = false`로 `Locations` 전체(서버 7 x 화면 11)를 걸은 값과 `true`로 걸은 값을 비교해 달라진 항목만 적었습니다. `paths`가 달라진 경로이고, `files`가 파일마다의 `script`/`screen` 값입니다. 나머지 항목은 `locations/`의 파일과 같습니다.
- `delegation.json`: 서버 7 x 화면 3 x `canLongSwipe` 2가지마다, `IScriptAreaTransforms`를 위임하는 15개 클래스 각각의 `gameServer`, `canLongSwipe`, `isWide`, `edgeInset`, `scriptArea`.
- `master_once.json`: `MasterLocations`가 전투 메뉴 버튼 위치를 인스턴스마다 한 번만 정하는지. 시나리오마다 `finderCalls`(`Images.BattleMenu` 템플릿을 읽은 횟수), `defaultOffsetLogged`(`ScriptLog.DefaultMasterOffset` 기록 수), 다섯 값(`results`)과 같은 다섯 값을 다시 부른 결과(`again`). `foundThenGone`과 `goneThenFound`는 첫 호출 뒤에 화면이 바뀝니다.
- `arguments/`: 인자를 받는 함수의 값과 오류. `static.json`은 서버와 화면에 상관없는 함수, 나머지는 서버 4 x 화면 3(1920x1080, 2622x1206, 2048x1536)마다. 각 항목은 `call`, `args`, 그리고 `value` 또는 `error`(`class`, `message`). 인자는 정상 값과 범위 밖 값, `Int`의 양 끝을 포함합니다.
