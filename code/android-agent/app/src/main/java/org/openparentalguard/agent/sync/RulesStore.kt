package org.openparentalguard.agent.sync

import android.content.Context
import android.util.Log
import uniffi.opg_core.FamilyRules
import uniffi.opg_core.PolicyEngine
import uniffi.opg_core.PolicyException
import uniffi.opg_core.RecordInput
import uniffi.opg_core.RecordKind
import uniffi.opg_core.Storage
import uniffi.opg_core.StorageException
import uniffi.opg_core.Zone

/**
 * Holder shared between SyncClient (writer) and the enforcing services
 * (readers). The Rust [PolicyEngine] is the single source of rules; every
 * getter reads its snapshot. Refreshed from the dashboard every poll cycle;
 * SyncClient also keeps the last rules it pulled, so they apply from start-up
 * even while the dashboard is out of reach.
 */
object RulesStore {
    @Volatile private var engine: PolicyEngine? = null

    /** The shared engine, or null before any rules were accepted. */
    val policy: PolicyEngine? get() = engine

    fun rules(): FamilyRules? = engine?.rules()

    /** Mode senyap dari aturan terakhir; indikator OS tidak pernah disembunyikan. */
    val silentMode: Boolean get() = engine?.rules()?.silentMode ?: false

    /** Consent bukti obrolan AI dari aturan terakhir. */
    val chatEvidenceConsent: Boolean get() = engine?.rules()?.chatEvidenceConsent ?: false

    /** Waktu cut-off hapus bukti obrolan dari orang tua; 0 berarti tidak ada. */
    val chatEvidenceWipeBeforeMs: ULong get() = engine?.rules()?.chatEvidenceWipeBeforeMs ?: 0uL

    /** Opsi orang tua untuk menampilkan isi pesan atas permintaan. */
    val messageContentConsent: Boolean get() = engine?.rules()?.messageContentConsent ?: false

    /** Opsi orang tua untuk sesi kamera, mikrofon, atau layar. */
    val remoteSessionConsent: Boolean get() = engine?.rules()?.remoteSessionConsent ?: false

    /** Permintaan sesi remote yang belum dijawab, dari aturan terakhir. */
    @Volatile
    var remoteRequest: RemoteRequest? = null
        private set

    @Volatile
    private var answeredRemoteId: String? = null

    /** Menandai sesi remote selesai agar tidak diulang sebelum dashboard menghapusnya. */
    fun markRemoteAnswered(id: String) {
        answeredRemoteId = id
        remoteRequest = null
    }

    /** Permintaan isi pesan yang belum dijawab, dari aturan terakhir. */
    @Volatile
    var contentRequest: PendingContentRequest? = null
        private set

    /** Id permintaan yang sudah dijawab; mencegah jawaban ganda sebelum dashboard menghapusnya. */
    @Volatile
    private var answeredRequestId: String? = null

    /** Menandai permintaan selesai agar tidak dijawab dua kali. */
    fun markContentAnswered(id: String) {
        answeredRequestId = id
        contentRequest = null
    }

    /** Store lokal terenkripsi yang sama dengan aturan, untuk modul lain. */
    fun sharedStorage(context: Context): Storage? = store(context)

    /** Zones from the last accepted /rules payload; evaluated locally per fix. */
    @Volatile
    var zones: List<Zone> = emptyList()
        private set

    /** SMS fallback number for SOS; empty when the parent set none. */
    @Volatile
    var emergencyContact: String = ""
        private set

    /**
     * Replaces every rule atomically. Returns false on an invalid payload;
     * the last good rules stay. Callers write the cache only after true.
     */
    @Synchronized
    fun replace(json: String): Boolean {
        val target = engine ?: PolicyEngine().also { engine = it }
        return try {
            target.replaceRulesJson(json)
            zones = SyncProtocol.parseZones(json)
            emergencyContact = SyncProtocol.parseEmergencyContact(json)
            val request = SyncProtocol.parseContentRequest(json)
            contentRequest = if (request != null && request.id != answeredRequestId) request else null
            val remote = SyncProtocol.parseRemoteRequest(json)
            remoteRequest = if (remote != null && remote.id != answeredRemoteId) remote else null
            true
        } catch (e: PolicyException) {
            false
        }
    }

    /** Empties the rules after the parent unpaired this phone. */
    @Synchronized
    fun clear() {
        engine?.clear()
        zones = emptyList()
        emergencyContact = ""
        contentRequest = null
        remoteRequest = null
    }

    private const val RECORD_ID = "android:rules"
    private const val DEVICE_ID = "android"
    private const val RULES_CACHE = "rules_cache"
    private const val CACHED_RULES = "rules_json"
    private const val TAG = "RulesStore"

    @Volatile private var storage: Storage? = null

