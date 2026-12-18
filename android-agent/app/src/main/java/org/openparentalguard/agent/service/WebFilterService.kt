package org.openparentalguard.agent.service

import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.ParcelFileDescriptor
import android.util.Log
import java.io.FileInputStream
import java.io.FileOutputStream
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import org.openparentalguard.agent.sync.BlockedCategories
import org.openparentalguard.agent.sync.DomainHistoryStore
import org.openparentalguard.agent.sync.RulesStore
import org.openparentalguard.agent.sync.WebFilterState
import uniffi.opg_core.dnsNxdomain
import uniffi.opg_core.dnsQuestion

private const val TAG = "WebFilter"
private const val ACTION_START = "org.openparentalguard.agent.WEB_FILTER_START"
private const val ACTION_STOP = "org.openparentalguard.agent.WEB_FILTER_STOP"
private const val VPN_ADDRESS = "10.111.0.1"
private const val VPN_DNS = "10.111.0.2"
private const val DNS_PORT = 53
private const val MAX_PACKET = 32767
private const val UDP_PROTOCOL = 17
private const val IPV4_HEADER = 20
private const val UDP_HEADER = 8
private const val RELAY_TIMEOUT_MS = 5000
private const val FALLBACK_DNS = "1.1.1.1"

/**
 * Local web filter without root. The TUN interface only routes our virtual DNS
 * address, so no TCP/UDP relay is needed: every packet here is a DNS query.
 * Queries for blocked names get NXDOMAIN; the rest are relayed to the network's
 * own resolver through a protected socket.
 *
 * Limits (see specs/005-web-filter-domain-history): DoH, QUIC, hardcoded
 * resolvers and IP literals bypass this. It never inspects payloads.
 */
