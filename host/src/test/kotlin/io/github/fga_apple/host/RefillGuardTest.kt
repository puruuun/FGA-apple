package io.github.fga_apple.host

import io.github.fga_apple.host.prefs.HostPreferences
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertTrue

class RefillGuardTest {
    private fun decide(
        resources: List<String>,
        selected: String = "Copper",
        copper: String = "5",
        allow: Boolean = true,
        limit: String? = null
    ): RefillDecision {
        val stored = buildMap<String, JsonElement> {
            put("refill_resource_x", JsonArray(resources.map(::JsonPrimitive)))
            put("selected_apple", JsonPrimitive(selected))
            put("copperApple", JsonPrimitive(copper))
            put("goldApple", JsonPrimitive("9"))
            if (limit != null) {
                put("should_limit_runs", JsonPrimitive(true))
                put("limit_runs", JsonPrimitive(limit))
            }
        }
        val prefs = HostPreferences(JsonObject(mapOf("perServer" to JsonObject(stored))))
        return RefillGuard.decide(prefs.selectedServerConfigPref, allow)
    }

    @Test
    fun emptyResourcesProceedSilentlyWithOrWithoutFlag() {
        assertEquals(RefillDecision.Proceed(emptyList()), decide(emptyList(), allow = false))
        assertEquals(RefillDecision.Proceed(emptyList()), decide(emptyList(), allow = true))
    }

    @Test
    fun copperWithoutAllowRefillIsRefused() {
        val d = decide(listOf("Copper"), allow = false)
        assertIs<RefillDecision.Refuse>(d)
        assertTrue(d.lines.single().contains("--allow-refill"))
    }

    @Test
    fun copperWithAllowRefillProceedsAndPrintsTheMostItMaySpend() {
        assertEquals(
            RefillDecision.Proceed(listOf("구리 사과 최대 사용량: 7개 (읽은 보유량), 실행 횟수 제한: 3회")),
            decide(listOf("Copper"), copper = "7", limit = "3")
        )
    }

    @Test
    fun copperWithoutRunLimitSaysNone() {
        assertEquals(
            RefillDecision.Proceed(listOf("구리 사과 최대 사용량: 7개 (읽은 보유량), 실행 횟수 제한: 없음")),
            decide(listOf("Copper"), copper = "7")
        )
    }

    @Test
    fun copperCountZeroPrintsZero() {
        assertEquals(
            RefillDecision.Proceed(listOf("구리 사과 최대 사용량: 0개 (읽은 보유량), 실행 횟수 제한: 없음")),
            decide(listOf("Copper"), copper = "0")
        )
    }

    @Test
    fun copperAndGoldIsRefusedNamingBoth() {
        val d = decide(listOf("Copper", "Gold"))
        assertIs<RefillDecision.Refuse>(d)
        assertTrue(d.lines.single().contains("[Copper, Gold]"), d.lines.single())
    }

    @Test
    fun goldAloneIsRefusedEvenWithAllowRefill() {
        val d = decide(listOf("Gold"), selected = "Gold")
        assertIs<RefillDecision.Refuse>(d)
        assertTrue(d.lines.single().contains("[Gold]"), d.lines.single())
    }

    @Test
    fun sqAloneIsRefusedEvenWithAllowRefill() {
        val d = decide(listOf("SQ"), selected = "SQ")
        assertIs<RefillDecision.Refuse>(d)
        assertTrue(d.lines.single().contains("[SQ]"), d.lines.single())
    }

    @Test
    fun copperResourcesWithGoldSelectedIsRefused() {
        val d = decide(listOf("Copper"), selected = "Gold")
        assertIs<RefillDecision.Refuse>(d)
        assertTrue(d.lines.single().contains("Gold"), d.lines.single())
    }
}
