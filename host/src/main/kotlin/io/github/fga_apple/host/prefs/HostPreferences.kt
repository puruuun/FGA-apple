package io.github.fga_apple.host.prefs

import io.github.fate_grand_automata.scripts.enums.GameServer
import io.github.fate_grand_automata.scripts.enums.GameServers
import io.github.fate_grand_automata.scripts.enums.RefillResourceEnum
import io.github.fate_grand_automata.scripts.enums.ScriptModeEnum
import io.github.fate_grand_automata.scripts.modules.FpSellPolicy
import io.github.fate_grand_automata.scripts.modules.MissionPopupClear
import io.github.fate_grand_automata.scripts.modules.SkillLevelMode
import io.github.fate_grand_automata.scripts.prefs.IBattleConfig
import io.github.fate_grand_automata.scripts.prefs.IGesturesPreferences
import io.github.fate_grand_automata.scripts.prefs.IPerServerConfigPrefs
import io.github.fate_grand_automata.scripts.prefs.IPreferences
import io.github.fate_grand_automata.scripts.prefs.IServantEnhancementPreferences
import io.github.fate_grand_automata.scripts.prefs.ISkillLevelPreferences
import io.github.fate_grand_automata.scripts.prefs.ISupportPreferencesCommon
import io.github.lib_automata.PlatformPrefs
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.time.Duration
import kotlin.time.Duration.Companion.milliseconds
import kotlin.time.Duration.Companion.seconds

class HostPerServerConfig(override val server: GameServer, private val kv: KvStore) : IPerServerConfigPrefs {
    companion object {
        val prefTypes: Map<String, PrefType> by lazy {
            HostPerServerConfig(GameServer.Kr, KvStore.schemaOnly()).kv.types.toMap()
        }
    }

    override var selectedAutoSkillKey by kv.string("autoskill_selected")
    override var rainbowApple by kv.stringAsInt("rainbowApple", 0)
    override var goldApple by kv.stringAsInt("goldApple", 0)
    override var silverApple by kv.stringAsInt("silverApple", 0)
    override var blueApple by kv.stringAsInt("blueApple", 0)
    override var copperApple by kv.stringAsInt("copperApple", 0)
    override var waitForAPRegen by kv.bool("wait_for_ap_regeneration")
    override var useStormPod by kv.bool("quest_use_storm_pod")
    override var useTeapot by kv.bool("quest_use_teapot")
    override var selectedApple by kv.enum("selected_apple", RefillResourceEnum.Copper)

    override var currentAppleCount: Int
        get() = when (selectedApple) {
            RefillResourceEnum.Copper -> copperApple
            RefillResourceEnum.Bronze -> blueApple
            RefillResourceEnum.Silver -> silverApple
            RefillResourceEnum.Gold -> goldApple
            RefillResourceEnum.SQ -> rainbowApple
        }
        set(value) {
            when (selectedApple) {
                RefillResourceEnum.Copper -> copperApple = value
                RefillResourceEnum.Bronze -> blueApple = value
                RefillResourceEnum.Silver -> silverApple = value
                RefillResourceEnum.Gold -> goldApple = value
                RefillResourceEnum.SQ -> rainbowApple = value
            }
        }

    private val refillResources = kv.stringSet("refill_resource_x")

    override val resources: List<RefillResourceEnum>
        get() = refillResources.get()
            .mapNotNull { try { enumValueOf<RefillResourceEnum>(it) } catch (e: Exception) { null } }
            .toSet()
            .sortedBy { it.ordinal }

    override fun updateResources(resources: Set<RefillResourceEnum>) =
        refillResources.set(resources.map { it.name }.toSet())

    override var shouldLimitRuns by kv.bool("should_limit_runs")
    override var limitRuns by kv.stringAsInt("limit_runs", 1)
    override var shouldLimitMats by kv.bool("should_limit_mats")
    override var limitMats by kv.stringAsInt("limit_mats", 1)
    override var shouldLimitCEs by kv.bool("should_limit_ces")
    override var limitCEs by kv.stringAsInt("limit_ces", 1)
}

class HostGlobalPrefs(private val kv: KvStore) {
    companion object {
        val prefTypes: Map<String, PrefType> by lazy { HostGlobalPrefs(KvStore.schemaOnly()).kv.types.toMap() }
    }

