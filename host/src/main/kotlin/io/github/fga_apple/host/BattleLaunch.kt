package io.github.fga_apple.host

import io.github.fate_grand_automata.scripts.entrypoints.AutoBattle
import io.github.fate_grand_automata.scripts.prefs.IPerServerConfigPrefs
import io.github.fga_apple.host.di.DaggerHostComponent
import io.github.fga_apple.host.di.DaggerRecordingHostComponent
import io.github.fga_apple.host.di.HostConfig
import io.github.fga_apple.host.di.HostGraph
import io.github.fga_apple.host.prefs.HostPreferences
import io.github.fga_apple.host.recording.HttpFrameSource
import io.github.fga_apple.host.recording.Recorder
import io.github.fga_apple.host.recording.RecordingException
import io.github.fga_apple.host.recording.recordingMeta
import java.io.File

class BattlePorts(
    val hostConfig: () -> HostConfig,
    val openRecorder: (dir: File, config: HostConfig, prefs: HostPreferences) -> Recorder,
    val buildGraph: (prefs: HostPreferences, config: HostConfig, recorder: Recorder?) -> HostGraph,
    val guard: (IPerServerConfigPrefs, Boolean) -> RefillDecision
) {
    companion object {
        fun real(
            hostConfig: () -> HostConfig = boardFacing.hostConfig,
            openRecorder: (File, HostConfig, HostPreferences) -> Recorder = boardFacing.openRecorder,
            buildGraph: (HostPreferences, HostConfig, Recorder?) -> HostGraph = boardFacing.buildGraph
        ) = BattlePorts(hostConfig, openRecorder, buildGraph, RefillGuard::decide)
    }
}

class BoardFacing(
    val hostConfig: () -> HostConfig,
    val openRecorder: (File, HostConfig, HostPreferences) -> Recorder,
    val buildGraph: (HostPreferences, HostConfig, Recorder?) -> HostGraph
) {
    companion object {
        fun live() = BoardFacing(
            hostConfig = { HostConfig.load() },
            openRecorder = { dir, config, prefs ->
                Recorder.open(
                    dir,
                    HttpFrameSource(config.frameUrl),
                    recordingMeta(
                        config.screenWidth, config.screenHeight, prefs.gameServer.simple,
                        prefs.battleConfigRaw, fgaCommit()
                    )
                )
            },
            buildGraph = { prefs, config, recorder ->
                if (recorder == null) {
                    DaggerHostComponent.builder().preferences(prefs).config(config).build()
                } else {
                    DaggerRecordingHostComponent.builder().preferences(prefs).config(config).recorder(recorder).build()
                }
            }
        )
    }
}

internal var boardFacing: BoardFacing = BoardFacing.live()

class BattleStart(
    val prefs: HostPreferences,
    val dryRun: Boolean,
    val stopFile: File,
    val recorder: Recorder?,
    val graph: HostGraph,
    val entry: AutoBattle
)

fun launchBattle(args: List<String>, ports: BattlePorts): BattleStart? {
    val configFile = args.firstOrNull { !it.startsWith("--") }?.let(::File)
        ?: return println("전투 설정 파일이 필요합니다: host battle <config.json>").let { null }
    val dryRun = "--dry-run" in args
    val exported = args.firstOrNull { it.startsWith("--fga=") }?.removePrefix("--fga=")?.let(::File)
    val prefs = HostPreferences.load(configFile, exported)
    val server = prefs.selectedServerConfigPref
    val config = prefs.selectedBattleConfig

    println("전투 설정: ${config.name} (서버 ${prefs.gameServer})")
    println("  스킬 커맨드: ${config.skillCommand.ifBlank { "(없음)" }}")
    println("  서포트: ${config.support.selectionMode}, 대체 ${config.support.fallbackTo}")
    with(config.support) {
        println("    서번트 $preferredServants, 예장 $preferredCEs (풀돌 $mlb), 클래스 탭 $supportClass")
        println("    최종 재림 $maxAscended, 스킬 맥스 $skill1Max/$skill2Max/$skill3Max, 친구만 $friendsOnly")
        val ocr = listOfNotNull(
            "서포트 점수 +62".takeIf { score62Check }, "그랜드 +16".takeIf { grandScore16Check },
            "보구 레벨".takeIf { npLevelCheck }
        )
        if (ocr.isNotEmpty()) println("    주의: OCR이 필요한 조건이 켜져 있어 실행 중 멈춥니다: $ocr")
    }
    if (config.trackBond) println("  주의: 인연 추적은 OCR이 필요해 실행 중 멈춥니다")
    println("  실행 횟수 제한: ${if (server.shouldLimitRuns) "${server.limitRuns}회" else "없음"}")
    println("  AP 회복: ${server.resources.ifEmpty { "사용 안 함" }}, AP 자연 회복 대기 ${server.waitForAPRegen}")

    val refill = ports.guard(server, "--allow-refill" in args)
    refill.lines.forEach(::println)
    if (refill is RefillDecision.Refuse) return null

    val hostConfig = ports.hostConfig().copy(dryRun = dryRun)
    val stopFile = File(hostConfig.dataDir, "stop")
    stopFile.delete()

    val recordArg = args.firstOrNull { it.startsWith("--record") }
    val recorder = if (recordArg == null) null else {
        val dir = recordArg.removePrefix("--record").removePrefix("=")
        if (dir.isBlank()) return println("--record=<폴더> 형식으로 폴더를 지정하세요.").let { null }
        try {
            ports.openRecorder(File(dir), hostConfig, prefs)
        } catch (e: RecordingException) {
            return println("녹화를 시작하지 못했습니다: ${e.message}").let { null }
        }
    }

    val graph = ports.buildGraph(prefs, hostConfig, recorder)
    val entry = try {
        graph.battle()
    } catch (e: Throwable) {
        recorder?.close()
        throw e
    }
    return BattleStart(prefs, dryRun, stopFile, recorder, graph, entry)
}

private fun fgaCommit(): String? = try {
    val process = ProcessBuilder("git", "-C", "fga", "rev-parse", "HEAD").redirectErrorStream(true).start()
    val text = process.inputStream.bufferedReader().readText().trim()
    if (process.waitFor() == 0 && text.isNotEmpty()) text else null
} catch (e: java.io.IOException) {
    null
}
