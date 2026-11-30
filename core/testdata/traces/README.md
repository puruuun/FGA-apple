# Expected traces of the automation API

Every file here was written by running the Kotlin original (`fga/libautomata` at the submodule's commit), not typed by hand. `core/automata/tests/` runs the same scenarios against the Rust port and compares line by line.

## How they were produced

Throwaway Kotlin under `host/` (removed before commit) built the real classes by hand, without Dagger: `ExitManager`, `ScreenshotManager`, `RealScale`, `RealTransformer`, `RealHighlighter`, `RealClicker`, `RealSwiper`, `RealImageMatcher`, `ColorManager`, `StandardAutomataApi`, `ResizedScreenshotProvider` and `EntryPoint`. Around them it put a fake host with the same behaviour as `core/automata/tests/common/mod.rs`:

- frames are 1344x720 (the game area 1600x900 at x=40 scaled to 720p); the frame list repeats its last frame; a screenshot costs 40 ms, a tap 120 ms, a swipe 400 ms, a scroll 600 ms, OCR 15 ms unless a scenario says otherwise;
- a fake pattern holds the template hits of a frame; `crop` clips like `Region.clip`, and `findMatches` returns the hits inside the crop by descending score;
- time is virtual. `kotlin.time.MonotonicTimeSource` (what `RealImageMatcher` reads through `TimeSource.Monotonic`) was loaded from a copy of the stdlib class whose `System.nanoTime` reference was redirected to a virtual clock, and the run checked that the redirect was active before writing anything;
- `RealWaiter` was replaced by a waiter that does what `RealWaiter` and `ExitManager.wait` do, except that the final `delay` advances the virtual clock by kotlinx's own rounding (`toDelayMillis`, called by reflection) instead of sleeping;
- a stop at a scheduled time calls the real `ExitManager.exit()`; a stop inside a wait ends the wait at that time and aborts, as the cancelled `delay` does; a pause calls the real `pause()`, and a helper thread calls `resume()` or `exit()` at the scheduled time once the script thread blocks in `checkExitRequested`.

The scenarios added later (`wait_exit_already_requested`, `wait_pause_already_requested`, `wait_vanish_exit_before_start`, `pause_spurious_wake`, `screenshot_fails_in_same_snap`, `screenshot_fails_in_exists_map`) were also run with the real `RealWaiter` and `ExitManager.wait` (and so a real `delay`) instead of the replacement waiter. Each trace was the same, except that `wait_pause_already_requested` has no `sleep` line there because the real delay does not move the virtual clock. A failing screenshot is the fake host throwing from `takeScreenshot`. Kotlin has no spurious wake-up from a pause, so `pause_spurious_wake` is the original's plain pause; the Rust fake returns once from `wait_while_paused` while still paused.

`vision_pattern_ops.txt` is `isWhite`, `isBlack`, `threshold`, `resize` and `resize(target, size)` of `host/`'s `CvPattern`, which makes the same OpenCV calls as `DroidCvPattern`, on generated gray images. Thresholds whose `value * 255` does not fit an `int` are left out: OpenCV's `cvFloor` overflows there, which the x86 JVM turns into `INT_MIN` (all white), while ARM saturates it.

`kotlin_duration.txt` is `Duration.times(Double)` and kotlinx `toDelayMillis`, `ocr_options.txt` is which `TextLineOcrOptions` the original accepts, and `entry_point.txt` and `resized_provider.txt` are the calls those two classes make.

## Battle files (M4b-1)

`images.txt`, `card_selection.txt`, `face_card_grouping.txt`, `battle_state.txt`, `turn_limit_retreat.txt` and `priority_index.txt` were written by a throwaway Kotlin `main` under `host/` (removed before commit) that calls the real `scripts` classes at the submodule's commit, run through a `JavaExec` task registered by a Gradle init script that also moved every build directory out of the repository. `core/scripts/tests/battle_traces.rs` reads them.

- `images.txt`: every `Images` entry with its path and `masked` flag, in declaration order.
- `card_selection.txt`: 600 hands and settings drawn from `java.util.Random(20261130)`. Each case gives the hand (`face:servant:field:type:affinity:stunned`), the card priority, servant priority, per-entry styles and switches, servant card list (entries separated by `|`), the entry, the brave chain mode, rearrange, the NPs in order and the cards before the NP. The `=` lines are what `FaceCardPriority.styleAt`, `useServantPriorityAt`, `sort`, `ApplyBraveChains.pick` (on the sorted hand) and `ShuffleChecker.shouldShuffle` (on the unsorted hand, every mode) returned.
- `face_card_grouping.txt`: 400 inputs to `FaceCardGrouping.group` drawn from `java.util.Random(53)`, with a fixed score table per card and servant. `= calls` is the order in which `group` asked for scores, `= groups` the returned map in its iteration order.
- `turn_limit_retreat.txt`: `TurnLimitRetreat` built with fake `IFgoAutomataApi`, `IPreferences` and `IBattleConfig` (`java.lang.reflect.Proxy`, answering only the server, the switch and the turns) for every server, the switch off and on, and turns -2, 0, 1, 3 and 10: `isSupportedServer`, `isEnabled`, `limitTurns`, and the effective turns 0 to 12 where `shouldRetreat` is true (a fresh instance per turn).
- `priority_index.txt`: one `BattleExecution.Profile` per `CardPrioritySplit` with three card priority entries and per-entry styles, switches, brave chains and rearrange, taken through waves of 3, 2, 4, 1 and 3 turns. The command position comes from `CommandStartGate.position` (Basic) on the real `BattleState` counters; each line is the entry from `priorityIndex`, its style, brave chain and rearrange, and the cards `ApplyBraveChains.pick` returns for the sorted hand with NP 4.
- `battle_state.txt`: one `BattleState` taken through stages, turns, command positions, a chosen target, runs and an abandoned run, printing the counters after each step. Time statistics are left out because they read the real clock.

## Line format

`<virtual time in ns> <event>` for what the fake host saw (`screenshot <frame index> color=<isColor>`, `click x,y x<times>`, `swipe`, `scroll`, `sleep <ns>`, `highlight x,y,w,h <colour> <ns>`, `ocr`, `paused`, `resumed`), and `= <label> <value>` for what a scenario returned. The last line is `= end`, `= abort` (a `ScriptAbortException`) or `= error`.

## Rule for hosts: no calls back into the library

The original takes the screenshot first and reads the game area after it, both in `ScreenshotManager.getScaledScreenshot` and in `RealImageMatcher.findAll`'s crop. `game_area_reads.txt` records every `gameArea` read in a run of the real classes, and the Rust port reads in the same order and the same number of times. The order is visible to a host: `FgoGameAreaManager.gameArea` calls the host's `offset()` each time, and a host whose window offset can change (an orientation change on the phone, say) would get a different crop if the read came first. So the port keeps the original's order.

A host must therefore not call back into the library from its own services. Two cases end in `AutomataError::Busy`, and `core/automata/tests/reentry.rs` pins both:

- a `GameAreaManager::game_area` that takes a screenshot through the `ResizedScreenshotProvider` whose frame is being cropped (`Busy("resize target")`). In the original the same call would overwrite the frame being cropped;
- a `game_area` that calls `ScreenshotManager::get_screenshot` while `findAll` crops the previous screenshot (`Busy("previous screenshot")`). In the original that call would release the image being cropped.

A host that returns owned frames from `ScreenshotService` and computes the game area from its own state is not affected.
