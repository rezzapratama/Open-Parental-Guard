package org.openparentalguard.agent.remote

import android.os.Build
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.openparentalguard.agent.pairing.PairingClient
import org.openparentalguard.agent.pairing.PairingResult
import org.openparentalguard.agent.sync.RemoteKeyStore
import org.openparentalguard.agent.sync.RemoteNode

/**
 * Live chain: the real dashboard pairing server (cargo test
 * live_remote_pairing_server) hands over the remote path, the phone stores the
 * auth key through the Keystore, joins the tailnet, and probes the dashboard.
 * Run with: am instrument -e live 1 -e dashboard_addr <host:port>
 */
@RunWith(AndroidJUnit4::class)
class RemotePairingLiveTest {
    @Test
    fun pairingProvisionsRemotePathAndNodeReachesDashboard() {
        val instr = InstrumentationRegistry.getInstrumentation()
        val args = InstrumentationRegistry.getArguments()
        assumeTrue("run with -e live 1", args.getString("live") == "1")
        val dashboard = args.getString("dashboard_addr")
        assumeTrue("run with -e dashboard_addr <host:port>", dashboard != null)
        val context = instr.targetContext
        RemoteNode.clear(context)
        RemoteKeyStore.clear(context)

        val latch = CountDownLatch(1)
        var result: PairingResult? = null
        PairingClient.pair("10.0.2.2", "48219", "000000", Build.MODEL, null) {
            result = it
            latch.countDown()
        }
        assertTrue("pairing did not answer", latch.await(30, TimeUnit.SECONDS))
        val paired = result!!
        assertTrue("pairing failed: ${paired.message}", paired.success)
        assertEquals("100.74.182.24", paired.remoteHost)
        assertFalse("no auth key in the pairing response", paired.remoteAuthKey.isNullOrEmpty())

        RemoteKeyStore.save(context, paired.remoteAuthKey!!)
        assertNotNull("key not readable back", RemoteKeyStore.load(context))

        assertTrue("node did not start", RemoteNode.start(context, paired.remoteAuthKey!!, "pagari-emulator"))
        var status = RemoteNode.status()
        repeat(30) {
            if (!status.startsWith("Running")) {
                Thread.sleep(1000)
                status = RemoteNode.status()
            }
        }
        assertTrue("not online: $status", status.startsWith("Running"))

        val peer = RemoteNode.probe(dashboard!!)
        println("REMOTE_PROBE=$dashboard peer=$peer")
        assertNotNull("dashboard unreachable at $dashboard", peer)
        RemoteNode.clear(context)
    }
}
