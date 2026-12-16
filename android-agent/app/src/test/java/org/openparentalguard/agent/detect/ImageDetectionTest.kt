package org.openparentalguard.agent.detect

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume
import org.junit.BeforeClass
import org.junit.Test
import uniffi.opg_core.ImageVerdict

/** Uji JVM: skor sintetis melewati binding UniFFI ke kebijakan Rust. */
class ImageDetectionTest {

    companion object {
        @BeforeClass
        @JvmStatic
        fun pointJnaAtHostLib() {
            val dir = File("../../opg-core/target/debug").canonicalFile
            val built = dir.listFiles { f -> f.name.matches(Regex("libopg_core\\.(dylib|so)")) }
            Assume.assumeTrue(
                "Native opg-core host belum dibuild — uji dilewati. Jalankan: (cd opg-core && cargo build --lib). " +
                    "Dicari di $dir",
                built != null && built.isNotEmpty(),
            )
            val prev = System.getProperty("jna.library.path")
            System.setProperty(
                "jna.library.path",
                if (prev.isNullOrEmpty()) dir.path else "$prev${File.pathSeparator}${dir.path}",
            )
        }
    }

    private fun verdict(score: Float): ImageVerdict =
        ImageDetection.findings(score).single { it.category == uniffi.opg_core.ImageCategory.NSFW }.verdict

    @Test
    fun lowScoreIsClear() {
        assertEquals(ImageVerdict.CLEAR, verdict(0.10f))
    }

    @Test
    fun middleScoreIsReview() {
        assertEquals(ImageVerdict.REVIEW, verdict(0.45f))
    }

    @Test
    fun highScoreIsFlag() {
        assertEquals(ImageVerdict.FLAG, verdict(0.70f))
    }

    @Test
    fun outOfRangeScoreIsClamped() {
        assertEquals(ImageVerdict.FLAG, verdict(7f))
        assertEquals(ImageVerdict.CLEAR, verdict(-1f))
    }

    @Test
    fun everyCategoryIsReported() {
        assertTrue(ImageDetection.findings(0.9f).size >= 1)
    }
}
