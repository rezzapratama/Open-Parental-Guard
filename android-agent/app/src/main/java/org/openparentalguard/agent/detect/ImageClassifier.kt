package org.openparentalguard.agent.detect

import android.content.Context
import android.graphics.Bitmap
import android.util.Log
import java.io.Closeable
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.exp
import org.tensorflow.lite.Interpreter

/**
 * Klasifikasi NSFW on-device. Model berjalan di sini; hanya skor yang keluar.
 * [load] menolak aset yang hash-nya tidak cocok dengan provenance tercatat.
 */
class ImageClassifier private constructor(private val interpreter: Interpreter) : Closeable {
    /** Skor NSFW 0..1 untuk satu bitmap. */
    @Synchronized
    fun nsfwScore(bitmap: Bitmap): Float {
        val output = Array(1) { FloatArray(CLASSES) }
        interpreter.run(preprocess(bitmap), output)
        return softmax(output[0])[NSFW_INDEX]
    }

    override fun close() = interpreter.close()

    companion object {
        const val ASSET = "marqo-nsfw-384.tflite"
        const val SHA256 = "16f4ff3d07f23b9f8a335e0dc813d329a63b4ff3c9b3e255fae4afc15be0620b"
        private const val TAG = "ImageClassifier"
        private const val SIZE = 384
        private const val CLASSES = 2
        private const val NSFW_INDEX = 0
        private const val THREADS = 2

        /** Null bila aset hilang, hash tidak cocok, atau runtime gagal dibuka. */
        fun load(context: Context): ImageClassifier? =
            try {
                val bytes = context.assets.open(ASSET).use { it.readBytes() }
                if (!ModelAsset.matches(bytes, SHA256)) {
                    Log.w(TAG, "model asset hash mismatch; not loading")
                    null
                } else {
                    val buffer = ByteBuffer.allocateDirect(bytes.size).order(ByteOrder.nativeOrder())
                    buffer.put(bytes).rewind()
                    val options = Interpreter.Options().setNumThreads(THREADS)
                    ImageClassifier(Interpreter(buffer, options))
                }
            } catch (e: Exception) {
                Log.w(TAG, "could not load the model: ${e.message}")
                null
            }

        private fun preprocess(bitmap: Bitmap): ByteBuffer {
            val scaled = Bitmap.createScaledBitmap(bitmap, SIZE, SIZE, true)
            val buffer =
                ByteBuffer.allocateDirect(3 * SIZE * SIZE * Float.SIZE_BYTES)
                    .order(ByteOrder.nativeOrder())
            val pixels = IntArray(SIZE * SIZE)
            scaled.getPixels(pixels, 0, SIZE, 0, 0, SIZE, SIZE)
            for (channel in 0 until 3) {
                val shift = when (channel) {
                    0 -> 16
                    1 -> 8
                    else -> 0
                }
                for (pixel in pixels) {
                    buffer.putFloat(((pixel shr shift) and 0xff) / 255.0f)
                }
            }
            if (scaled !== bitmap) scaled.recycle()
            buffer.rewind()
            return buffer
        }

        private fun softmax(logits: FloatArray): FloatArray {
            val max = logits.max()
            val exps = FloatArray(logits.size) { exp((logits[it] - max).toDouble()).toFloat() }
            val sum = exps.sum()
            return FloatArray(exps.size) { exps[it] / sum }
        }
    }
}
