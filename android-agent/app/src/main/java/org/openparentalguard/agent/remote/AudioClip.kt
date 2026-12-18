package org.openparentalguard.agent.remote

import android.content.Context
import android.content.pm.PackageManager
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.util.Log
import java.io.ByteArrayOutputStream
import java.util.concurrent.TimeUnit

/**
 * A short mono WAV clip from the microphone.
 *
 * The caller must hold the microphone foreground-service type. Returns null
 * without permission or when the recorder cannot start.
 */
object AudioClip {
    private const val TAG = "AudioClip"
    private const val SAMPLE_RATE = 16_000
    private const val DURATION_MS = 3_000L
    private const val MAX_BYTES = 256 * 1024

    fun capture(context: Context): ByteArray? {
        if (context.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) !=
            PackageManager.PERMISSION_GRANTED
        ) {
            return null
        }
        val min = AudioRecord.getMinBufferSize(
            SAMPLE_RATE,
            AudioFormat.CHANNEL_IN_MONO,
            AudioFormat.ENCODING_PCM_16BIT,
        )
        if (min <= 0) return null
        val recorder = try {
            AudioRecord(
                MediaRecorder.AudioSource.MIC,
                SAMPLE_RATE,
                AudioFormat.CHANNEL_IN_MONO,
                AudioFormat.ENCODING_PCM_16BIT,
                maxOf(min, SAMPLE_RATE * 2),
            )
        } catch (e: SecurityException) {
            return null
        }
        if (recorder.state != AudioRecord.STATE_INITIALIZED) {
            recorder.release()
            return null
        }
        val pcm = ByteArrayOutputStream()
        val buffer = ByteArray(4096)
        try {
            recorder.startRecording()
            val end = System.currentTimeMillis() + DURATION_MS
            while (System.currentTimeMillis() < end && pcm.size() < MAX_BYTES) {
                val read = recorder.read(buffer, 0, buffer.size)
                if (read > 0) pcm.write(buffer, 0, read)
            }
        } catch (e: Exception) {
            Log.w(TAG, "Microphone read failed", e)
            return null
        } finally {
            try {
                recorder.stop()
            } catch (e: Exception) {
                // never started
            }
            recorder.release()
        }
        return wav(pcm.toByteArray(), SAMPLE_RATE)
    }

    /** Wraps 16-bit mono PCM in a minimal WAV header. */
    fun wav(pcm: ByteArray, sampleRate: Int): ByteArray {
        val out = ByteArrayOutputStream(44 + pcm.size)
        val dataSize = pcm.size
        val byteRate = sampleRate * 2
        fun le32(v: Int) = byteArrayOf(
            (v and 0xff).toByte(),
            ((v shr 8) and 0xff).toByte(),
            ((v shr 16) and 0xff).toByte(),
            ((v shr 24) and 0xff).toByte(),
        )
        fun le16(v: Int) = byteArrayOf((v and 0xff).toByte(), ((v shr 8) and 0xff).toByte())
        out.write("RIFF".toByteArray())
        out.write(le32(36 + dataSize))
        out.write("WAVE".toByteArray())
        out.write("fmt ".toByteArray())
        out.write(le32(16))
        out.write(le16(1)) // PCM
        out.write(le16(1)) // mono
        out.write(le32(sampleRate))
        out.write(le32(byteRate))
        out.write(le16(2)) // block align
        out.write(le16(16)) // bits per sample
        out.write("data".toByteArray())
        out.write(le32(dataSize))
        out.write(pcm)
        return out.toByteArray()
    }
}
