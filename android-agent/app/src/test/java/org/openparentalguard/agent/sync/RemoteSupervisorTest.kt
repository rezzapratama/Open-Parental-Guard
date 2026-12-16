package org.openparentalguard.agent.sync

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class RemoteSupervisorTest {
    private var now = 1_000_000L
    private val sup = RemoteSupervisor(nowMs = { now }, idleTimeoutMs = 60_000L)

    @Test fun `disabled never starts`() {
        repeat(5) { sup.lanFailed() }
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(enabled = false, urgent = true, online = true, nodeRunning = false))
        assertFalse(sup.isUp)
    }

    @Test fun `disabled stops a running node`() {
        assertTrue(sup.tick(false, false, true, true) == RemoteSupervisor.Action.STOP)
        assertFalse(sup.isUp)
    }

    @Test fun `one lan failure does not start, two do`() {
        sup.lanFailed()
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, false, true, false))
        sup.lanFailed()
        assertEquals(RemoteSupervisor.Action.START, sup.tick(true, false, true, false))
    }

    @Test fun `lan success resets the failure count`() {
        sup.lanFailed()
        sup.lanSucceeded()
        sup.lanFailed()
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, false, true, false))
    }

    @Test fun `urgent starts at once even with lan fine`() {
        assertEquals(RemoteSupervisor.Action.START, sup.tick(true, true, true, false))
    }

    @Test fun `failed start backs off before retrying`() {
        assertEquals(RemoteSupervisor.Action.START, sup.tick(true, true, true, false))
        sup.onStartResult(false)
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, true, true, false))
        now += 30_000
        assertEquals(RemoteSupervisor.Action.START, sup.tick(true, true, true, false))
        sup.onStartResult(false)
        now += 30_000
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, true, true, false))
        now += 30_000
        assertEquals(RemoteSupervisor.Action.START, sup.tick(true, true, true, false))
    }

    @Test fun `success resets the backoff`() {
        sup.tick(true, true, true, false)
        sup.onStartResult(false)
        now += 30_000
        sup.tick(true, true, true, false)
        sup.onStartResult(true)
        assertTrue(sup.isUp)
        now += 1
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, true, true, true))
    }

    @Test fun `idle stops after timeout once the need ends`() {
        sup.lanFailed(); sup.lanFailed()
        sup.tick(true, false, true, false)
        sup.onStartResult(true)
        now += 10_000
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, false, true, true))
        sup.lanSucceeded()
        now += 30_000
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, false, true, true))
        now += 30_000
        assertEquals(RemoteSupervisor.Action.STOP, sup.tick(true, false, true, true))
        assertFalse(sup.isUp)
    }

    @Test fun `remote traffic extends the idle window`() {
        sup.lanFailed(); sup.lanFailed()
        sup.tick(true, false, true, false)
        sup.onStartResult(true)
        sup.lanSucceeded()
        now += 50_000
        sup.remoteTrafficOk()
        now += 30_000
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, false, true, true))
        now += 30_000
        assertEquals(RemoteSupervisor.Action.STOP, sup.tick(true, false, true, true))
    }

    @Test fun `external stop is seen and restarted while the need lasts`() {
        sup.lanFailed(); sup.lanFailed()
        sup.tick(true, false, true, false)
        sup.onStartResult(true)
        now += 1
        assertEquals(RemoteSupervisor.Action.START, sup.tick(true, false, true, false))
    }

    @Test fun `offline starts nothing`() {
        repeat(5) { sup.lanFailed() }
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, true, online = false, nodeRunning = false))
    }

    @Test fun `offline stops a running node at once`() {
        sup.tick(true, true, true, false)
        sup.onStartResult(true)
        assertEquals(RemoteSupervisor.Action.STOP, sup.tick(true, true, online = false, nodeRunning = true))
        assertFalse(sup.isUp)
    }

    @Test fun `reset drops every state`() {
        sup.lanFailed(); sup.lanFailed()
        sup.tick(true, false, true, false)
        sup.onStartResult(true)
        sup.reset()
        assertFalse(sup.isUp)
        assertEquals(RemoteSupervisor.Action.NONE, sup.tick(true, false, true, false))
    }
}
