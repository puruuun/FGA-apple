# Expected traces of the automation API

Every file here was written by running the Kotlin original (`fga/libautomata` at the submodule's commit), not typed by hand. `core/automata/tests/` runs the same scenarios against the Rust port and compares line by line.

## How they were produced

Throwaway Kotlin under `host/` (removed before commit) built the real classes by hand, without Dagger: `ExitManager`, `ScreenshotManager`, `RealScale`, `RealTransformer`, `RealHighlighter`, `RealClicker`, `RealSwiper`, `RealImageMatcher`, `ColorManager`, `StandardAutomataApi`, `ResizedScreenshotProvider` and `EntryPoint`. Around them it put a fake host with the same behaviour as `core/automata/tests/common/mod.rs`:

- frames are 1344x720 (the game area 1600x900 at x=40 scaled to 720p); the frame list repeats its last frame; a screenshot costs 40 ms, a tap 120 ms, a swipe 400 ms, a scroll 600 ms, OCR 15 ms unless a scenario says otherwise;
- a fake pattern holds the template hits of a frame; `crop` clips like `Region.clip`, and `findMatches` returns the hits inside the crop by descending score;
- time is virtual. `kotlin.time.MonotonicTimeSource` (what `RealImageMatcher` reads through `TimeSource.Monotonic`) was loaded from a copy of the stdlib class whose `System.nanoTime` reference was redirected to a virtual clock, and the run checked that the redirect was active before writing anything;
- `RealWaiter` was replaced by a waiter that does what `RealWaiter` and `ExitManager.wait` do, except that the final `delay` advances the virtual clock by kotlinx's own rounding (`toDelayMillis`, called by reflection) instead of sleeping;
- a stop at a scheduled time calls the real `ExitManager.exit()`; a stop inside a wait ends the wait at that time and aborts, as the cancelled `delay` does; a pause calls the real `pause()`, and a helper thread calls `resume()` or `exit()` at the scheduled time once the script thread blocks in `checkExitRequested`.

`kotlin_duration.txt` is `Duration.times(Double)` and kotlinx `toDelayMillis`, `ocr_options.txt` is which `TextLineOcrOptions` the original accepts, and `entry_point.txt` and `resized_provider.txt` are the calls those two classes make.

## Line format

`<virtual time in ns> <event>` for what the fake host saw (`screenshot <frame index> color=<isColor>`, `click x,y x<times>`, `swipe`, `scroll`, `sleep <ns>`, `highlight x,y,w,h <colour> <ns>`, `ocr`, `paused`, `resumed`), and `= <label> <value>` for what a scenario returned. The last line is `= end`, `= abort` (a `ScriptAbortException`) or `= error`.
