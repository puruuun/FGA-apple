package io.github.fga_apple.host.prefs

import io.github.fga_apple.host.golden.GoldenJson
import io.github.fga_apple.host.golden.GoldenPrefs
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import java.io.File
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class BattleConfigReaderTest {
    private class Case(val name: String, val input: String, val expected: JsonObject)

    private companion object {
        val fixture: JsonObject = PrefsFixtures.resource("battle_cases.json").jsonObject

        val empty: Map<String, Any?> = PrefsFixtures.toAny(fixture.getValue("empty")) as Map<String, Any?>

        val generated: List<Case> = fixture.getValue("cases").jsonArray.map {
            val o = it.jsonObject
            Case(o.getValue("name").jsonPrimitive.content, o.getValue("input").jsonPrimitive.content, o.getValue("expected").jsonObject)
        }

        val recorded: List<Case> = File(PrefsFixtures.root, "core/testdata/prefs_cases")
            .listFiles { f -> f.name.endsWith(".fga.json") }!!
            .sortedBy { it.name }
            .map {
                val name = it.name.removeSuffix(".fga.json")
                val expected = Json.parseToJsonElement(File(it.parentFile, "$name.expected.json").readText()).jsonObject
                Case(name, it.readText(), expected.getValue("android").jsonObject)
            }

        fun byName(name: String): Case = (generated + recorded).first { it.name == name }

        fun read(input: String): Map<String, Any?> {
            val prefs = HostPreferences(PrefsFixtures.battleRoot(input))
            val config = prefs.selectedBattleConfig as HostBattleConfig
            val dump = GoldenPrefs.dump(config).toMutableMap()
            dump["folder"] = config.folder
            dump["notes"] = config.notes
            dump.remove("id")
            return PrefsFixtures.sortSets(dump)
        }

        fun expectedConfig(case: Case): Map<String, Any?> {
            val overlay = PrefsFixtures.toAny(case.expected.getValue("config"))
            return PrefsFixtures.sortSets(PrefsFixtures.merge(empty, overlay) as Map<String, Any?>)
        }

        fun check(case: Case) {
            val decodeError = case.expected["decodeError"]?.jsonObject
            if (decodeError != null) {
                val failure = assertFailsWith<Throwable>(case.name) { read(case.input) }
                assertEquals(decodeError.getValue("class").jsonPrimitive.content, failure::class.java.name, case.name)
                if (failure is IllegalArgumentException) {
                    assertEquals(decodeError.getValue("message").jsonPrimitive.content, failure.message, case.name)
                }
            } else {
                assertEquals(
                    PrefsFixtures.canonical(expectedConfig(case)),
                    PrefsFixtures.canonical(read(case.input)),
                    case.name
                )
            }
        }
    }

    @Test
    fun everyRecordedAndroidCaseReadsTheSame() {
        assertTrue(recorded.size >= 90, "${recorded.size}")
        recorded.filter { it.expected.containsKey("config") || it.expected.containsKey("decodeError") }.forEach(::check)
    }

    @Test
    fun everyCaseGeneratedFromTheOriginalReadsTheSame() {
        assertTrue(generated.size >= 50, "${generated.size}")
        generated.forEach(::check)
    }

    @Test
    fun numbersStoredAsStringsAreParsedLikeTheOriginal() {
        val names = listOf(
            "x_party_space", "x_party_decimal", "x_party_range", "x_party_empty", "x_party_valid",
            "x_raid_delay_space", "x_raid_delay_decimal", "x_raid_delay_range",
            "x_retreat_turns_space", "x_retreat_turns_decimal", "x_retreat_turns_range",
            "x_retreat_turns_plus", "x_retreat_turns_negative"
        )
        for (name in names) {
            val case = byName(name)
            assertTrue(case.expected.containsKey("config"), name)
            check(case)
        }
    }

    @Test
    fun aJsonNumberWhereAStringIsStoredIsRefusedWithTheOriginalsError() {
        for (name in listOf("x_party_number", "x_raid_delay_number", "x_retreat_turns_number")) {
            val case = byName(name)
            val expected = case.expected.getValue("decodeError").jsonObject
            val failure = assertFailsWith<IllegalArgumentException>(name) { read(case.input) }
            assertEquals(expected.getValue("message").jsonPrimitive.content, failure.message, name)
        }
    }

    @Test
    fun aMistypedKnownKeyIsRefused() {
        for (name in listOf("x_bool_as_text", "x_name_as_number", "x_int_as_float", "x_int_as_text", "x_long_for_int",
            "x_set_for_string_key", "x_string_for_set_key", "x_set_with_null", "x_list_of_numbers_for_set", "x_folder_number")) {
            val case = byName(name)
            assertTrue(case.expected.containsKey("decodeError"), name)
            assertFailsWith<IllegalArgumentException>(name) { read(case.input) }
            check(case)
        }
    }

    @Test
    fun anUnknownKeyIsIgnoredAndNullAndObjectValuesCountAsUnset() {
        for (name in listOf("x_unknown_key_ignored", "x_unknown_key_mistyped_like_known", "x_null_known", "x_object_known")) {
            val case = byName(name)
            assertTrue(case.expected.containsKey("config"), name)
            check(case)
        }
    }

    @Test
    fun theFourSupportListsAreDeduplicated() {
        check(byName("x_set_duplicates_and_order"))
    }

    @Test
    fun declaredKeyTypesEqualTheOriginalSchema() {
        val expected = File(PrefsFixtures.root, "core/testdata/prefs_cases/schema.expected.json")
            .let { Json.parseToJsonElement(it.readText()).jsonObject }
            .mapValues { it.value.jsonPrimitive.content }
        val actual = HostBattleConfig.prefTypes.mapValues { it.value.name }
        assertEquals(expected.toSortedMap(), actual.toSortedMap())
    }

    @Test
    fun everyGoldenInputIsAcceptedByTheStrictReaderAndMatchesItsGoldenFile() {
        val inputs = File(PrefsFixtures.root, "core/testdata/fga").listFiles { f -> f.name.endsWith(".fga.json") }!!.sortedBy { it.name }
        assertEquals(6, inputs.size)
        for (input in inputs) {
            val name = input.name.removeSuffix(".fga.json")
            val golden = File(PrefsFixtures.root, "core/testdata/golden/prefs/$name.json").readText()
            val actual = GoldenJson.write(GoldenPrefs.export(input.readText()))
            assertEquals(golden.replace("\r\n", "\n"), actual, name)
        }
    }
}
