package io.github.fga_apple.host.golden

import io.github.fga_apple.host.imaging.CvPattern
import io.github.fga_apple.host.imaging.OpenCv
import io.github.lib_automata.Region
import io.github.lib_automata.Size
import org.opencv.core.Core
import org.opencv.core.CvType
import org.opencv.core.Mat
import org.opencv.core.Rect
import org.opencv.imgcodecs.Imgcodecs
import org.opencv.imgproc.Imgproc
import java.io.File
import kotlin.math.roundToInt

class PixelCase(
    val name: String,
    val screen: String,
    val width: Int,
    val height: Int,
    val targetHeight: Int,
    val art: Int,
    val randomAlpha: Boolean = false
)

class PixelCaseResult(
    val case: PixelCase,
    val targetWidth: Int,
    val targetHeight: Int,
    val source: Mat,
    val gray: Mat,
    val resizedGray: Mat,
    val resizedBgr: Mat,
    val matches: List<Map<String, Any?>>
)

object GoldenPixels {
    const val SEED_BASE = 0x50495845L
    const val ART_MARGIN = 8
    const val LEVELS = 256
    val THRESHOLDS = listOf(-0.5, 0.0, 0.2, 0.5, 0.6, 0.67, 0.7, 0.99, 1.0, 1.5)
    val ART = listOf(
        "stun_buster.png", "friend.png", "storyskip.png", "card_swap.png",
        "support_extra.png", "quest_item_tea.png", "support_refresh.png", "follow.png", "immobilized.png"
    )

    val CASES = listOf(
        PixelCase("area2_2560x1440", "2560x1440", 320, 180, 90, 3),
        PixelCase("area2_3360x1440", "3360x1440", 420, 180, 90, 0),
        PixelCase("area1_5_1920x1080", "1920x1080", 240, 135, 90, 3),
        PixelCase("area1_5_2400x1080", "2400x1080", 300, 135, 90, 0),
        PixelCase("area1_5_2340x1080", "2340x1080", 286, 132, 88, 0, randomAlpha = true),
        PixelCase("area1_6375_2556x1179", "2556x1179", 213, 131, 80, 3),
        PixelCase("area1_675_2622x1206", "2622x1206", 291, 134, 80, 3),
        PixelCase("area1_79_2796x1290", "2796x1290", 200, 129, 72, 0),
        PixelCase("area1_6_2048x1536", "2048x1536", 128, 96, 60, 0),
        PixelCase("area2_134_2732x2048", "2732x2048", 171, 128, 60, 0),
        PixelCase("area2_22_3840x1600", "3840x1600", 240, 100, 45, 0),
        PixelCase("area3", "3840x2160", 276, 162, 54, 2),
        PixelCase("area4", "5760x2880", 332, 164, 41, 0),
        PixelCase("identity", "1560x720", 160, 90, 90, 3)
    )

    fun seedFor(index: Int): Long = SEED_BASE * 1000003L + index * 7919L + 1L

    fun targetSize(case: PixelCase): Pair<Int, Int> {
        val ratio = case.targetHeight.toDouble() / case.height
        return (case.width * ratio).roundToInt() to (case.height * ratio).roundToInt()
    }

    fun noiseRgba(rng: Xorshift, width: Int, height: Int, randomAlpha: Boolean): Mat {
        val bytes = ByteArray(width * height * 4)
        for (i in 0 until width * height) {
            bytes[i * 4] = rng.nextInt(256).toByte()
            bytes[i * 4 + 1] = rng.nextInt(256).toByte()
            bytes[i * 4 + 2] = rng.nextInt(256).toByte()
            bytes[i * 4 + 3] = if (randomAlpha) rng.nextInt(256).toByte() else 255.toByte()
        }
        val mat = Mat(height, width, CvType.CV_8UC4)
        mat.put(0, 0, bytes)
        return mat
    }

    private fun loadGray(dir: File, name: String): Mat {
        val mat = Imgcodecs.imread(File(dir, name).path, Imgcodecs.IMREAD_GRAYSCALE)
        check(!mat.empty()) { "cannot read $name" }
        return mat
    }

    fun loadTemplate(dir: File, name: String): Template {
        val gray = loadGray(dir, name)
        val maskFile = GoldenScores.maskPath(name)
        val mask = if (File(dir, maskFile).isFile) loadGray(dir, maskFile) else null
        return Template(name, mask != null, gray, mask, CvPattern(gray, ownsMat = false, tag = name, mask = mask))
    }

    private fun artChannel(gray: Mat, gain: Double, offset: Double): Mat =
        Mat().also { gray.convertTo(it, -1, gain, offset) }

