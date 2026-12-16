package org.openparentalguard.agent.detect

import uniffi.opg_core.DetectThresholds
import uniffi.opg_core.ImageFinding
import uniffi.opg_core.ImageScores
import uniffi.opg_core.classifyImageScores

/**
 * Menghubungkan satu skor model gambar ke kontrak kebijakan bersama.
 * Kategori lain bernilai nol sampai modelnya ada.
 */
object ImageDetection {
    /** Review 0,40 dan flag 0,55 dari evaluasi 224 gambar aman dan 592 gambar NSFW. */
    val THRESHOLDS = DetectThresholds(review = 0.40f, flag = 0.55f)

    fun findings(nsfwScore: Float, thresholds: DetectThresholds = THRESHOLDS): List<ImageFinding> =
        classifyImageScores(
            ImageScores(
                nsfw = nsfwScore.coerceIn(0f, 1f),
                violence = 0f,
                selfHarm = 0f,
            ),
            thresholds,
        )
}
