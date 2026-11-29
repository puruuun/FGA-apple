package io.github.fga_apple.host.golden

import io.github.fate_grand_automata.scripts.enums.GameServer
import io.github.fga_apple.host.imaging.CvPattern
import io.github.lib_automata.Size
import org.opencv.core.Mat
import org.opencv.imgproc.Imgproc
import java.io.File
import kotlin.math.roundToInt

object GoldenRealSize {
    private const val SEED_OFFSET = 1000
    private val NEAR_INTEGER = listOf(
        Triple(4001, 2251, 2000 to 1125),
        Triple(3001, 1501, 1500 to 750)
    )

    private fun hash(mat: Mat): String {
        val bytes = ByteArray(mat.total().toInt() * mat.channels())
        mat.get(0, 0, bytes)
        return String.format("%016x", GoldenPixels.fnv1a64(bytes))
    }

    private fun appTarget(width: Int, height: Int): Pair<Int, Int> {
        val component = GoldenLocations.build(GameServer.Kr, width, height, GoldenScene.Blank)
        try {
            val ratio = component.scale().screenToImage ?: 1.0
            return (width * ratio).roundToInt() to (height * ratio).roundToInt()
        } finally {
            component.gestures().close()
            component.screenshots().close()
        }
    }

    private fun case(index: Int, kind: String, width: Int, height: Int, target: Pair<Int, Int>): Map<String, Any?> {
        val seed = GoldenPixels.seedFor(SEED_OFFSET + index)
        val source = GoldenPixels.noiseRgba(Xorshift(seed), width, height, false)
        val gray = Mat()
        Imgproc.cvtColor(source, gray, Imgproc.COLOR_RGBA2GRAY)
        val bgr = Mat()
        Imgproc.cvtColor(source, bgr, Imgproc.COLOR_RGBA2BGR)
        val resizedGray = CvPattern(gray, ownsMat = false).resize(Size(target.first, target.second)) as CvPattern
        val resizedBgr = CvPattern(bgr, ownsMat = false).resize(Size(target.first, target.second)) as CvPattern
        val result = mapOf(
            "name" to "${kind}_${width}x$height",
            "kind" to kind,
            "seed" to seed,
            "source" to mapOf("width" to width, "height" to height),
            "target" to mapOf("width" to target.first, "height" to target.second),
            "grayFnv1a64" to hash(resizedGray.mat),
            "bgrFnv1a64" to hash(resizedBgr.mat)
        )
        for (mat in listOf(source, gray, bgr, resizedGray.mat, resizedBgr.mat)) mat.release()
        println("${result["name"]}: -> ${target.first}x${target.second} gray ${result["grayFnv1a64"]} bgr ${result["bgrFnv1a64"]}")
        return result
    }

    private fun emptyImage(): Map<String, Any?> {
        val pattern = CvPattern(Mat(), ownsMat = false)
        return mapOf("isWhite" to pattern.isWhite(), "isBlack" to pattern.isBlack())
    }

    fun write(file: File) {
        val screens = GoldenLocations.screens.mapIndexed { index, (width, height) ->
            case(index, "screen", width, height, appTarget(width, height))
        }
        val nearInteger = NEAR_INTEGER.mapIndexed { index, (width, height, target) ->
            case(GoldenLocations.screens.size + index, "near_integer", width, height, target)
        }
        val document = mapOf(
            "cases" to screens + nearInteger,
            "emptyImage" to emptyImage()
        )
        file.writeText(GoldenJson.write(document), Charsets.UTF_8)
    }
}
