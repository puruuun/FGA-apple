package io.github.fga_apple.host.golden

import io.github.fga_apple.host.imaging.OpenCv
import org.opencv.core.Core
import org.opencv.core.Mat
import org.opencv.imgcodecs.Imgcodecs
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class GoldenPixelsTest {
    private companion object {
        const val SCORE_TOLERANCE = 1e-5

        val root: File by lazy {
            generateSequence(File("").absoluteFile) { it.parentFile }
                .first { File(it, "core/testdata/synthetic/templates").isDirectory }
        }
        val templates by lazy { File(root, "core/testdata/synthetic/templates") }

        init {
            OpenCv.load()
        }
    }

    private fun sameJson(a: JsonElement, b: JsonElement, key: String? = null): Boolean = when {
        a is JsonObject && b is JsonObject ->
            a.size == b.size && a.entries.zip(b.entries).all { (x, y) -> x.key == y.key && sameJson(x.value, y.value, x.key) }
        a is JsonArray && b is JsonArray ->
            a.size == b.size && a.indices.all { sameJson(a[it], b[it], key) }
        a is JsonPrimitive && b is JsonPrimitive && key == "score" -> {
            val x = a.takeIf { !it.isString }?.doubleOrNull
            val y = b.takeIf { !it.isString }?.doubleOrNull
            x != null && y != null && kotlin.math.abs(x - y) <= SCORE_TOLERANCE
        }
        else -> a == b
    }

    private fun sameContent(a: File, b: File): Boolean {
        if (a.name == "pixel_ops.json") return sameJson(Json.parseToJsonElement(a.readText()), Json.parseToJsonElement(b.readText()))
        if (a.extension != "png") return a.readBytes().contentEquals(b.readBytes())
        val left = Imgcodecs.imread(a.path, Imgcodecs.IMREAD_UNCHANGED)
        val right = Imgcodecs.imread(b.path, Imgcodecs.IMREAD_UNCHANGED)
        if (left.size() != right.size() || left.type() != right.type()) return false
        val diff = Mat()
        Core.absdiff(left, right, diff)
        val flat = diff.reshape(1)
        return Core.countNonZero(flat) == 0
    }

    @Test
    fun opencvGrayIsTheFifteenBitFixedPointSumInEveryLayout() {
        val tables = GoldenPixels.grayTable()
        assertEquals(setOf("RGBA2GRAY", "BGRA2GRAY", "RGB2GRAY", "BGR2GRAY"), tables.keys)
        val expected = ByteArray(GoldenPixels.TABLE_SIDE * GoldenPixels.TABLE_SIDE) { i ->
            val r = i shr 16 and 255
            val g = i shr 8 and 255
            val b = i and 255
            ((r * 9798 + g * 19235 + b * 3735 + 16384) shr 15).toByte()
        }
        tables.forEach { (name, gray) -> assertContentEquals(expected, gray, name) }
    }

    @Test
    fun theFourteenBitWeightsDisagreeWithOpencv() {
        val tables = GoldenPixels.grayTable()
        val gray = tables.getValue("RGBA2GRAY")
        var differing = 0
        for (i in gray.indices) {
            val r = i shr 16 and 255
            val g = i shr 8 and 255
            val b = i and 255
            if (((r * 4899 + g * 9617 + b * 1868 + 8192) shr 14).toByte() != gray[i]) differing++
        }
        assertTrue(differing > 0)
    }

    @Test
    fun casesCoverEveryKindOfScale() {
        val scales = GoldenPixels.CASES.map {
            val (width, height) = GoldenPixels.targetSize(it)
            it.width.toDouble() / width to it.height.toDouble() / height
        }
        assertTrue(scales.any { (x, y) -> x == 2.0 && y == 2.0 })
        assertTrue(scales.any { (x, y) -> x == 3.0 && y == 3.0 })
        assertTrue(scales.any { (x, y) -> x == 4.0 && y == 4.0 })
        assertTrue(scales.any { (x, y) -> x == 1.0 && y == 1.0 })
        assertTrue(scales.count { (x, y) -> x != Math.rint(x) && y != Math.rint(y) } >= 7)
        assertEquals(GoldenPixels.CASES.size, GoldenPixels.CASES.map { it.name }.toSet().size)
    }

    @Test
    fun fourToThreeCasesHaveTheScaleOfTheWidthTarget() {
        for ((name, screenWidth) in listOf("2048x1536" to 2048, "2732x2048" to 2732)) {
            val case = GoldenPixels.CASES.single { it.name.endsWith(name) }
            val (width, height) = GoldenPixels.targetSize(case)
            val expected = screenWidth / 1280.0
            assertEquals(expected, case.width.toDouble() / width, 0.01, name)
            assertEquals(expected, case.height.toDouble() / height, 0.01, name)
        }
    }

    @Test
    fun realSizeCasesCoverEveryScreenAndTheAppTargets() {
        val temp = Files.createTempDirectory("realsize").toFile()
        try {
            val file = File(temp, "real_size.json")
            GoldenRealSize.write(file)
            val text = file.readText()
            for (name in listOf("screen_2622x1206", "screen_2048x1536", "screen_2732x2048", "near_integer_4001x2251")) {
                assertTrue(name in text, name)
            }
            assertTrue("\"width\": 1565" in text && "\"height\": 720" in text)
            assertTrue("\"height\": 960, \"width\": 1280" in text)
            assertTrue("\"emptyImage\": {\"isBlack\": true, \"isWhite\": false}" in text)
        } finally {
            temp.deleteRecursively()
        }
    }

    @Test
    fun aCaseBuildsTheSameBytesTwice() {
        val index = 6
        val case = GoldenPixels.CASES[index]
        val first = GoldenPixels.build(index, case, templates)
        val second = GoldenPixels.build(index, case, templates)
        assertContentEquals(GoldenPixels.encodeRgba(first.source), GoldenPixels.encodeRgba(second.source))
        assertContentEquals(FrameBuilder.encodePng(first.resizedGray), FrameBuilder.encodePng(second.resizedGray))
        assertContentEquals(FrameBuilder.encodePng(first.resizedBgr), FrameBuilder.encodePng(second.resizedBgr))
        assertEquals(first.matches, second.matches)
        assertTrue(first.matches.isNotEmpty())
    }

    @Test
    fun thresholdsAreStepsOnTheRampAndTheBoundsAreMeasured() {
        val levels = GoldenPixels.levels()
        val steps = GoldenPixels.THRESHOLDS.associateWith { GoldenPixels.firstWhite(levels, it) }
        assertEquals(128, steps.getValue(0.5))
        assertEquals(171, steps.getValue(0.67))
        assertEquals(0, steps.getValue(-0.5))
        assertEquals(256, steps.getValue(1.0))
        assertEquals(256, steps.getValue(1.5))
    }

    @Test
    fun extremesHoldBothAnswers() {
        val answers = GoldenPixels.extremes(GoldenPixels.levels())
        assertTrue(answers.any { it["isWhite"] == true })
        assertTrue(answers.any { it["isWhite"] == false })
        assertTrue(answers.any { it["isBlack"] == true })
        assertTrue(answers.any { it["isBlack"] == false })
    }

    @Test
    fun committedFilesAreWhatTheGeneratorWritesAndStaySmall() {
        val temp = Files.createTempDirectory("pixels").toFile()
        try {
            templates.copyRecursively(File(temp, "core/testdata/synthetic/templates"))
            GoldenPixels.write(temp)
            val relative = listOf("core/testdata/synthetic/pixels", "core/testdata/golden/pixels")
            var total = 0L
            for (path in relative) {
                val fresh = File(temp, path)
                val committed = File(root, path)
                val freshFiles = fresh.walkTopDown().filter { it.isFile }.map { it.relativeTo(fresh).path }.sorted().toList()
                val committedFiles = committed.walkTopDown().filter { it.isFile && it.name != "README.md" }
                    .map { it.relativeTo(committed).path }.sorted().toList()
                assertEquals(freshFiles, committedFiles, path)
                val differing = mutableListOf<String>()
                for (name in freshFiles) {
                    if (!sameContent(File(fresh, name), File(committed, name))) differing += name
                    total += File(committed, name).length()
                }
                assertEquals(emptyList(), differing, path)
            }
            assertTrue(total < 3_000_000, "$total bytes")
        } finally {
            temp.deleteRecursively()
        }
    }
}
