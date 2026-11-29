package io.github.fga_apple.host.prefs

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertTrue

class GlobalPrefsReaderTest {
    private class Case(val name: String, val stored: JsonObject, val refused: Boolean, val expected: Map<String, Any?>)

    private companion object {
        val cases: List<Case> = PrefsFixtures.cases("global_cases.json").map {
            Case(
                it.getValue("name").jsonPrimitive.content,
                it.getValue("stored").jsonObject,
                it.getValue("refused").jsonPrimitive.content.toBoolean(),
                PrefsFixtures.toAny(it.getValue("expected")) as Map<String, Any?>
            )
        }

        fun byName(name: String): Case = cases.first { it.name == name }

        fun load(stored: JsonObject) = HostPreferences(JsonObject(mapOf("global" to stored)))

        fun check(case: Case) {
            if (case.refused) {
                assertFailsWith<IllegalArgumentException>(case.name) { load(case.stored) }
            } else {
                assertEquals(
                    PrefsFixtures.canonical(case.expected),
                    PrefsFixtures.canonical(PrefsFixtures.evalGlobal(load(case.stored))),
                    case.name
                )
            }
        }
    }

    @Test
    fun everyCaseReadsLikeTheOriginal() {
        assertTrue(cases.size >= 20, "${cases.size}")
        cases.forEach(::check)
    }

    @Test
    fun theBoostItemIsAStringStoredNumber() {
        for (name in listOf("boost_item_string", "boost_item_space", "boost_item_decimal", "boost_item_range", "boost_item_negative")) {
            assertTrue(!byName(name).refused, name)
            check(byName(name))
        }
        assertTrue(byName("boost_item_number").refused)
        check(byName("boost_item_number"))
    }

    @Test
    fun mistypedGlobalKeysAreRefused() {
        for (name in listOf("int_as_string", "int_as_float", "bool_as_string", "script_mode_number")) {
            assertTrue(byName(name).refused, name)
            check(byName(name))
        }
    }

    @Test
    fun declaredKeyTypesEqualTheOriginalSchema() {
        val original = PrefsFixtures.resource("schemas.json").jsonObject.getValue("global").jsonObject
            .mapValues { it.value.jsonPrimitive.content }
        for ((key, type) in HostGlobalPrefs.prefTypes) {
            assertEquals(original[key], type.name, key)
        }
        assertTrue(HostGlobalPrefs.prefTypes.size > 40)
    }
}
