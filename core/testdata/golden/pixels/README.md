# Golden pixel operations

OpenCV results of the pixel operations that run on a captured frame before template matching. Produced by `./gradlew :host:goldenPixels` with the OpenCV the JVM host uses (`org.openpnp:opencv` 4.9.0-0). Running it twice leaves `git status` clean.

Images may only be committed under `core/testdata/synthetic/`, so the input and result images are in `core/testdata/synthetic/pixels/`; this directory holds `pixel_ops.json` and this file.

## Inputs: `synthetic/pixels/input/<case>.png`

RGBA, 8 bits per channel, in the memory order of an Android `RGBA_8888` capture. Seeded noise (xorshift, `GoldenPixels.seedFor`) with template art pasted in some cases. The art is a gray template from `synthetic/templates/`, enlarged with `INTER_LINEAR` by the scale of the case, with per-channel gain and offset (R 0.9x+10, G x, B 0.8x+30; saturating) so the three colour channels differ. No screen capture is used. Alpha is 255, except in `area1_5_2340x1080`, where it is random: gray conversion must ignore it.

Each case is a small analogue of a real screen size: the source has the aspect ratio and the scale factor of the screen, with the target height chosen the way the app does (`HostScreenshotService.takeScreenshot`): `ratio = targetHeight / height`, target size `round(size * ratio)`. `screen` in the JSON names the real size a case stands for. On 4:3 screens (2048x1536, 2732x2048) the app compares by width (`CompareBy.Width(1280)`): the real target is 1280x960 at factors 1.6 and 2.134, so `area1_6_2048x1536` is 128x96 to 80x60 and `area2_134_2732x2048` is 171x128 to 80x60. The other cases compare by height (720). `area3`, `area4` are integer scales the app does not meet with its screens, and `identity` is the same size.

## OpenCV results: `synthetic/pixels/opencv/`

Per case:

- `<case>.gray.png`: `Imgproc.cvtColor(rgba, gray, COLOR_RGBA2GRAY)` at source size. Capture path of `MediaProjectionScreenshotService.takeScreenshot`.
- `<case>.resized_gray.png`: `CvPattern.resize` (`Imgproc.resize(..., 0, 0, INTER_AREA)`) of the gray image to the target size. The order the app uses: convert first, then resize.
- `<case>.resized_bgr.png`: `cvtColor(rgba, bgr, COLOR_RGBA2BGR)` then the same resize. Colour path (`useColor`). Stored as a PNG, which has RGB order on disk.
- `levels.png`: a 256x2 gray image. Row 0 is 0..255, row 1 is 255..0.

## `pixel_ops.json`

- `cases`: per case the source and target size, the ratio, and `matches`: for each pasted template, the search `region` (in target pixels), the box it was `pasted` at, `best` (the first maximum of `TM_CCOEFF_NORMED` of `CvPattern.findMatches` with no threshold, position in target pixels) and `further` (the next matches of the same search with similarity 0.8, as in `golden/scores/README.md`). All of it is computed on the OpenCV gray resized image. Templates are read from `synthetic/templates/` (and `.mask.png` for a masked one).
- `grayTable`: FNV-1a 64 (offset `0xcbf29ce484222325`, prime `0x100000001b3`) of the gray bytes for every one of the 2^24 RGB values, in the order `r << 16 | g << 8 | b`, as a `side` x `side` image (side 4096). `COLOR_RGBA2GRAY`, `COLOR_BGRA2GRAY`, `COLOR_RGB2GRAY` and `COLOR_BGR2GRAY` all gave this hash; alpha was varied. The table itself is not committed. The values equal `(r * 9798 + g * 19235 + b * 3735 + 16384) >> 15`.
- `thresholds`: `CvPattern.threshold(value)` (`Imgproc.threshold(mat, out, value * 255, 255, THRESH_BINARY)`) applied to `levels.png`. `firstWhite` is the smallest gray level that becomes 255 (256 when none does); the generator checks the result is a step. Values whose `value * 255` is outside the range of an Int are not covered: OpenCV's result there differs between platforms (x86 Windows and x86 Linux gave different answers).
- `extremes`: crops of `levels.png` (`CvPattern.crop`, clipped like `Region.clip`) with `CvPattern.isWhite()` (the minimum is at least 200) and `CvPattern.isBlack()` (the maximum is at most 55).

## Real-size resizes and the empty image: `real_size.json`

Produced by the same task (`GoldenRealSize`). No image is committed: the input of each case is seeded noise (`GoldenPixels.noiseRgba` with `Xorshift(seed)`, RGBA, alpha 255, per pixel R, G, B then A, each `nextInt(256)`), so a test regenerates it from `seed`.

- `cases` with `kind` `screen`: the 11 screen sizes of `golden/locations/`, resized to the size the app uses for the whole frame (`screenToImage` of `RealScale` over `FgoGameAreaManager`, rounded: 2622x1206 to 1565x720, 2048x1536 and 2732x2048 to 1280x960, and so on).
- `cases` with `kind` `near_integer`: 4001x2251 to 2000x1125 and 3001x1501 to 1500x750. Not screens of a phone; the scales are close to an integer but not equal to it (4001x2251: x 2.0005, y 2.0009; 3001x1501: x 2.0007, y 2.0013, which is 1.33e-3 off), so OpenCV takes the weighted path (its test is `abs(scale - round(scale)) < DBL_EPSILON`).
- `grayFnv1a64`: FNV-1a 64 of the bytes of `INTER_AREA` resize (`CvPattern.resize`) of `cvtColor(rgba, gray, COLOR_RGBA2GRAY)`. `bgrFnv1a64`: the same for `cvtColor(rgba, bgr, COLOR_RGBA2BGR)`, bytes in B, G, R order.
- `emptyImage`: `CvPattern.isWhite()` and `isBlack()` of an empty `Mat`. `Core.minMaxLoc` of an empty `Mat` returns 0 and 0 and does not throw, so `isWhite` is false (0 is not at least 200) and `isBlack` is true (0 is at most 55).
