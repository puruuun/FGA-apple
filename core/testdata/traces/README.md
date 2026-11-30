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

## Pixel harness (`harness/`, M4b-2)

The battle modules run on real pixels on both sides: the Kotlin original on OpenCV (`host/`'s `CvPattern`), the Rust port on `core/vision` (`VisionPattern`). Each scenario is a recipe (`harness/<name>.recipe`), the trace Kotlin produced (`harness/<name>.txt`), the hash of every composed frame (`harness/<name>.frames`) and, for scenarios that search the battle menu, Kotlin's best battle-menu candidates per frame (`harness/<name>.candidates`). `core/scripts/tests/harness_traces.rs` composes the same frames, checks their hashes, runs the same steps and compares the traces.

### How the Kotlin side was run

A throwaway source set under `host/src/main/kotlin/.../m4b/` (removed before commit), run with `JavaExec` from a Gradle init script that also moved every build directory out of the repository; working directory the repository root, arguments `core/testdata/traces/harness core/testdata/synthetic/harness`.

- **Virtual clock.** The launcher starts a child-first `URLClassLoader` over the same class path (parent: the platform class loader). For `kotlin.time.MonotonicTimeSource` it reads the stdlib class file, replaces the one constant-pool `Utf8` entry `java/lang/System` by the name of a class with a static `nanoTime()` returning a counter, and defines the patched class; everything else loads unchanged. `RealImageMatcher`'s `TimeSource.Monotonic` therefore reads the counter. Before writing anything the run checks that a time mark advances by exactly one second when the counter does.
- **Do not reuse `GoldenHostModule` or `HostComponent`.** `GoldenHostModule` (and `LiveServicesModule`) bind `BoardGestures`, which with the default `HostConfig(dryRun = false)` opens the serial port (`COM3`) wired to the phone on the first tap. The harness binds its own recording gestures instead; check that no binding of `BoardGestures`, `HostScreenshotService` or `ConsoleMessages` is reachable.
- **Wiring.** A Dagger component with the host's `ScriptsModule` and `PreferencesModule` and two modules of its own: the real `ExitManager`, `RealSwiper`, `RealHighlighter`, `RealClicker`, `RealScale`, `RealTransformer`, `RealImageMatcher`, `StandardAutomataApi`, the host's `HostPlatform`, `HostImageLoader` and `UnsupportedOcr`, and four harness classes: screenshots, gestures, messages and a waiter. `IPreferences` is `HostPreferences(JsonObject(mapOf("global" to <the recipe's pref lines as JSON numbers>)))`; with no `pref` line that is `HostPreferences.empty()` (server Kr, debug off, minimum similarity 0.8, wait multiplier 1.0); `HostConfig` has a 1280x720 screen. The modules are the real `AutoChooseTarget`, `CardSwapIcon` and `MasterLocations`, built by Dagger. No board, serial port or frame source is involved: the gestures class only records.
- **Waiter.** It does what `RealWaiter` and `ExitManager.wait` do: multiply by the wait multiplier, `checkExitRequested`, round with kotlinx's own `toDelayMillis` (by reflection: the static method of `kotlinx.coroutines.DelayKt` whose name starts with `toDelayMillis`, which is `toDelayMillis-LRDsOJo`, called with one `long`, the raw value of the scaled `Duration` obtained from `Duration::class.java.getMethod("unbox-impl")`), and instead of `delay` record `sleep <ns>` and advance the counter. A zero delay records nothing.
- **Costs.** A screenshot advances the clock by 40 ms after it is recorded, a tap by 120 ms.
- **Templates.** For every image the scenarios use, the `Pattern` that `HostImageLoader` returned for Kr is written as an 8-bit gray PNG under `core/testdata/synthetic/harness/<dir>/<file>`, where `<dir>` is `Kr` when `fga/app/src/main/assets/Kr/<file>` exists and `En` otherwise (the loader's fallback). A masked template (`card_swap.png`) also gets `<file>.mask.png` with the mask the loader built (255 where alpha > 0); the Kotlin side reads that mask from the private field `mask` of `CvPattern` by reflection (`CvPattern::class.java.getDeclaredField("mask")`, made accessible), and its `paste` uses `template.copyTo(target, mask)` when the mask is not null. These files are the pixels OpenCV decoded, so both sides start from the same bytes; the Rust side loads them through `scripts::image_loader::ImageLoader` with the same fallback rule.

### Recipe

One directive per line:

- `screen 1280 720`, `server Kr`;
- `pref <key> <int>`: a global preference with the original's key (`wait_multiplier 137` is a multiplier of 1.37);
- `frame <name> <gray>` starts a frame filled with `<gray>`; the first frame is shown at start;
- `fill <x> <y> <w> <h> <gray>`;
- `noise <x> <y> <w> <h> <lo> <hi> <seed>`: row by row, left to right, each pixel `lo + nextInt(hi - lo + 1)` of the xorshift generator of `host/.../golden/Xorshift.kt` (seed 0 replaced by `0x2545F4914F6CDD1D`; `nextLong` shifts 12, 25, 27 and multiplies by 2685821657736338717; `nextInt(b) = (nextLong() ushr 33) % b`);
- `paste <x> <y> <Images entry>`: copies the loaded template with its top-left at image pixel (x, y), only where its mask is non-zero when it has one;
- `show <frame> after click <n>` and `show <frame> at <ms>`: rules in file order; at each screenshot the shown frame is the one of the last rule whose condition holds (`n` taps made so far, or virtual time at least `ms`), else the first frame;
- `step <name> <args>`: what the scenario calls, in order. `choose` (`AutoChooseTarget.choose`, then the chosen target's code or `-`), `swapPresent <face>`, `swapScore <face>` (`CardSwapIcon`), `locateMaster <A|B|C>`, `stageCountRegion`, `masterSkillOpenClick` (`MasterLocations`, whose first use searches the battle menu).

Coordinates in the recipes are image pixels. They were computed on the Kotlin side from the real location tables (`Transformer.toImage` of `dangerRegion`, `swapIconRegion` and `battleMenuSearchRegion`, the template centred in it, sometimes moved or partly covered) and written out, so the Rust side does not recompute placements.

`<name>.frames` lists each frame with the 64-bit FNV-1a hash (offset `cbf29ce484222325`, prime `100000001b3`) of its 1280x720 gray bytes, row-major.

### Trace

- `<virtual ns> screenshot <frame>`, `<virtual ns> click x,y x<times>` (screen coordinates), `<virtual ns> sleep <ns>`;
- `<virtual ns> log <name>` and `<virtual ns> notify <name>`, where `<name>` is the Kotlin class's `simpleName` (`log DefaultMasterOffset`); the Rust side writes the variant name;
- `= <step> <value>` after each step: `choose` gives the target's `autoSkillCode` or `-`, `swapPresent` `true`/`false`, `swapScore` Kotlin's `Double.toString()` (for example `1.0000001192092896`, `0.0`; Rust writes `{:?}`, so the two are compared as numbers), locations `x,y`, regions `x,y,w,h` in script coordinates;
- the last line is `= end`, or `= error <simpleName of the exception>` when a step threw (Rust writes the error's message; no committed trace ends in an error).

The Rust test requires every line to be equal, with two exceptions. `= swapScore` lines may differ by at most 0.01 (design doc 3.4). A found/not-found decision never has a tolerance.

### Near-ties

Two candidates of one search can score within about 1e-6 of each other, and the order they come out in then depends on OpenCV's 32-bit arithmetic against the exact value in Rust; the two sides may pick different positions. The harness does not hide this. For every scenario with a `.candidates` file, the Rust side computes its own candidates on the same frames: the frame cropped to `battleMenuSearchRegion` in image coordinates, `findMatches(BattleMenu, 0.5)`, the first three, positions relative to the crop. Kotlin's file has one line per frame: `<frame> x,y@score ...` in the order `findMatches` returned them.

When a line differs, the frame of the last screenshot before it is looked up. The line is reported as `tie`, with the first two candidates and scores of each side, instead of failing, only if all of these hold:

- both lines are result lines `= <step> <value>` with the same `<step>` (the step name and its arguments, for example `locateMaster A`);
- the step's value is derived from the battle-menu match: `locateMaster <skill>`, `stageCountRegion` and `masterSkillOpenClick`, the only steps whose value depends on where the button was found;
- the two sides' first candidates are at different positions, and the position one side chose is a candidate of the other side within 1e-5 of that side's best score (so that side's first two candidates are within 1e-5);
- Kotlin's value is exactly the value derived from Kotlin's first candidate, and Rust's value exactly the value derived from Rust's first candidate.

The derivation is the production code itself: the candidate's region (its position in the crop and the template's size) goes through `Transformer::image_to_script` and is moved by the search region's origin, exactly as `RealImageMatcher::find_all` maps a match; that match is handed to a new `MasterLocations` through a fixed `BattleMenuFinder`, and the step is evaluated on it (centre x, y set to 0 as the offset, then the skill location, the stage-count region or the menu click). So a wrong skill, a wrong size, an off-by-one offset, an error line or any change to another line is not excused, on either side. Because Kotlin's value is checked against the Rust derivation, a fault in the Rust derivation itself (an offset of `center().x + 1`, a stage-count width of 34) fails the tie scenarios too.

Every other difference fails. `v_tie_tiny_20_1_f` and `v_tie_tiny_20_2_f` hold two battle menus 20 px apart, the first with its centre pixel raised by 1 or 2. In `_2` Kotlin picks the raised copy (both score 0.9999993443 in float), Rust the untouched one (1.0 against 0.9999993): reported as a tie. In `_1` both pick the same.

### Scenarios

`auto_choose_target`, `auto_choose_target_repeat`: frame changes on taps and time, danger and servant marks, the reverse search order, a target already chosen. `auto_choose_target_flat`: uniform gray and near-flat noise (127-128) around the danger regions, with and without a mark. `card_swap_icon`: icons centred, moved by a few pixels and moved half out of the region. `card_swap_icon_flat`: icons on uniform gray, near-flat noise (199-200, 199-201) without and with an icon. `partly_covered_targets`: a danger mark and three swap icons with the top-left 1/9 of the mark and 1/16, 1/9 and 1/4 of the icons painted over. `battle_menu_found`, `battle_menu_shifted`, `battle_menu_partly_covered`, `battle_menu_more_covered`, `battle_menu_not_found`, `battle_menu_near_flat`: the battle menu search with the button centred, moved, with 1/18 and with a quarter of its area painted white, absent on uniform gray and absent on near-flat noise; the not-found cases log `DefaultMasterOffset` through `IScriptMessages`. `auto_choose_target_wait_137`: wait multiplier 1.37 (the 500 ms wait becomes 685 ms). `battle_menu_two_candidates`: a slightly covered button left and an intact one right; the better one wins, not the first. `battle_menu_below_similarity`: the button with a white band over its left edge, scoring 0.7737, between 0.75 and the default similarity 0.8 (not found); the Kotlin side chose the band as the narrowest one, widening by one pixel from the left edge, whose OpenCV score fell in (0.75, 0.8), trying the gray values 255, 128 and 60 in that order. `v_tie_tiny_20_1_f`, `v_tie_tiny_20_2_f`: see near-ties.

## Line format

`<virtual time in ns> <event>` for what the fake host saw (`screenshot <frame index> color=<isColor>`, `click x,y x<times>`, `swipe`, `scroll`, `sleep <ns>`, `highlight x,y,w,h <colour> <ns>`, `ocr`, `paused`, `resumed`), and `= <label> <value>` for what a scenario returned. The last line is `= end`, `= abort` (a `ScriptAbortException`) or `= error`.

## Rule for hosts: no calls back into the library

The original takes the screenshot first and reads the game area after it, both in `ScreenshotManager.getScaledScreenshot` and in `RealImageMatcher.findAll`'s crop. `game_area_reads.txt` records every `gameArea` read in a run of the real classes, and the Rust port reads in the same order and the same number of times. The order is visible to a host: `FgoGameAreaManager.gameArea` calls the host's `offset()` each time, and a host whose window offset can change (an orientation change on the phone, say) would get a different crop if the read came first. So the port keeps the original's order.

A host must therefore not call back into the library from its own services. Two cases end in `AutomataError::Busy`, and `core/automata/tests/reentry.rs` pins both:

- a `GameAreaManager::game_area` that takes a screenshot through the `ResizedScreenshotProvider` whose frame is being cropped (`Busy("resize target")`). In the original the same call would overwrite the frame being cropped;
- a `game_area` that calls `ScreenshotManager::get_screenshot` while `findAll` crops the previous screenshot (`Busy("previous screenshot")`). In the original that call would release the image being cropped.

A host that returns owned frames from `ScreenshotService` and computes the game area from its own state is not affected.
