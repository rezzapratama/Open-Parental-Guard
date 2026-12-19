package org.openparentalguard.agent.sync

import android.content.Context
import android.util.Log
import java.io.File
import tsnetshim.Tsnetshim

private const val TAG = "RemoteNode"

/**
 * One embedded Tailscale node for the optional remote transport, through the
 * Go shim. tsnet uses a fake TUN, so this never takes the single VpnService
 * slot the web filter holds. The node runs only while the remote capability
 * asks for it; when off, no socket and no goroutine exist.
 */
object RemoteNode {
    private var handle = 0L

    fun stateDir(context: Context): File = File(context.noBackupFilesDir, "remote-node")

    /** True once a join stored node state; the auth key is then not needed. */
    fun hasState(context: Context): Boolean = stateDir(context).list()?.isNotEmpty() == true

    /** Brings the node up. The auth key is passed to tsnet and never logged. */
    @Synchronized
    fun start(context: Context, authKey: String, hostname: String, controlUrl: String = ""): Boolean {
        if (handle != 0L) return true
        val dir = stateDir(context)
        dir.mkdirs()
        return try {
            Tsnetshim.setNetworkUp(NetworkState.isOnline(context))
            handle = Tsnetshim.start(dir.absolutePath, authKey, hostname, controlUrl)
            Log.i(TAG, "tailnet node up")
            true
        } catch (e: Exception) {
            Log.w(TAG, "tailnet start failed: ${e.message}")
            false
        }
    }

    /** Content-free line: backend state and tailnet addresses. */
    @Synchronized
    fun status(): String = if (handle == 0L) "off" else Tsnetshim.status(handle)

    /** Opens one TCP connection through the tailnet and returns the peer address. */
    @Synchronized
    fun probe(address: String): String? =
        if (handle == 0L) null
        else try {
            Tsnetshim.probe(handle, address)
        } catch (e: Exception) {
            Log.w(TAG, "probe failed: ${e.message}")
            null
        }

    @Synchronized
    fun stop() {
        if (handle == 0L) return
        try {
            Tsnetshim.stop(handle)
        } catch (e: Exception) {
            Log.w(TAG, "tailnet stop failed: ${e.message}")
        }
        handle = 0L
    }

    /**
     * Unpair: stop the node and delete its state. Revoking the node in the
     * tailnet stays with the parent, who owns the admin console.
     */
    @Synchronized
    fun clear(context: Context) {
        stop()
        stateDir(context).deleteRecursively()
    }
}
