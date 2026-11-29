package io.github.fga_apple.host.prefs

import io.github.fate_grand_automata.scripts.enums.GameServer
import io.github.fate_grand_automata.scripts.enums.RefillResourceEnum
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class PerServerReaderTest {
    private class Case(val name: String, val stored: JsonObject, val refused: Boolean, val expected: Map<String, Any?>)

    private companion object {
        val cases: List<Case> = PrefsFixtures.cases("per_server_cases.json").map {
            Case(
                it.getValue("name").jsonPrimitive.content,
                it.getValue("stored").jsonObject,
                it.getValue("refused").jsonPrimitive.content.toBoolean(),
                PrefsFixtures.toAny(it.getValue("expected")) as Map<String, Any?>
            )
        }

        fun byName(name: String): Case = cases.first { it.name == name }

        fun load(stored: JsonObject) = HostPreferences(JsonObject(mapOf("perServer" to stored)))

        fun read(case: Case): Map<String, Any?> =
            PrefsFixtures.evalPerServer(load(case.stored).selectedServerConfigPref) - "selectedAutoSkillKey"

        fun check(case: Case) {
            if (case.refused) {
                assertFailsWith<IllegalArgumentException>(case.name) { load(case.stored) }
            } else {
                assertEquals(PrefsFixtures.canonical(case.expected), PrefsFixtures.canonical(read(case)), case.name)
            }
        }
    }

    @Test
    fun everyCaseReadsLikeTheOriginal() {
        assertTrue(cases.size >= 30, "${cases.size}")
        cases.forEach(::check)
    }

    @Test
    fun eachAppleCountIsReadForEachSelectedResource() {
        val counts = listOf("rainbowApple", "goldApple", "silverApple", "blueApple", "copperApple")
        val selected = RefillResourceEnum.entries.map { byName("counts_selected_${it.name}") }
        assertEquals(RefillResourceEnum.entries.size, selected.size)
        for (case in selected) {
            assertEquals(5, counts.map { case.stored.getValue(it).jsonPrimitive.content }.toSet().size, case.name)
            check(case)
        }
        val seen = selected.map { read(it).getValue("currentAppleCount") }
        assertEquals(RefillResourceEnum.entries.size, seen.toSet().size)
        for (case in selected) {
            val prefs = load(case.stored).selectedServerConfigPref
            for (resource in RefillResourceEnum.entries) {
                prefs.selectedApple = resource
                assertEquals(
                    PrefsFixtures.canonical(case.expected.getValue("currentAppleCountBySelected").let { (it as Map<*, *>)[resource.name] }),
                    PrefsFixtures.canonical(prefs.currentAppleCount),
                    "${case.name} ${resource.name}"
                )
            }
        }
    }

    @Test
    fun anUnknownOrMissingSelectedAppleFallsBackToCopper() {
        for (name in listOf("counts_selected_absent", "counts_selected_unknown", "counts_selected_lowercase", "counts_selected_blank")) {
            check(byName(name))
            assertEquals("Copper", read(byName(name)).getValue("selectedApple"), name)
        }
    }

    @Test
    fun appleCountsStoredAsStringsAreParsedLikeTheOriginal() {
        for (name in listOf("apple_space", "apple_decimal", "apple_range", "apple_blank_and_words", "apple_negative", "apple_unicode_digit")) {
            assertTrue(!byName(name).refused, name)
            check(byName(name))
        }
    }

    @Test
    fun anAppleCountOrLimitStoredAsAJsonNumberIsRefused() {
        for (name in listOf("apple_json_number", "apple_json_number_gold", "limits_json_number", "limits_json_number_mats", "limits_json_number_ces")) {
            assertTrue(byName(name).refused, name)
            check(byName(name))
        }
    }

    @Test
    fun limitsAreReadLikeTheOriginal() {
        for (name in listOf("limits_strings", "limits_decimal_range", "limit_flag_as_string")) check(byName(name))
    }

    @Test
    fun theRefillResourcesAreReadSortedAndDeduplicated() {
        for (name in listOf("resources_sorted", "resources_copper_only", "resources_as_string")) check(byName(name))
    }

    @Test
    fun otherMistypedKeysAndUnknownKeys() {
        for (name in listOf("flags", "flags_as_string", "selected_key_number", "unknown_key", "selected_apple_number")) check(byName(name))
    }

    @Test
    fun writesLeaveTheSameStoredValuesAsTheOriginal() {
        val rows = PrefsFixtures.cases("writes.json")
        assertTrue(rows.size >= 8, "${rows.size}")
        for (row in rows) {
            val name = row.getValue("name").jsonPrimitive.content
            val kv = PrefFile.store(row.getValue("stored").jsonObject, HostPerServerConfig.prefTypes)
            val prefs = HostPerServerConfig(GameServer.Kr, kv)
            when (name) {
                "decrement_selected_copper", "decrement_selected_gold" -> prefs.currentAppleCount -= 2
                "decrement_selected_sq", "decrement_selected_bronze" -> prefs.currentAppleCount -= 1
                "decrement_selected_silver" -> prefs.currentAppleCount -= 3
                "select_gold" -> prefs.selectedApple = RefillResourceEnum.Gold
                "update_resources" -> prefs.updateResources(setOf(RefillResourceEnum.Gold, RefillResourceEnum.Copper))
                "limits" -> {
                    prefs.limitRuns -= 4
                    prefs.limitMats = 12
                    prefs.limitCEs = 3
                }
                else -> error("unknown write case $name")
            }
            val after = kv.export().mapValues { (_, v) -> if (v is Set<*>) v.map { it.toString() }.sorted() else v }
            assertEquals(
                PrefsFixtures.canonical(PrefsFixtures.toAny(row.getValue("after"))),
                PrefsFixtures.canonical(after.toSortedMap()),
                name
            )
        }
    }

    @Test
    fun declaredKeyTypesEqualTheOriginalSchema() {
        val original = PrefsFixtures.resource("schemas.json").jsonObject.getValue("perServer").jsonObject
            .mapValues { it.value.jsonPrimitive.content }
        val host = HostPerServerConfig.prefTypes.mapValues { it.value.name }
        assertEquals(original.toSortedMap(), host.toSortedMap())
    }
}
