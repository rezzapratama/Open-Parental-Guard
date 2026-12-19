package org.openparentalguard.agent.sync

import android.Manifest
import android.content.Context
import android.content.pm.PackageManager
import android.provider.Telephony
import org.openparentalguard.agent.sync.KeywordAlert.Companion.KIND_SMS_RECEIVED
import org.openparentalguard.agent.sync.KeywordAlert.Companion.KIND_SMS_SENT

private const val PREFS_NAME = "sms_keyword_scan"
private const val KEY_SCANNED_UNTIL = "scanned_until"

/**
 * Matches the text of new SMS against the parent's keywords on the phone. The
 * text is read only here and dropped right after matching: what leaves this
 * object is the alert (keyword, direction, number, time), never the message.
 */
object SmsKeywordScanner {
    private val PROJECTION = arrayOf(Telephony.Sms.ADDRESS, Telephony.Sms.TYPE, Telephony.Sms.DATE, Telephony.Sms.BODY)

    /**
     * Alerts for SMS that arrived (or were sent) since the last call. Only messages
     * from while keywords were set and SMS access was granted are ever matched, so
     * adding a keyword doesn't alert on old conversations. [rulesLoaded] false means
     * the keywords aren't known yet (e.g. just restarted): nothing is skipped then,
     * the messages are matched once they are.
     */
    fun scan(context: Context, keywords: Set<String>, rulesLoaded: Boolean): List<KeywordAlert> {
        if (!rulesLoaded) return emptyList()
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val now = System.currentTimeMillis()
        val granted = context.checkSelfPermission(Manifest.permission.READ_SMS) == PackageManager.PERMISSION_GRANTED
        if (keywords.isEmpty() || !granted) {
            prefs.edit().putLong(KEY_SCANNED_UNTIL, now).apply()
            return emptyList()
        }
        val after = prefs.getLong(KEY_SCANNED_UNTIL, now)
        var newest = after
        val alerts = mutableListOf<KeywordAlert>()
        try {
            context.contentResolver.query(
                Telephony.Sms.CONTENT_URI,
                PROJECTION,
                "${Telephony.Sms.DATE} > ? AND ${Telephony.Sms.TYPE} != ${Telephony.Sms.MESSAGE_TYPE_DRAFT}",
                arrayOf(after.toString()),
                "${Telephony.Sms.DATE} ASC",
            )?.use { c ->
                while (c.moveToNext()) {
                    val time = c.getLong(2)
                    newest = maxOf(newest, time)
                    val kind = if (c.getInt(1) == Telephony.Sms.MESSAGE_TYPE_INBOX) KIND_SMS_RECEIVED else KIND_SMS_SENT
                    val address = c.getString(0).orEmpty()
                    RulesStore.policy?.findKeywords(c.getString(3).orEmpty())
                        ?.filter { it in keywords }
                        ?.mapTo(alerts) { KeywordAlert(it, kind, "", address, time) }
                }
            }
        } catch (e: SecurityException) {
            return emptyList() // revoked between the check and the query
        }
        prefs.edit().putLong(KEY_SCANNED_UNTIL, newest).apply()
        return alerts
    }
}
