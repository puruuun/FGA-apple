package io.github.fga_apple.host

import io.github.fate_grand_automata.scripts.entrypoints.AutoBattle
import io.github.fate_grand_automata.scripts.entrypoints.AutoDetect
import io.github.fate_grand_automata.scripts.IFgoAutomataApi
import io.github.fate_grand_automata.scripts.prefs.IPerServerConfigPrefs
import io.github.fga_apple.host.di.HostConfig
import io.github.fga_apple.host.di.HostGraph
import io.github.fga_apple.host.prefs.HostPreferences
import io.github.fga_apple.host.prefs.PrefsFixtures
import io.github.fga_apple.host.recording.RawFrameSource
import io.github.fga_apple.host.recording.Recorder
import io.github.lib_automata.ExitManager
import io.github.lib_automata.GameAreaManager
import io.github.lib_automata.GestureService
import io.github.lib_automata.Scale
import io.github.lib_automata.ScreenshotManager
import io.github.lib_automata.ScreenshotService
import io.github.lib_automata.Transformer
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.io.File
import java.nio.file.Files
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertSame
import kotlin.test.assertTrue

class BattleLaunchTest {
    private class BoardReached : RuntimeException("battle() reached")

    private class Touched(val events: MutableList<String>) {
        var configLoads = 0
        var frameFetches = 0
        val recorderDirs = mutableListOf<File>()
        val graphs = mutableListOf<Triple<HostPreferences, HostConfig, Recorder?>>()
        val guardArgs = mutableListOf<IPerServerConfigPrefs>()

        val total get() = configLoads + frameFetches + recorderDirs.size + graphs.size

        fun facing(dataDir: File) = BoardFacing(
            hostConfig = {
                configLoads++
                HostConfig(dataDir = dataDir)
            },
            openRecorder = { dir, _, _ ->
                recorderDirs += dir
                Recorder.open(dir, RawFrameSource {
                    frameFetches++
                    byteArrayOf(1)
                }, JsonObject(emptyMap()))
            },
            buildGraph = { prefs, config, recorder ->
                graphs += Triple(prefs, config, recorder)
                RefusingGraph(events)
            }
        )

        fun ports(dataDir: File): BattlePorts {
            val f = facing(dataDir)
            return BattlePorts(f.hostConfig, f.openRecorder, f.buildGraph) { server, allow ->
                guardArgs += server
                RefillGuard.decide(server, allow)
            }
        }
    }
    private class RefusingGraph(private val events: MutableList<String>) : HostGraph {
        override fun battle(): AutoBattle {
            events += "battle"
            throw BoardReached()
        }

        override fun autoDetect(): AutoDetect = throw UnsupportedOperationException()
        override fun api(): IFgoAutomataApi = throw UnsupportedOperationException()
        override fun gameArea(): GameAreaManager = throw UnsupportedOperationException()
        override fun scale(): Scale = throw UnsupportedOperationException()
        override fun transformer(): Transformer = throw UnsupportedOperationException()
        override fun exitManager(): ExitManager = throw UnsupportedOperationException()
        override fun screenshotManager(): ScreenshotManager = throw UnsupportedOperationException()
        override fun gestures(): GestureService = throw UnsupportedOperationException()
        override fun screenshotService(): ScreenshotService = throw UnsupportedOperationException()
    }

    private val tmp: File = Files.createTempDirectory("battle-launch").toFile()
    private val events = mutableListOf<String>()
    private val touched = Touched(events)

    @AfterTest
    fun cleanup() {
        tmp.deleteRecursively()
    }

    private fun configFile(resources: List<String>, selected: String = "Copper"): File {
        val stored = buildMap<String, JsonElement> {
            put("refill_resource_x", JsonArray(resources.map(::JsonPrimitive)))
            put("selected_apple", JsonPrimitive(selected))
            put("copperApple", JsonPrimitive("5"))
            put("goldApple", JsonPrimitive("9"))
        }
        val root = JsonObject(mapOf("perServer" to JsonObject(stored)))
        return File(tmp, "config.json").also { it.writeText(root.toString()) }
    }

    private fun launch(config: File, vararg flags: String) =
        launchBattle(listOf(config.path) + flags, touched.ports(tmp))

    private data class Refusal(val name: String, val resources: List<String>, val selected: String, val allow: Boolean)

    private val refusals = listOf(
        Refusal("copper and gold", listOf("Copper", "Gold"), "Copper", true),
        Refusal("gold", listOf("Gold"), "Gold", true),
        Refusal("sq", listOf("SQ"), "SQ", true),
        Refusal("copper without allow-refill", listOf("Copper"), "Copper", false),
        Refusal("copper with gold selected", listOf("Copper"), "Gold", true)
    )

    private fun variants(dir: File) = listOf(
        "plain" to emptyList(),
        "dry-run" to listOf("--dry-run"),
        "record" to listOf("--record=${dir.path}"),
        "dry-run and record" to listOf("--dry-run", "--record=${dir.path}")
    )

    @Test
    fun everyRefusalTouchesNothing() {
        for (case in refusals) {
            val recordDir = File(tmp, "rec-" + case.name.replace(' ', '-'))
            for ((variant, flags) in variants(recordDir)) {
                val label = "${case.name} / $variant"
                val allow = if (case.allow) listOf("--allow-refill") else emptyList()
                val result = launch(configFile(case.resources, case.selected), *(allow + flags).toTypedArray())
                assertNull(result, label)
                assertEquals(1, touched.guardArgs.size, label)
                assertEquals(0, touched.total, label)
                assertTrue(events.isEmpty(), label)
                assertFalse(recordDir.exists(), label)
                touched.guardArgs.clear()
            }
        }
    }

