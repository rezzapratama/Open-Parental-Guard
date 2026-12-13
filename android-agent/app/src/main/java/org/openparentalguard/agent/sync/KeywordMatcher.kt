package org.openparentalguard.agent.sync

import java.text.Normalizer
import java.util.Locale

/**
 * Finds the parent's watched words in a piece of text. Pure (JVM-tested in
 * KeywordTest), so the screen and SMS scanners share one definition of a match.
 */
object KeywordMatcher {
    private val MARKS = Regex("\\p{M}+")
    private val SPACES = Regex("[\\s\\p{Z}]+")

    // Written without spaces between words, so a keyword there can't need a word boundary.
    private val UNSPACED_SCRIPTS = setOf(
        Character.UnicodeScript.HAN,
        Character.UnicodeScript.HIRAGANA,
        Character.UnicodeScript.KATAKANA,
        Character.UnicodeScript.THAI,
        Character.UnicodeScript.LAO,
        Character.UnicodeScript.KHMER,
        Character.UnicodeScript.MYANMAR,
    )

    /** Lower case, accents dropped, every run of whitespace as one space. */
    fun normalize(s: String): String =
        Normalizer.normalize(s, Normalizer.Form.NFD).replace(MARKS, "").lowercase(Locale.ROOT).replace(SPACES, " ").trim()

    /**
     * The keywords, as the parent wrote them, that occur in [text] as whole words
     * or phrases: "drug" matches "drug test" but not "drugstore" or "drugs", so a
     * short word doesn't fire inside every longer word that contains it.
     */
    fun find(text: String, keywords: Collection<String>): List<String> {
        val haystack = normalize(text)
        return keywords.filter { keyword ->
            val needle = normalize(keyword)
            needle.isNotEmpty() && occursAsWord(haystack, needle)
        }
    }

    private fun occursAsWord(haystack: String, needle: String): Boolean {
        val checkStart = needsBoundary(needle.first())
        val checkEnd = needsBoundary(needle.last())
        var i = haystack.indexOf(needle)
        while (i >= 0) {
            val end = i + needle.length
            val startOk = !checkStart || i == 0 || !haystack[i - 1].isLetterOrDigit()
            val endOk = !checkEnd || end == haystack.length || !haystack[end].isLetterOrDigit()
            if (startOk && endOk) return true
            i = haystack.indexOf(needle, i + 1)
        }
        return false
    }

    private fun needsBoundary(c: Char): Boolean =
        c.isLetterOrDigit() && Character.UnicodeScript.of(c.code) !in UNSPACED_SCRIPTS
}
