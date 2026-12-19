package org.openparentalguard.agent.remote

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.openparentalguard.agent.sync.RemoteNode

/**
 * Live tailnet spike: joins with an auth key pushed to the app's external files
 * dir, then optionally probes the dashboard address. Keeps the node state after
 * the run because the auth key may be single use.
 */
@RunWith(AndroidJUnit4::class)
class RemoteNodeTest {
    @Test
    fun joinsTailnetAndReachesDashboard() {
        val instr = InstrumentationRegistry.getInstrumentation()
        val context = instr.targetContext
        val keyFile = File(context.getExternalFilesDir(null), "ts-authkey")
        assumeTrue("push ts-authkey to ${keyFile.path}", keyFile.isFile)
        val key = keyFile.readText().trim()
        val pssBefore = pssKb()

        val started = System.currentTimeMillis()
        assertTrue("node did not start", RemoteNode.start(context, key, "pagari-emulator"))
        val status = RemoteNode.status()
        val joinMs = System.currentTimeMillis() - started
        println("REMOTE_STATUS=$status JOIN_MS=$joinMs")
        assertTrue("not online: $status", status.startsWith("Running"))

        val addr = InstrumentationRegistry.getArguments().getString("dashboard_addr")
        if (addr != null) {
            val peer = RemoteNode.probe(addr)
            println("REMOTE_PROBE=$addr peer=$peer")
            assertNotNull("dashboard unreachable at $addr", peer)
        }
        println("REMOTE_PSS_KB before=$pssBefore after=${pssKb()}")

        // A single-use key must not be required once state exists.
        RemoteNode.stop()
        val restarted = RemoteNode.start(context, "", "pagari-emulator")
        val restartStatus = RemoteNode.status()
        println("REMOTE_RESTART=$restarted status=$restartStatus")
        assertTrue("node did not restart from stored state", restarted)
        assertTrue("restart not online: $restartStatus", restartStatus.startsWith("Running"))
    }

    private fun pssKb(): Int {
        val info = android.os.Debug.MemoryInfo()
        android.os.Debug.getMemoryInfo(info)
        return info.totalPss
    }
}
