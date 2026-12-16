package org.openparentalguard.agent.sync

/**
 * Decides when the embedded tailnet node runs (M4 policy): off while remote is
 * disabled, on when the LAN path keeps failing or urgent work waits, asleep
 * after idle. Hysteresis stops one lost packet from waking the radio, and a
 * failed start backs off instead of retrying every tick.
 *
 * Pure state machine: no Android types and an injected clock, so the timing
 * rules are unit-tested on the JVM.
 */
class RemoteSupervisor(
    private val nowMs: () -> Long = System::currentTimeMillis,
    private val lanFailureThreshold: Int = 2,
    private val idleTimeoutMs: Long = 5 * 60_000L,
    private val backoffMs: LongArray = longArrayOf(30_000L, 60_000L, 300_000L),
) {
    enum class Action { NONE, START, STOP }

    /** True while the node is up or was just asked to start. */
    var isUp: Boolean = false
        private set

    private var lanFailures = 0
    private var retryAt = 0L
    private var backoffIndex = 0
    private var lastNeedAt = 0L

    fun lanSucceeded() {
        lanFailures = 0
    }

    fun lanFailed() {
        if (lanFailures < lanFailureThreshold) lanFailures++
    }

    /** Remote traffic worked: keep the node awake through the idle window. */
    fun remoteTrafficOk() {
        lastNeedAt = nowMs()
    }

    /**
     * One decision per sync tick. [nodeRunning] reconciles with the real node
     * (it may have died outside this machine). [urgent] is SOS or queued
     * alerts; it starts the node at once, whatever the LAN state. [online] is
     * Android connectivity: no transport can work offline, so the node stops.
     */
    fun tick(enabled: Boolean, urgent: Boolean, online: Boolean, nodeRunning: Boolean): Action {
        val now = nowMs()
        isUp = nodeRunning
        if (!enabled) {
            val wasUp = isUp
            reset()
            return if (wasUp) Action.STOP else Action.NONE
        }
        if (!online) {
            if (nodeRunning) {
                isUp = false
                return Action.STOP
            }
            return Action.NONE
        }
        val need = urgent || lanFailures >= lanFailureThreshold
        if (need) lastNeedAt = now
        if (!nodeRunning) {
            if (!need || now < retryAt) return Action.NONE
            return Action.START
        }
        if (!need && now - lastNeedAt >= idleTimeoutMs) {
            isUp = false
            return Action.STOP
        }
        return Action.NONE
    }

    /** Result of a START action. A failure waits one backoff step. */
    fun onStartResult(started: Boolean) {
        isUp = started
        if (started) {
            backoffIndex = 0
            retryAt = 0
        } else {
            retryAt = nowMs() + backoffMs[minOf(backoffIndex, backoffMs.lastIndex)]
            backoffIndex++
        }
    }

    fun reset() {
        isUp = false
        lanFailures = 0
        retryAt = 0
        backoffIndex = 0
        lastNeedAt = 0
    }
}
