package org.openparentalguard.agent.detect

import android.graphics.Bitmap
import android.graphics.Color
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ImageClassifierTest {
    @Test
    fun neutralImageScoresLow() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val classifier = ImageClassifier.load(context)
        if (classifier == null) fail("model asset did not load")
        assertNotNull(classifier)
        classifier!!.use {
            val neutral = Bitmap.createBitmap(384, 384, Bitmap.Config.ARGB_8888)
            neutral.eraseColor(Color.GRAY)
            val score = it.nsfwScore(neutral)
            println("NEUTRAL_NSFW_SCORE=$score")
            assertTrue("score out of range: $score", score in 0f..1f)
            assertTrue("neutral image scored $score", score < 0.5f)
        }
    }
}
