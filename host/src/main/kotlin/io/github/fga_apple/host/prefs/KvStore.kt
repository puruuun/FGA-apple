package io.github.fga_apple.host.prefs

import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

enum class PrefType {
    String,
    Int,
    Boolean,
    StringSet
}

interface Pref<T> : ReadWriteProperty<Any?, T> {
    val key: String
    fun get(): T
    fun set(value: T)

    override fun getValue(thisRef: Any?, property: KProperty<*>): T = get()
    override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) = set(value)
}

class KvStore private constructor(private val schemaOnly: Boolean) {
    constructor() : this(false)

    companion object {
        fun schemaOnly() = KvStore(true)
    }

    private val values = LinkedHashMap<String, Any>()
    private val declared = LinkedHashMap<String, PrefType>()

    val types: Map<String, PrefType> get() = declared

    fun putAll(map: Map<String, *>) {
        for ((key, value) in map) {
            when (value) {
                is String -> values[key] = value
                is Int -> values[key] = value
                is Boolean -> values[key] = value
                is Collection<*> -> values[key] = value.map { it.toString() }.toCollection(LinkedHashSet())
            }
        }
    }

    fun export(): Map<String, Any> = LinkedHashMap(values)

    private fun <T> pref(key: String, type: PrefType, read: () -> T, write: (T) -> Unit): Pref<T> {
        declared[key] = type
        return object : Pref<T> {
            override val key = key
            override fun get(): T = read()
            override fun set(value: T) {
                if (!schemaOnly) write(value)
            }
        }
    }

    fun int(key: String, default: Int = 0): Pref<Int> = pref(
        key, PrefType.Int,
        { if (schemaOnly) default else values[key] as? Int ?: default },
        { values[key] = it }
    )

    fun bool(key: String, default: Boolean = false): Pref<Boolean> = pref(
        key, PrefType.Boolean,
        { if (schemaOnly) default else values[key] as? Boolean ?: default },
        { values[key] = it }
    )

    fun string(key: String, default: String = ""): Pref<String> = pref(
        key, PrefType.String,
        { if (schemaOnly) default else values[key] as? String ?: default },
        { values[key] = it }
    )

    fun <T> serialized(key: String, default: T, deserialize: (String) -> T, serialize: (T) -> String): Pref<T> = pref(
        key, PrefType.String,
        {
            val stored = if (schemaOnly) null else values[key] as? String
            if (stored == null) default else deserialize(stored)
        },
        { values[key] = serialize(it) }
    )

    fun stringAsInt(key: String, default: Int = 0): Pref<Int> = serialized(
        key, default, { it.toIntOrNull() ?: default }, { it.toString() }
    )

    inline fun <reified E : Enum<E>> enum(key: String, default: E): Pref<E> = serialized(
        key, default,
        { name -> try { enumValueOf<E>(name) } catch (e: Exception) { default } },
        { it.name }
    )

    fun stringSet(key: String): Pref<Set<String>> = pref(
        key, PrefType.StringSet,
        {
            val stored = if (schemaOnly) null else values[key] as? Set<*>
            stored?.filterIsInstance<String>()?.toCollection(LinkedHashSet()) ?: emptySet()
        },
        { values[key] = LinkedHashSet(it) }
    )
}