    val scriptMode = kv.enum("script_mode", ScriptModeEnum.Battle)
    val storySkip = kv.bool("story_skip")
    val stopOnCEGet = kv.bool("stop_on_ce_get")
    val stopOnFirstClearRewards = kv.bool("stop_on_first_clear_rewards")
    val boostItemSelectionMode = kv.stringAsInt("selected_boost_item", -1)
    val skillDelay = kv.int("skill_delay", 500)
    val masterSkillMenuDelay = kv.int("master_skill_menu_delay", 1500)
    val screenshotDrops = kv.bool("screenshot_drops")
    val screenshotDropsUnmodified = kv.bool("screenshot_drops_unmodified")
    val screenshotBond = kv.bool("screenshot_bond")
    val missionPopupClear = kv.bool("mission_popup_clear")
    val missionPopupClearSeconds = kv.int("mission_popup_clear_seconds", 10)
    val supportReaderDiagnostics = kv.bool("support_reader_diagnostics")
    val hidePlayButton = kv.bool("hide_play_button")
    val hideSQInAPResources = kv.bool("hide_sq_in_ap_resources", true)
    val bondTrackingFeatureEnabled = kv.bool("bond_tracking_feature_enabled", true)
    val ignoreQuestItemUsage = kv.bool("ignore_teapot_storm_pod_usage", false)
    val maxGoldEmberStackSize = kv.int("max_gold_ember_set_size", 1)
    val maxGoldEmberTotalCount = kv.int("max_gold_ember_total_count", 100)
    val stopAfterThisRun = kv.bool("stop_after_this_run")
    val shouldLimitFP = kv.bool("should_fp_limit")
    val limitFP = kv.int("fp_limit", 1)
    val fpAutoSell = kv.bool("fpAutoSell", false)
    val fpBannerPosition = kv.int("fpBannerPosition", 1)
    val fpSellDryRun = kv.bool("fpSellDryRun", FpSellPolicy.DEFAULT_DRY_RUN)
    val receiveEmbersWhenGiftBoxFull = kv.bool("receive_embers_when_gift_box_full")
    val stageCounterSimilarity = kv.int("stage_counter_similarity", 85)
    val stageCounterNew = kv.bool("stage_counter_new")
    val waitBeforeTurn = kv.int("wait_before_turn", 500)
    val waitBeforeCards = kv.int("wait_before_cards", 2000)
    val mlbSimilarity = kv.int("mlb_similarity", 70)
    val supportSwipesPerUpdate = kv.int("support_swipes_per_update_x", 10)
    val supportMaxUpdates = kv.int("support_max_updates_x", 20)
    val debugMode = kv.bool("debug_mode", false)
    val minSimilarity = kv.int("min_similarity", 80)
    val waitMultiplier = kv.int("wait_multiplier", 100)
    val swipeMultiplier = kv.int("swipe_multiplier", 100)
    val clickWaitTime = kv.int("click_wait_time", 300)
    val clickDuration = kv.int("click_duration", 50)
    val clickDelay = kv.int("click_delay", 10)
    val swipeWaitTime = kv.int("swipe_wait_time", 700)
    val swipeDuration = kv.int("swipe_duration", 300)
    val shouldRedirectAscension = kv.bool("level_redirect_servant_ascension")
    val shouldPerformAscension = kv.bool("level_perform_servant_ascension")
    val shouldRedirectGrail = kv.bool("level_redirect_servant_grail")
}

class HostPreferences(private val root: JsonObject) : IPreferences {
    companion object {
        private const val BATTLE_CONFIG_ID = "host"

        fun load(file: File, exportedBattleConfig: File? = null): HostPreferences {
            val root = Json.parseToJsonElement(file.readText()).jsonObject
            if (exportedBattleConfig == null) return HostPreferences(root)
            val battle = Json.parseToJsonElement(exportedBattleConfig.readText()).jsonObject
            return HostPreferences(JsonObject(root + ("battleConfig" to battle)))
        }

        fun empty() = HostPreferences(JsonObject(emptyMap()))
    }

    private fun section(name: String) = root[name]?.jsonObject ?: JsonObject(emptyMap())

    private val global = HostGlobalPrefs(PrefFile.store(section("global"), HostGlobalPrefs.prefTypes))
    val battleConfigRaw: JsonObject = section("battleConfig")
    private val battleConfig = HostBattleConfig(
        BATTLE_CONFIG_ID, PrefFile.store(battleConfigRaw, HostBattleConfig.prefTypes)
    )

    override var gameServer: GameServer =
        root["server"]?.jsonPrimitive?.content?.let { GameServers.deserialize(it) } ?: GameServer.Kr

    private val perServer = HostPerServerConfig(
        gameServer, PrefFile.store(section("perServer"), HostPerServerConfig.prefTypes)
    ).also {
        it.selectedAutoSkillKey = BATTLE_CONFIG_ID
    }

    override var scriptMode by global.scriptMode
    override val battleConfigs: List<IBattleConfig> get() = listOf(battleConfig)
    override var showGameServers: List<GameServer> = listOf(gameServer)
    override var selectedServerConfigPref: IPerServerConfigPrefs
        get() = perServer
        set(_) {}
    override var selectedBattleConfig: IBattleConfig
        get() = battleConfig
        set(_) {}