    private fun pasteArt(source: Mat, template: Template, x: Int, y: Int, width: Int, height: Int) {
        val enlarged = Mat()
        Imgproc.resize(template.gray, enlarged, org.opencv.core.Size(width.toDouble(), height.toDouble()), 0.0, 0.0, Imgproc.INTER_LINEAR)
        val red = artChannel(enlarged, 0.9, 10.0)
        val blue = artChannel(enlarged, 0.8, 30.0)
        val alpha = Mat(height, width, CvType.CV_8UC1, org.opencv.core.Scalar(255.0))
        val art = Mat()
        Core.merge(listOf(red, enlarged, blue, alpha), art)
        val target = source.submat(Rect(x, y, width, height))
        val mask = template.mask?.let { m ->
            Mat().also { Imgproc.resize(m, it, org.opencv.core.Size(width.toDouble(), height.toDouble()), 0.0, 0.0, Imgproc.INTER_NEAREST) }
        }
        if (mask != null) art.copyTo(target, mask) else art.copyTo(target)
        target.release()
    }

    fun build(index: Int, case: PixelCase, templatesDir: File): PixelCaseResult {
        val rng = Xorshift(seedFor(index))
        val source = noiseRgba(rng, case.width, case.height, case.randomAlpha)
        val (targetWidth, targetHeight) = targetSize(case)
        val scaleX = case.width.toDouble() / targetWidth
        val scaleY = case.height.toDouble() / targetHeight
        val placed = mutableListOf<Triple<Template, Box, Box>>()
        val cell = case.width / maxOf(case.art, 1)
        for (slot in 0 until case.art) {
            val template = loadTemplate(templatesDir, ART[(index + slot) % ART.size])
            val artWidth = (template.width * scaleX).roundToInt()
            val artHeight = (template.height * scaleY).roundToInt()
            val room = 2 * Math.ceil(scaleX).toInt()
            val freeX = cell - artWidth - room
            val freeY = case.height - artHeight - room
            check(freeX > 0 && freeY > 0) { "${case.name}: ${template.name} does not fit" }
            val x = slot * cell + rng.nextInt(freeX + 1)
            val y = rng.nextInt(freeY + 1)
            pasteArt(source, template, x, y, artWidth, artHeight)
            val dstX = (x / scaleX).roundToInt()
            val dstY = (y / scaleY).roundToInt()
            val left = maxOf(0, dstX - ART_MARGIN)
            val top = maxOf(0, dstY - ART_MARGIN)
            val right = minOf(targetWidth, dstX + template.width + ART_MARGIN)
            val bottom = minOf(targetHeight, dstY + template.height + ART_MARGIN)
            placed += Triple(template, Box(left, top, right - left, bottom - top), Box(dstX, dstY, template.width, template.height))
        }

        val gray = Mat()
        Imgproc.cvtColor(source, gray, Imgproc.COLOR_RGBA2GRAY)
        val bgr = Mat()
        Imgproc.cvtColor(source, bgr, Imgproc.COLOR_RGBA2BGR)
        val resizedGray = CvPattern(gray, ownsMat = false).resize(Size(targetWidth, targetHeight)) as CvPattern
        val resizedBgr = CvPattern(bgr, ownsMat = false).resize(Size(targetWidth, targetHeight)) as CvPattern

        val matches = placed.map { (template, region, pasted) ->
            val (best, further) = GoldenScores.hits(resizedGray, template, region)
            mapOf(
                "template" to template.name,
                "masked" to template.masked,
                "region" to boxMap(region),
                "pasted" to boxMap(pasted),
                "best" to hitMap(best),
                "further" to further.map { hitMap(it) }
            )
        }
        return PixelCaseResult(case, targetWidth, targetHeight, source, gray, resizedGray.mat, resizedBgr.mat, matches)
    }

    private fun boxMap(box: Box) = mapOf("x" to box.x, "y" to box.y, "width" to box.width, "height" to box.height)

    private fun hitMap(hit: GoldenScores.Hit) = mapOf("x" to hit.x, "y" to hit.y, "score" to hit.score)

    fun encodeRgba(rgba: Mat): ByteArray {
        val bgra = Mat()
        Imgproc.cvtColor(rgba, bgra, Imgproc.COLOR_RGBA2BGRA)
        return FrameBuilder.encodePng(bgra).also { bgra.release() }
    }

    fun levels(): Mat {
        val bytes = ByteArray(LEVELS * 2)
        for (x in 0 until LEVELS) {
            bytes[x] = x.toByte()
            bytes[LEVELS + x] = (LEVELS - 1 - x).toByte()
        }
        return Mat(2, LEVELS, CvType.CV_8UC1).also { it.put(0, 0, bytes) }
    }

    fun firstWhite(levels: Mat, value: Double): Int {
        val result = (CvPattern(levels, ownsMat = false).threshold(value) as CvPattern).mat
        val top = ByteArray(LEVELS).also { result.get(0, 0, it) }
        val bottom = ByteArray(LEVELS).also { result.get(1, 0, it) }
        val first = top.indexOfFirst { it == 255.toByte() }.let { if (it < 0) LEVELS else it }
        for (x in 0 until LEVELS) {
            val expected = if (x >= first) 255.toByte() else 0
            check(top[x] == expected) { "threshold $value is not a step on the ramp" }
            val mirrored = LEVELS - 1 - x
            check(bottom[x] == (if (mirrored >= first) 255.toByte() else 0)) { "threshold $value is not a step on the mirrored ramp" }
        }
        return first
    }