    /** Opens the local store once and moves the old prefs cache into it. */
    @Synchronized
    private fun store(context: Context): Storage? {
        storage?.let { return it }
        return try {
            val db = StorageKey.databasePath(context)
            db.parentFile?.mkdirs()
            val opened = Storage.open(db.absolutePath, StorageKey.loadOrCreate(context))
            storage = opened
            migrateCache(context, opened)
            opened
        } catch (e: Exception) {
            Log.w(TAG, "Local storage unavailable; rules stay in memory", e)
            null
        }
    }

    private fun migrateCache(context: Context, store: Storage) {
        val prefs = context.getSharedPreferences(RULES_CACHE, Context.MODE_PRIVATE)
        val json = prefs.getString(CACHED_RULES, null) ?: return
        if (write(store, json)) prefs.edit().clear().apply()
    }

    private fun write(store: Storage, json: String): Boolean {
        val record = RecordInput(
            RECORD_ID,
            RecordKind.EVENT,
            DEVICE_ID,
            System.currentTimeMillis().toULong(),
            json,
        )
        return try {
            if (store.query(RecordKind.EVENT, 0uL, ULong.MAX_VALUE, 1000u, 0u)
                    .any { it.id == RECORD_ID }
            ) {
                store.update(record)
            } else {
                store.append(record)
            }
            true
        } catch (e: StorageException) {
            Log.w(TAG, "Could not save rules", e)
            false
        }
    }

    /** The last accepted rules, or null on first run. */
    fun loadRules(context: Context): String? {
        val store = store(context) ?: return null
        return try {
            store.query(RecordKind.EVENT, 0uL, ULong.MAX_VALUE, 1000u, 0u)
                .firstOrNull { it.id == RECORD_ID }
                ?.payloadJson
        } catch (e: StorageException) {
            Log.w(TAG, "Could not read saved rules", e)
            null
        }
    }

    /** Saves rules the engine already accepted. */
    fun saveRules(context: Context, json: String): Boolean {
        val store = store(context) ?: return false
        return write(store, json)
    }

    /** Drops the database and its wrapped key (unpair). */
    fun wipe(context: Context) {
        storage = null
        StorageKey.clear(context)
    }

    val blockedPackages: Set<String> get() = rules()?.blockedPackages?.toSet() ?: emptySet()

    /** Package -> allowed minutes of foreground use per day. Enforced against
     *  today's UsageStats; exceeding the budget blocks the app like a block-list hit. */
    val timeLimits: Map<String, Int>
        get() = rules()?.timeLimits?.mapValues { (_, minutes) ->
            if (minutes > Int.MAX_VALUE.toUInt()) Int.MAX_VALUE else minutes.toInt()
        } ?: emptyMap()

    /** Domains (and their subdomains) to block in supported browsers. */
    val blockedDomains: Set<String> get() = rules()?.blockedDomains?.toSet() ?: emptySet()

    /** Pengecualian sementara dari orang tua: aplikasi diizinkan sampai kedaluwarsa. */
    val appExceptions: List<uniffi.opg_core.TemporaryException>
        get() = rules()?.appExceptions ?: emptyList()

    /** Words and phrases to alert the parent about when typed, on screen, or in an SMS. */
    val keywords: Set<String>
        get() = Consent.keywords(rules()?.keywords?.toSet() ?: emptySet(), capabilities)

    /** sec2: what the parent turned on; gates location, comms and keyword collection. */
    val capabilities: Capabilities
        get() = rules()?.capabilities?.let {
            Capabilities(location = it.location, comms = it.comms, keywords = it.keywords, web = it.web, webHistory = it.webHistory, notifications = it.notifications)
        } ?: Capabilities()

    /** False until rules are known (pulled, or loaded from the last pull): until then empty sets mean "unknown". */
    @Volatile var rulesLoaded: Boolean = false

    @Volatile var lastForegroundPackage: String? = null
}

/** Maps the device clock's day to the weekday the policy engine expects. */
internal fun weekdayOf(day: java.time.DayOfWeek): uniffi.opg_core.Weekday = when (day) {
    java.time.DayOfWeek.MONDAY -> uniffi.opg_core.Weekday.MON
    java.time.DayOfWeek.TUESDAY -> uniffi.opg_core.Weekday.TUE
    java.time.DayOfWeek.WEDNESDAY -> uniffi.opg_core.Weekday.WED
    java.time.DayOfWeek.THURSDAY -> uniffi.opg_core.Weekday.THU
    java.time.DayOfWeek.FRIDAY -> uniffi.opg_core.Weekday.FRI
    java.time.DayOfWeek.SATURDAY -> uniffi.opg_core.Weekday.SAT
    java.time.DayOfWeek.SUNDAY -> uniffi.opg_core.Weekday.SUN
}