    override val storySkip by global.storySkip
    override val stopOnCEGet by global.stopOnCEGet
    override val stopOnFirstClearRewards by global.stopOnFirstClearRewards
    override val boostItemSelectionMode by global.boostItemSelectionMode

    override val useRootForScreenshots = false
    override val recordScreen = false
    override val skillDelay: Duration get() = global.skillDelay.get().milliseconds
    override val masterSkillMenuDelay: Duration
        get() = global.masterSkillMenuDelay.get().coerceIn(300, 3000).milliseconds
    override val screenshotDrops by global.screenshotDrops
    override val screenshotDropsUnmodified by global.screenshotDropsUnmodified
    override val screenshotBond by global.screenshotBond
    override val missionPopupClear by global.missionPopupClear
    override val missionPopupClearDuration: Duration
        get() = MissionPopupClear.clampSeconds(global.missionPopupClearSeconds.get()).seconds
    override val supportReaderDiagnostics by global.supportReaderDiagnostics
    override var hidePlayButton by global.hidePlayButton
    override val hideSQInAPResources by global.hideSQInAPResources
    override val bondTrackingFeatureEnabled by global.bondTrackingFeatureEnabled
    override val ignoreQuestItemUsage by global.ignoreQuestItemUsage

    override var maxGoldEmberStackSize by global.maxGoldEmberStackSize
    override var maxGoldEmberTotalCount by global.maxGoldEmberTotalCount
    override var stopAfterThisRun by global.stopAfterThisRun

    override var shouldLimitFP by global.shouldLimitFP
    override var limitFP by global.limitFP
    override var fpAutoSell by global.fpAutoSell
    override var fpBannerPosition by global.fpBannerPosition
    override var fpSellDryRun by global.fpSellDryRun
    override val fpSellStableBuild = false

    override var receiveEmbersWhenGiftBoxFull by global.receiveEmbersWhenGiftBoxFull

    override val stageCounterSimilarity get() = global.stageCounterSimilarity.get() / 100.0
    override val stageCounterNew by global.stageCounterNew
    override val waitBeforeTurn: Duration get() = global.waitBeforeTurn.get().milliseconds
    override val waitBeforeCards: Duration get() = global.waitBeforeCards.get().milliseconds

    override val support = object : ISupportPreferencesCommon {
        override val mlbSimilarity get() = global.mlbSimilarity.get() / 100.0
        override val swipesPerUpdate get() = global.supportSwipesPerUpdate.get()
        override val maxUpdates get() = global.supportMaxUpdates.get()
    }

    override val platformPrefs = object : PlatformPrefs {
        override val debugMode get() = global.debugMode.get()
        override val minSimilarity get() = global.minSimilarity.get() / 100.0
        override val waitMultiplier get() = global.waitMultiplier.get() / 100.0
        override val swipeMultiplier get() = global.swipeMultiplier.get() / 100.0
    }

    override val gestures = object : IGesturesPreferences {
        override val clickWaitTime: Duration get() = global.clickWaitTime.get().milliseconds
        override val clickDuration: Duration get() = global.clickDuration.get().milliseconds
        override val clickDelay: Duration get() = global.clickDelay.get().milliseconds
        override val swipeWaitTime: Duration get() = global.swipeWaitTime.get().milliseconds
        override val swipeDuration: Duration get() = global.swipeDuration.get().milliseconds
    }

    override val servant = object : IServantEnhancementPreferences {
        override var shouldRedirectAscension by global.shouldRedirectAscension
        override val shouldPerformAscension by global.shouldPerformAscension
        override var shouldRedirectGrail by global.shouldRedirectGrail
    }

    override val skillLevel = object : ISkillLevelPreferences {
        private val held = mutableMapOf<SkillLevelMode, List<Int>>()
        override var checkOnly = false
        override fun targets(mode: SkillLevelMode): List<Int> {
            val saved = held[mode].orEmpty()
            return List(mode.slots) { saved.getOrElse(it) { 0 }.coerceIn(0, 10) }
        }

        override fun setTargets(mode: SkillLevelMode, targets: List<Int>) {
            held[mode] = targets.toList()
        }
    }

    override fun getPerServerConfigPref(server: GameServer): IPerServerConfigPrefs = perServer
    override fun addPerServerConfigPref(server: GameServer): IPerServerConfigPrefs = perServer

    override fun forBattleConfig(id: String): IBattleConfig = battleConfig
    override fun addBattleConfig(id: String): IBattleConfig = battleConfig
    override fun removeBattleConfig(id: String) {}
    override fun isOnboardingRequired() = false
    override fun completedOnboarding() {}

    var completedRuns = 0
        private set

    override fun updateCompletedRuns(runs: Int) { completedRuns = runs }
    override fun resetCompletedRuns() { completedRuns = 0 }
}