class WebFilterService : VpnService() {
    @Volatile private var running = false
    private var tun: ParcelFileDescriptor? = null
    private var worker: Thread? = null
    private var upstream: InetAddress? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> stopFilter()
            ACTION_START, null -> startFilter()
            else -> Log.w(TAG, "Unknown action ${intent.action}")
        }
        // The sync loop restarts the filter when rules arrive; the system must not.
        return START_NOT_STICKY
    }

    override fun onRevoke() {
        // The parent (or the OS) revoked consent: drop the tunnel and say so.
        stopFilter()
        WebFilterState.set(WebFilterState.CONSENT_REVOKED)
        super.onRevoke()
    }

    private fun startFilter() {
        if (running) return
        if (VpnService.prepare(this) != null) {
            WebFilterState.set(WebFilterState.CONSENT_REVOKED)
            stopSelf()
            return
        }
        upstream = systemDns() ?: runCatching { InetAddress.getByName(FALLBACK_DNS) }.getOrNull()
        if (upstream == null) {
            WebFilterState.set(WebFilterState.PAUSED_OTHER_VPN)
            stopSelf()
            return
        }
        val descriptor = try {
            Builder()
                .setSession("Pagari Saja web filter")
                .addAddress(VPN_ADDRESS, 32)
                .addDnsServer(VPN_DNS)
                // Only DNS to our virtual resolver enters the tunnel; all other
                // traffic keeps its normal path, so there is no packet relay.
                .addRoute(VPN_DNS, 32)
                .establish()
        } catch (e: Exception) {
            // Another VPN holds the only slot, or the app lost the consent.
            Log.w(TAG, "Could not establish the tunnel", e)
            null
        }
        if (descriptor == null) {
            WebFilterState.set(WebFilterState.PAUSED_OTHER_VPN)
            stopSelf()
            return
        }
        tun = descriptor
        running = true
        isRunning = true
        WebFilterState.set(WebFilterState.ACTIVE)
        worker = Thread { loop(descriptor) }.apply {
            name = "web-filter"
            isDaemon = true
            start()
        }
    }

    private fun stopFilter() {
        running = false
        isRunning = false
        worker?.interrupt()
        worker = null
        tun?.close()
        tun = null
        WebFilterState.set(WebFilterState.OFF)
        stopSelf()
    }

    private fun loop(descriptor: ParcelFileDescriptor) {
        val input = FileInputStream(descriptor.fileDescriptor)
        val output = FileOutputStream(descriptor.fileDescriptor)
        val buffer = ByteArray(MAX_PACKET)
        try {
            while (running) {
                val length = input.read(buffer)
                if (length <= 0) continue
                val reply = handle(buffer.copyOf(length))
                if (reply != null) output.write(reply)
            }
        } catch (e: Exception) {
            if (running) Log.w(TAG, "Tunnel loop stopped", e)
        }
    }

    /** One DNS packet in, one DNS reply out (or none). */
    private fun handle(packet: ByteArray): ByteArray? {
        val query = parseUdpToDns(packet) ?: return null
        val question = dnsQuestion(query.payload)
        if (question == null) {
            // Not a DNS question we understand: relay untouched.
            return relay(query)?.let { buildUdpReply(query, it) }
        }
        // The parent turned history on or off; the store decides.
        DomainHistoryStore.record(this, question.name, System.currentTimeMillis())
        val blocked = RulesStore.policy
            ?.checkDomainWithList(question.name, RulesStore.blockedDomains.isNotEmpty())
            ?.blocked ?: true
        if (blocked) {
            BlockedCategories.record(this, "web_blocked")
            val reply = dnsNxdomain(query.payload) ?: return null
            return buildUdpReply(query, reply)
        }
        val reply = relay(query) ?: return null
        return buildUdpReply(query, reply)
    }

    private fun relay(query: UdpQuery): ByteArray? {
        val server = upstream ?: return null
        return try {
            DatagramSocket().use { socket ->
                // The relay socket must not enter our own tunnel.
                protect(socket)
                socket.soTimeout = RELAY_TIMEOUT_MS
                socket.send(DatagramPacket(query.payload, query.payload.size, InetSocketAddress(server, DNS_PORT)))
                val buffer = ByteArray(4096)
                val answer = DatagramPacket(buffer, buffer.size)
                socket.receive(answer)
                buffer.copyOf(answer.length)
            }
        } catch (e: Exception) {
            Log.w(TAG, "DNS relay failed", e)
            null
        }
    }

    /** The resolver of the real network, read before our tunnel exists. */
    private fun systemDns(): InetAddress? = try {
        val cm = getSystemService(Context.CONNECTIVITY_SERVICE) as android.net.ConnectivityManager
        cm.getLinkProperties(cm.activeNetwork)?.dnsServers?.firstOrNull()
    } catch (e: Exception) {
        Log.w(TAG, "No system resolver", e)
        null
    }

    private class UdpQuery(
        val srcIp: ByteArray,
        val dstIp: ByteArray,
        val srcPort: Int,
        val dstPort: Int,
        val payload: ByteArray,
    )

    /** Parses IPv4 + UDP to DNS; null for anything else. */
    private fun parseUdpToDns(packet: ByteArray): UdpQuery? {
        if (packet.size < IPV4_HEADER + UDP_HEADER) return null
        if ((packet[0].toInt() shr 4) and 0x0F != 4) return null
        val ihl = (packet[0].toInt() and 0x0F) * 4
        if (ihl < IPV4_HEADER || packet.size < ihl + UDP_HEADER) return null
        if (packet[9].toInt() and 0xFF != UDP_PROTOCOL) return null
        val total = ((packet[2].toInt() and 0xFF) shl 8) or (packet[3].toInt() and 0xFF)
        val end = minOf(if (total == 0) packet.size else total, packet.size)
        val dstPort = ((packet[ihl + 2].toInt() and 0xFF) shl 8) or (packet[ihl + 3].toInt() and 0xFF)
        if (dstPort != DNS_PORT) return null
        val udpLength = ((packet[ihl + 4].toInt() and 0xFF) shl 8) or (packet[ihl + 5].toInt() and 0xFF)
        val payloadEnd = minOf(ihl + udpLength, end)
        if (payloadEnd <= ihl + UDP_HEADER) return null
        return UdpQuery(
            srcIp = packet.copyOfRange(12, 16),
            dstIp = packet.copyOfRange(16, 20),
            srcPort = ((packet[ihl].toInt() and 0xFF) shl 8) or (packet[ihl + 1].toInt() and 0xFF),
            dstPort = dstPort,
            payload = packet.copyOfRange(ihl + UDP_HEADER, payloadEnd),
        )
    }

    /** Builds the reply IPv4 + UDP packet with swapped endpoints. */
    private fun buildUdpReply(query: UdpQuery, payload: ByteArray): ByteArray {
        val total = IPV4_HEADER + UDP_HEADER + payload.size
        val out = ByteArray(total)
        out[0] = 0x45
        out[2] = (total shr 8).toByte()
        out[3] = total.toByte()
        out[8] = 64 // TTL
        out[9] = UDP_PROTOCOL.toByte()
        System.arraycopy(query.dstIp, 0, out, 12, 4)
        System.arraycopy(query.srcIp, 0, out, 16, 4)
        var sum = 0
        for (i in 0 until IPV4_HEADER step 2) {
            sum += ((out[i].toInt() and 0xFF) shl 8) or (out[i + 1].toInt() and 0xFF)
        }
        while (sum shr 16 != 0) sum = (sum and 0xFFFF) + (sum shr 16)
        val checksum = sum.inv() and 0xFFFF
        out[10] = (checksum shr 8).toByte()
        out[11] = checksum.toByte()
        out[20] = (query.dstPort shr 8).toByte()
        out[21] = query.dstPort.toByte()
        out[22] = (query.srcPort shr 8).toByte()
        out[23] = query.srcPort.toByte()
        val udpLength = UDP_HEADER + payload.size
        out[24] = (udpLength shr 8).toByte()
        out[25] = udpLength.toByte()
        // UDP checksum 0 is legal for IPv4 and skips a second checksum pass.
        System.arraycopy(payload, 0, out, IPV4_HEADER + UDP_HEADER, payload.size)
        return out
    }

    override fun onDestroy() {
        running = false
        isRunning = false
        tun?.close()
        tun = null
        WebFilterState.set(WebFilterState.OFF)
        super.onDestroy()
    }

    companion object {
        /** True while the tunnel thread owns the VPN interface. */
        @Volatile
        var isRunning = false
            private set

        /** Starts the filter; SyncClient calls this once consent exists. */
        fun start(context: Context) {
            context.startService(
                Intent(context, WebFilterService::class.java).setAction(ACTION_START),
            )
        }

        /** Stops the filter; a no-op when it is not running. */
        fun stop(context: Context) {
            context.stopService(Intent(context, WebFilterService::class.java))
        }
    }
}