    fun extremes(levels: Mat): List<Map<String, Any?>> {
        val pattern = CvPattern(levels, ownsMat = false)
        val out = mutableListOf<Map<String, Any?>>()
        for (x in listOf(0, 54, 55, 56, 150, 198, 199, 200, 201, 254, 255)) {
            for (width in listOf(1, 2, 56, 300)) {
                for ((y, height) in listOf(0 to 1, 1 to 1, 0 to 2)) {
                    val crop = pattern.crop(Region(x, y, width, height)) as CvPattern
                    out += mapOf(
                        "x" to x, "y" to y, "width" to width, "height" to height,
                        "isWhite" to crop.isWhite(), "isBlack" to crop.isBlack()
                    )
                }
            }
        }
        return out
    }

    const val TABLE_SIDE = 4096
    private const val FNV_OFFSET = -3750763034362895579L
    private const val FNV_PRIME = 1099511628211L

    fun fnv1a64(bytes: ByteArray): Long {
        var hash = FNV_OFFSET
        for (b in bytes) hash = (hash xor (b.toLong() and 0xff)) * FNV_PRIME
        return hash
    }

    fun grayTable(): Map<String, ByteArray> {
        val total = TABLE_SIDE * TABLE_SIDE
        val variants = listOf(
            Triple("RGBA2GRAY", 4, Imgproc.COLOR_RGBA2GRAY),
            Triple("BGRA2GRAY", 4, Imgproc.COLOR_BGRA2GRAY),
            Triple("RGB2GRAY", 3, Imgproc.COLOR_RGB2GRAY),
            Triple("BGR2GRAY", 3, Imgproc.COLOR_BGR2GRAY)
        )
        val out = linkedMapOf<String, ByteArray>()
        for ((name, channels, code) in variants) {
            val redFirst = name.startsWith("RGB") || name.startsWith("RGBA")
            val bytes = ByteArray(total * channels)
            for (i in 0 until total) {
                val r = (i shr 16 and 255).toByte()
                val g = (i shr 8 and 255).toByte()
                val b = (i and 255).toByte()
                val at = i * channels
                bytes[at] = if (redFirst) r else b
                bytes[at + 1] = g
                bytes[at + 2] = if (redFirst) b else r
                if (channels == 4) bytes[at + 3] = (i % 251).toByte()
            }
            val source = Mat(TABLE_SIDE, TABLE_SIDE, if (channels == 4) CvType.CV_8UC4 else CvType.CV_8UC3)
            source.put(0, 0, bytes)
            val gray = Mat()
            Imgproc.cvtColor(source, gray, code)
            out[name] = ByteArray(total).also { gray.get(0, 0, it) }
            source.release()
            gray.release()
        }
        return out
    }

    fun write(root: File) {
        val inputs = File(root, "core/testdata/synthetic/pixels/input").apply { deleteRecursively(); mkdirs() }
        val opencv = File(root, "core/testdata/synthetic/pixels/opencv").apply { deleteRecursively(); mkdirs() }
        val golden = File(root, "core/testdata/golden/pixels").apply { mkdirs() }
        val templatesDir = File(root, "core/testdata/synthetic/templates")

        val caseJson = CASES.mapIndexed { index, case ->
            val built = build(index, case, templatesDir)
            File(inputs, "${case.name}.png").writeBytes(encodeRgba(built.source))
            File(opencv, "${case.name}.gray.png").writeBytes(FrameBuilder.encodePng(built.gray))
            File(opencv, "${case.name}.resized_gray.png").writeBytes(FrameBuilder.encodePng(built.resizedGray))
            File(opencv, "${case.name}.resized_bgr.png").writeBytes(FrameBuilder.encodePng(built.resizedBgr))
            println("${case.name}: ${case.width}x${case.height} -> ${built.targetWidth}x${built.targetHeight}, ${built.matches.size} matches")
            mapOf(
                "name" to case.name,
                "screen" to case.screen,
                "randomAlpha" to case.randomAlpha,
                "source" to mapOf("width" to case.width, "height" to case.height),
                "target" to mapOf("width" to built.targetWidth, "height" to built.targetHeight),
                "ratio" to case.targetHeight.toDouble() / case.height,
                "matches" to built.matches
            )
        }

        val levels = levels()
        File(opencv, "levels.png").writeBytes(FrameBuilder.encodePng(levels))
        val thresholds = THRESHOLDS.map { mapOf("value" to it, "firstWhite" to firstWhite(levels, it)) }

        val table = grayTable()
        val hashes = table.mapValues { String.format("%016x", fnv1a64(it.value)) }
        check(hashes.values.toSet().size == 1) { "the four gray conversions disagree: $hashes" }

        val document = mapOf(
            "cases" to caseJson,
            "extremes" to extremes(levels),
            "grayTable" to mapOf("fnv1a64" to hashes.values.first(), "side" to TABLE_SIDE),
            "levels" to "opencv/levels.png",
            "thresholds" to thresholds
        )
        File(golden, "pixel_ops.json").writeText(GoldenJson.write(document), Charsets.UTF_8)
        GoldenRealSize.write(File(golden, "real_size.json"))
        println("grayTable ${hashes.values.first()}")
    }
}

fun main() {
    OpenCv.load()
    GoldenPixels.write(File("."))
}
