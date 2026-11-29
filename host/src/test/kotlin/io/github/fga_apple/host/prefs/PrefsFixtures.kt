package io.github.fga_apple.host.prefs

import io.github.fate_grand_automata.scripts.enums.RefillResourceEnum
import io.github.fate_grand_automata.scripts.prefs.IPerServerConfigPrefs
import io.github.fate_grand_automata.scripts.prefs.IPreferences
import io.github.fga_apple.host.golden.GoldenJson
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.time.Duration

object PrefsFixtures {
    val root: File = generateSequence(File("").absoluteFile) { it.parentFile }
        .first { File(it, "core/testdata/prefs_cases").isDirectory && File(it, "core/testdata/golden/prefs").isDirectory }

    fun resource(name: String): JsonElement {
        val stream = PrefsFixtures::class.java.getResourceAsStream("/prefs/$name")
            ?: error("missing test resource prefs/$name")
        return Json.parseToJsonElement(stream.readBytes().toString(Charsets.UTF_8))
    }

    fun toAny(element: JsonElement): Any? = when (element) {
        is JsonNull -> null
        is JsonObject -> element.mapValues { toAny(it.value) }
        is JsonArray -> element.map { toAny(it) }
        is JsonPrimitive ->
            if (element.isString) element.content else element.booleanOrNull ?: element.intOrNull ?: element.doubleOrNull
    }

    fun canonical(value: Any?): String = GoldenJson.write(value)

    fun merge(base: Any?, overlay: Any?): Any? =
        if (base is Map<*, *> && overlay is Map<*, *>) {
            val merged = LinkedHashMap<Any?, Any?>(base)
            for ((key, value) in overlay) merged[key] = if (merged.containsKey(key)) merge(merged[key], value) else value
            merged
        } else overlay

    private val setPaths = listOf("friendNames", "preferredServants", "preferredCEs", "preferredNoblePhantasms")

    @Suppress("UNCHECKED_CAST")
    fun sortSets(config: Map<String, Any?>): Map<String, Any?> {
        val support = (config["support"] as? Map<String, Any?>)?.toMutableMap() ?: return config
        for (path in setPaths) (support[path] as? List<Any?>)?.let { support[path] = it.sortedBy { x -> x.toString() } }
        return config + ("support" to support)
    }

    fun battleRoot(input: String): JsonObject = JsonObject(mapOf("battleConfig" to Json.parseToJsonElement(input).jsonObject))

    fun cases(name: String): List<JsonObject> = resource(name).jsonArray.map { it.jsonObject }

    fun describe(t: Throwable) = mapOf("class" to t::class.java.name, "message" to t.message)

    private fun conv(value: Any?): Any? = when (value) {
        is Enum<*> -> value.name
        is List<*> -> value.map { conv(it) }
        is Duration -> value.inWholeMilliseconds
        else -> value
    }

    private fun capture(block: () -> Any?): Any? = try {
        conv(block())
    } catch (t: Throwable) {
        mapOf("error" to t::class.java.name)
    }

    fun evalPerServer(p: IPerServerConfigPrefs): Map<String, Any?> {
        val m = sortedMapOf<String, Any?>()
        m["rainbowApple"] = capture { p.rainbowApple }
        m["goldApple"] = capture { p.goldApple }
        m["silverApple"] = capture { p.silverApple }
        m["blueApple"] = capture { p.blueApple }
        m["copperApple"] = capture { p.copperApple }
        m["waitForAPRegen"] = capture { p.waitForAPRegen }
        m["useStormPod"] = capture { p.useStormPod }
        m["useTeapot"] = capture { p.useTeapot }
        m["selectedApple"] = capture { p.selectedApple }
        m["currentAppleCount"] = capture { p.currentAppleCount }
        m["resources"] = capture { p.resources }
        m["shouldLimitRuns"] = capture { p.shouldLimitRuns }
        m["limitRuns"] = capture { p.limitRuns }
        m["shouldLimitMats"] = capture { p.shouldLimitMats }
        m["limitMats"] = capture { p.limitMats }
        m["shouldLimitCEs"] = capture { p.shouldLimitCEs }
        m["limitCEs"] = capture { p.limitCEs }
        m["currentAppleCountBySelected"] = RefillResourceEnum.entries.associate { r ->
            r.name to capture { p.selectedApple = r; p.currentAppleCount }
        }
        return m
    }

