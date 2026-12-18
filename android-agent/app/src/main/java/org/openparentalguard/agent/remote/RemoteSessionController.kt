package org.openparentalguard.agent.remote

/**
 * Batas waktu dan siklus hidup sesi kamera, mikrofon, atau layar.
 *
 * Murni Kotlin tanpa tipe Android dan dengan jam yang disuntikkan, sehingga
 * aturan waktu diuji di JVM. Eksekusi media ada di shim.
 */
class RemoteSessionController(
    private val nowMs: () -> Long = System::currentTimeMillis,
    private val maxMs: Long = MAX_MS,
    private val onLog: (RemoteSessionLog) -> Unit = {},
) {
    enum class Kind { CAMERA_FRONT, CAMERA_BACK, MICROPHONE, SCREEN }

    enum class Outcome { COMPLETED, TIMED_OUT, PERMISSION_REVOKED, DENIED }

    data class RemoteSessionLog(
        val id: String,
        val kind: Kind,
        val startedAtMs: Long,
        val endedAtMs: Long,
        val outcome: Outcome,
        val bytes: Long,
    ) {
        val durationMs: Long get() = (endedAtMs - startedAtMs).coerceAtLeast(0)
    }

    private data class Active(
        val id: String,
        val kind: Kind,
        val startedAtMs: Long,
        val expiresAtMs: Long,
    )

    private var active: Active? = null

    /** Catatan sesi terakhir; tetap ada setelah sesi berakhir. */
    var lastLog: RemoteSessionLog? = null
        private set

    val isActive: Boolean get() = active != null

    /**
     * Memulai sesi. [credentialOk] berasal dari permintaan dashboard yang
     * terautentikasi, [consentActive] dari persetujuan wali yang tercatat.
     */
    fun start(
        id: String,
        kind: Kind,
        requestedMs: Long = 0,
        credentialOk: Boolean,
        consentActive: Boolean,
    ): Boolean {
        if (active != null) return false
        if (!credentialOk || !consentActive) {
            lastLog = RemoteSessionLog(id, kind, nowMs(), nowMs(), Outcome.DENIED, 0)
            onLog(lastLog!!)
            return false
        }
        if (id.isEmpty() || id.length > MAX_ID || !id.all { it.isLetterOrDigit() || it == '-' || it == '_' }) {
            return false
        }
        val now = nowMs()
        val duration = if (requestedMs <= 0) maxMs else requestedMs.coerceAtMost(maxMs)
        active = Active(id, kind, now, now + duration)
        return true
    }

    /**
     * Satu pemeriksaan berkala. Menutup sesi saat izin dicabut atau waktu habis.
     */
    fun tick(permissionActive: Boolean): RemoteSessionLog? {
        val session = active ?: return lastLog
        val now = nowMs()
        return when {
            !permissionActive -> end(now, Outcome.PERMISSION_REVOKED, 0)
            now >= session.expiresAtMs -> end(session.expiresAtMs, Outcome.TIMED_OUT, 0)
            else -> null
        }
    }

    /** Menutup sesi setelah media selesai; [bytes] adalah ukuran hasil. */
    fun finish(bytes: Long): RemoteSessionLog? = end(nowMs(), Outcome.COMPLETED, bytes)

    private fun end(now: Long, outcome: Outcome, bytes: Long): RemoteSessionLog? {
        val session = active ?: return lastLog
        active = null
        val ended = now.coerceIn(session.startedAtMs, session.expiresAtMs)
        val log = RemoteSessionLog(session.id, session.kind, session.startedAtMs, ended, outcome, bytes)
        lastLog = log
        onLog(log)
        return log
    }

    companion object {
        const val MAX_MS: Long = 5 * 60_000L
        private const val MAX_ID = 64
    }
}
