package io.github.fga_apple.host.prefs

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.longOrNull

object PrefFile {
    fun decode(text: String, schema: Map<String, PrefType>): Map<String, Any> =
        decode(Json.parseToJsonElement(text).jsonObject, schema)

    fun decode(rawObject: JsonObject, schema: Map<String, PrefType>): Map<String, Any> {
        val decoded = LinkedHashMap<String, Any>(rawObject.size)

        for ((key, element) in rawObject) {
            if (schema[key] == PrefType.StringSet && element is JsonArray) {
                if (!element.all { it is JsonPrimitive && it.isString }) {
                    throw IllegalArgumentException("Expected array of strings for '$key'")
                }
            }
            val value = element.toPrefValue() ?: continue
            decoded[key] = value
        }

        val validated = LinkedHashMap<String, Any>(decoded.size)
        for ((key, value) in decoded) {
            val expectedType = schema[key]
            validated[key] = if (expectedType != null) normalizeForType(key, value, expectedType) else value
        }
        return validated
    }

    fun store(rawObject: JsonObject, schema: Map<String, PrefType>): KvStore =
        KvStore().also { it.putAll(decode(rawObject, schema)) }

    private fun normalizeForType(key: String, value: Any, expectedType: PrefType): Any =
        when (expectedType) {
            PrefType.String -> value as? String
                ?: throw IllegalArgumentException("Expected String for '$key', got ${value::class.simpleName}")

            PrefType.Boolean -> value as? Boolean
                ?: throw IllegalArgumentException("Expected Boolean for '$key', got ${value::class.simpleName}")

            PrefType.Int -> when (value) {
                is Int -> value
                is Long -> {
                    if (value in Int.MIN_VALUE..Int.MAX_VALUE) value.toInt()
                    else throw IllegalArgumentException("Expected Int in range for '$key', got Long $value")
                }

                else -> throw IllegalArgumentException("Expected Int for '$key', got ${value::class.simpleName}")
            }

            PrefType.StringSet -> {
                if (value is Collection<*> && value.all { it is String }) value
                else throw IllegalArgumentException("Expected StringSet for '$key', got ${value::class.simpleName}")
            }
        }

    private fun JsonElement.toPrefValue(): Any? = when {
        this is JsonArray -> mapNotNull { (it as? JsonPrimitive)?.content }
        this !is JsonPrimitive || this is JsonNull -> null
        isString -> content
        else -> booleanOrNull ?: intOrNull ?: longOrNull ?: doubleOrNull
    }
}