    @Test
    fun acceptedRunReachesTheBoardWithTheDryRunFlag() {
        for ((variant, flags) in listOf("plain" to emptyList<String>(), "dry-run" to listOf("--dry-run"))) {
            events.clear()
            touched.graphs.clear()
            assertFailsWith<BoardReached>(variant) { launch(configFile(emptyList()), *flags.toTypedArray()) }
            assertEquals(listOf("battle"), events, variant)
            assertEquals("--dry-run" in flags, touched.graphs.single().second.dryRun, variant)
        }
    }

    @Test
    fun copperWithAllowRefillReachesTheBoard() {
        assertFailsWith<BoardReached> { launch(configFile(listOf("Copper")), "--allow-refill") }
        assertEquals(1, touched.graphs.size)
    }

    @Test
    fun acceptedRunWithRecordOpensTheRecorderBeforeTheGraphAndPassesIt() {
        val dir = File(tmp, "rec")
        assertFailsWith<BoardReached> { launch(configFile(emptyList()), "--record=${dir.path}") }
        assertEquals(listOf(dir), touched.recorderDirs)
        assertTrue(File(dir, "events.jsonl").isFile)
        assertTrue(touched.graphs.single().third != null)
    }

    @Test
    fun theGuardInspectsTheSameServerConfigTheScriptsReceive() {
        assertFailsWith<BoardReached> { launch(configFile(listOf("Copper")), "--allow-refill") }
        val inspected = touched.guardArgs.single()
        val received = touched.graphs.single().first.selectedServerConfigPref
        assertSame(inspected, received)
    }

    @Test
    fun aBlankRecordFolderStartsNothing() {
        val result = launch(configFile(emptyList()), "--record=")
        assertNull(result)
        assertEquals(0, touched.graphs.size)
        assertEquals(0, touched.recorderDirs.size)
    }

    @Test
    fun theRealPortsGuardRefusesGoldAndProceedsOnCopper() {
        val real = BattlePorts.real(touched.facing(tmp))
        val gold = HostPreferences.load(configFile(listOf("Gold"), "Gold")).selectedServerConfigPref
        assertIs<RefillDecision.Refuse>(real.guard(gold, true))
        val copper = HostPreferences.load(configFile(listOf("Copper"))).selectedServerConfigPref
        assertIs<RefillDecision.Proceed>(real.guard(copper, true))
        assertIs<RefillDecision.Refuse>(real.guard(copper, false))
    }

    @Test
    fun buildingTheRealPortsInvokesNoneOfTheirActions() {
        var calls = 0
        val real = BattlePorts.real(
            BoardFacing(
                hostConfig = { calls++; HostConfig(dataDir = tmp) },
                openRecorder = { _, _, _ -> calls++; throw BoardReached() },
                buildGraph = { _, _, _ -> calls++; throw BoardReached() }
            )
        )
        assertEquals(0, calls)
        real.hostConfig()
        assertEquals(1, calls)
    }

    @Test
    fun battleStopsOnARefusalWithoutTouchingAnything() {
        for (flags in listOf(emptyList(), listOf("--dry-run"), listOf("--record=${File(tmp, "rec").path}"))) {
            val args = listOf(configFile(listOf("Copper", "Gold")).path, "--allow-refill") + flags
            battle(args, touched.facing(tmp))
            assertEquals(0, touched.total, flags.toString())
            assertTrue(events.isEmpty(), flags.toString())
        }
    }

    @Test
    fun battleReachesTheBoardOnAnAcceptedConfig() {
        assertFailsWith<BoardReached> { battle(listOf(configFile(emptyList()).path), touched.facing(tmp)) }
        assertEquals(listOf("battle"), events)
    }

    @Test
    fun theCommandLineEntryRefusesGoldWithTheRealGuardAndTouchesNothing() {
        runCommand(arrayOf("battle", configFile(listOf("Gold"), "Gold").path, "--allow-refill"), touched.facing(tmp))
        assertEquals(0, touched.total)
        assertTrue(events.isEmpty())
    }

    @Test
    fun theCommandLineEntryReachesTheFakedGraphOnAnAcceptedConfig() {
        assertFailsWith<BoardReached> { runCommand(arrayOf("battle", configFile(emptyList()).path), touched.facing(tmp)) }
        assertEquals(listOf("battle"), events)
        assertEquals(1, touched.graphs.size)
    }

    @Test
    fun battleRefusesCopperAndGoldWithTheRealGuard() {
        battle(listOf(configFile(listOf("Copper", "Gold")).path, "--allow-refill"), touched.facing(tmp))
        assertEquals(0, touched.total)
    }

    @Test
    fun noTestSourceReachesTheLiveBoardFacingOrMain() {
        val forbidden = listOf("live" + "BoardFacing", "BoardFacing" + ".live", Regex("(^|[^A-Za-z0-9_])" + "ma" + "in\\("))
        val sources = File(PrefsFixtures.root, "host/src/test").walkTopDown().filter { it.extension == "kt" }.toList()
        assertTrue(sources.size > 1)
        val hits = sources.filter { file ->
            val text = file.readText()
            forbidden.any { if (it is Regex) it.containsMatchIn(text) else text.contains(it as String) }
        }.map { it.name }
        assertEquals(emptyList(), hits)
    }
}