    fun evalGlobal(p: IPreferences): Map<String, Any?> {
        val m = sortedMapOf<String, Any?>()
        m["scriptMode"] = capture { p.scriptMode }
        m["storySkip"] = capture { p.storySkip }
        m["stopOnCEGet"] = capture { p.stopOnCEGet }
        m["stopOnFirstClearRewards"] = capture { p.stopOnFirstClearRewards }
        m["boostItemSelectionMode"] = capture { p.boostItemSelectionMode }
        m["skillDelay"] = capture { p.skillDelay }
        m["masterSkillMenuDelay"] = capture { p.masterSkillMenuDelay }
        m["screenshotDrops"] = capture { p.screenshotDrops }
        m["screenshotDropsUnmodified"] = capture { p.screenshotDropsUnmodified }
        m["screenshotBond"] = capture { p.screenshotBond }
        m["missionPopupClear"] = capture { p.missionPopupClear }
        m["missionPopupClearDuration"] = capture { p.missionPopupClearDuration }
        m["supportReaderDiagnostics"] = capture { p.supportReaderDiagnostics }
        m["hidePlayButton"] = capture { p.hidePlayButton }
        m["hideSQInAPResources"] = capture { p.hideSQInAPResources }
        m["bondTrackingFeatureEnabled"] = capture { p.bondTrackingFeatureEnabled }
        m["ignoreQuestItemUsage"] = capture { p.ignoreQuestItemUsage }
        m["maxGoldEmberStackSize"] = capture { p.maxGoldEmberStackSize }
        m["maxGoldEmberTotalCount"] = capture { p.maxGoldEmberTotalCount }
        m["stopAfterThisRun"] = capture { p.stopAfterThisRun }
        m["shouldLimitFP"] = capture { p.shouldLimitFP }
        m["limitFP"] = capture { p.limitFP }
        m["fpAutoSell"] = capture { p.fpAutoSell }
        m["fpBannerPosition"] = capture { p.fpBannerPosition }
        m["fpSellDryRun"] = capture { p.fpSellDryRun }
        m["receiveEmbersWhenGiftBoxFull"] = capture { p.receiveEmbersWhenGiftBoxFull }
        m["stageCounterSimilarity"] = capture { p.stageCounterSimilarity }
        m["stageCounterNew"] = capture { p.stageCounterNew }
        m["waitBeforeTurn"] = capture { p.waitBeforeTurn }
        m["waitBeforeCards"] = capture { p.waitBeforeCards }
        m["mlbSimilarity"] = capture { p.support.mlbSimilarity }
        m["swipesPerUpdate"] = capture { p.support.swipesPerUpdate }
        m["maxUpdates"] = capture { p.support.maxUpdates }
        m["debugMode"] = capture { p.platformPrefs.debugMode }
        m["minSimilarity"] = capture { p.platformPrefs.minSimilarity }
        m["waitMultiplier"] = capture { p.platformPrefs.waitMultiplier }
        m["swipeMultiplier"] = capture { p.platformPrefs.swipeMultiplier }
        m["clickWaitTime"] = capture { p.gestures.clickWaitTime }
        m["clickDuration"] = capture { p.gestures.clickDuration }
        m["clickDelay"] = capture { p.gestures.clickDelay }
        m["swipeWaitTime"] = capture { p.gestures.swipeWaitTime }
        m["swipeDuration"] = capture { p.gestures.swipeDuration }
        m["shouldRedirectAscension"] = capture { p.servant.shouldRedirectAscension }
        m["shouldPerformAscension"] = capture { p.servant.shouldPerformAscension }
        m["shouldRedirectGrail"] = capture { p.servant.shouldRedirectGrail }
        return m
    }
}
