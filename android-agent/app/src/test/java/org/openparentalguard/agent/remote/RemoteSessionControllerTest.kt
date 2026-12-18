package org.openparentalguard.agent.remote

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class RemoteSessionControllerTest {
    private var now = 1_000L
    private val logs = mutableListOf<RemoteSessionController.RemoteSessionLog>()
    private val controller = RemoteSessionController(
        nowMs = { now },
        maxMs = 60_000,
        onLog = { logs.add(it) },
    )

    @Test
    fun startNeedsCredentialAndConsent() {
        assertFalse(controller.start("s1", RemoteSessionController.Kind.CAMERA_FRONT, credentialOk = false, consentActive = true))
        assertEquals(RemoteSessionController.Outcome.DENIED, logs.last().outcome)
        assertFalse(controller.start("s1", RemoteSessionController.Kind.CAMERA_FRONT, credentialOk = true, consentActive = false))
        assertTrue(controller.start("s1", RemoteSessionController.Kind.CAMERA_FRONT, credentialOk = true, consentActive = true))
        assertTrue(controller.isActive)
    }

    @Test
    fun permissionRevokedEndsSession() {
        controller.start("s1", RemoteSessionController.Kind.MICROPHONE, credentialOk = true, consentActive = true)
        now += 2_000
        assertNull(controller.tick(permissionActive = true))
        val log = controller.tick(permissionActive = false)!!
        assertEquals(RemoteSessionController.Outcome.PERMISSION_REVOKED, log.outcome)
        assertEquals(2_000L, log.durationMs)
        assertFalse(controller.isActive)
    }

    @Test
    fun timeoutIsCappedAndLogged() {
        controller.start("s1", RemoteSessionController.Kind.SCREEN, requestedMs = Long.MAX_VALUE, credentialOk = true, consentActive = true)
        now += 59_999
        assertNull(controller.tick(permissionActive = true))
        now += 1
        val log = controller.tick(permissionActive = true)!!
        assertEquals(RemoteSessionController.Outcome.TIMED_OUT, log.outcome)
        assertEquals(60_000L, log.durationMs)
    }

    @Test
    fun finishRecordsBytes() {
        controller.start("s1", RemoteSessionController.Kind.CAMERA_BACK, credentialOk = true, consentActive = true)
        now += 1_500
        val log = controller.finish(4321)!!
        assertEquals(RemoteSessionController.Outcome.COMPLETED, log.outcome)
        assertEquals(4321L, log.bytes)
        assertEquals(1_500L, log.durationMs)
        assertEquals(log, controller.lastLog)
    }
}
