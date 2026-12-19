package org.openparentalguard.agent.sync

import android.Manifest
import android.content.ContentUris
import android.content.Context
import android.content.pm.PackageManager
import android.database.Cursor
import android.net.Uri
import android.provider.CallLog
import android.provider.ContactsContract.CommonDataKinds.Phone
import android.provider.Telephony

private const val WINDOW_MS = 7L * 24 * 60 * 60 * 1000
private const val MAX_LOG_ENTRIES = 200
private const val MAX_CONTACTS = 500

/**
 * Communication metadata for the parent: the last week's call log and SMS log,
 * plus the contact list. Each part is empty unless its permission was granted.
 * Message text is never read: the SMS query does not ask the provider for it.
 */
object CommsReader {
    // Exactly the columns that leave the SMS provider; ProtocolTest locks this list.
    val SMS_PROJECTION = arrayOf(Telephony.Sms._ID, Telephony.Sms.ADDRESS, Telephony.Sms.TYPE, Telephony.Sms.DATE)
    private val CALL_PROJECTION = arrayOf(
        CallLog.Calls.NUMBER, CallLog.Calls.CACHED_NAME, CallLog.Calls.TYPE, CallLog.Calls.DATE, CallLog.Calls.DURATION,
    )
    private val CONTACT_PROJECTION = arrayOf(Phone.DISPLAY_NAME, Phone.NUMBER)

    fun read(context: Context): CommsSnapshot {
        val since = arrayOf((System.currentTimeMillis() - WINDOW_MS).toString())
        val calls = query(
            context, Manifest.permission.READ_CALL_LOG, CallLog.Calls.CONTENT_URI, CALL_PROJECTION,
            "${CallLog.Calls.DATE} >= ?", since, "${CallLog.Calls.DATE} DESC", MAX_LOG_ENTRIES,
        ) { CallEntry(it.getString(0).orEmpty(), it.getString(1).orEmpty(), callKind(it.getInt(2)), it.getLong(3), it.getLong(4)) }
        val sms = query(
            context, Manifest.permission.READ_SMS, Telephony.Sms.CONTENT_URI, SMS_PROJECTION,
            "${Telephony.Sms.DATE} >= ?", since, "${Telephony.Sms.DATE} DESC", MAX_LOG_ENTRIES,
        ) { c -> smsKind(c.getInt(2))?.let {
            val address = c.getString(1).orEmpty()
            SmsEntry(c.getLong(0).toString(), address, it, c.getLong(3), RulesStore.policy?.numberBlocked(address) ?: false)
        } }
        val contacts = query(
            context, Manifest.permission.READ_CONTACTS, Phone.CONTENT_URI, CONTACT_PROJECTION,
            null, null, "${Phone.DISPLAY_NAME} ASC", MAX_CONTACTS,
        ) { Contact(it.getString(0).orEmpty(), it.getString(1).orEmpty()) }
        // A number synced from two accounts (e.g. Google and SIM) shows up twice.
        return CommsSnapshot(calls, sms, contacts.distinct())
    }

    fun callKind(type: Int): String = when (type) {
        CallLog.Calls.INCOMING_TYPE -> "incoming"
        CallLog.Calls.OUTGOING_TYPE -> "outgoing"
        CallLog.Calls.MISSED_TYPE -> "missed"
        CallLog.Calls.REJECTED_TYPE -> "rejected"
        CallLog.Calls.BLOCKED_TYPE -> "blocked"
        CallLog.Calls.VOICEMAIL_TYPE -> "voicemail"
        else -> "other"
    }

    /** null for drafts, outbox and failed sends: not a message anyone exchanged. */
    fun smsKind(type: Int): String? = when (type) {
        Telephony.Sms.MESSAGE_TYPE_INBOX -> "received"
        Telephony.Sms.MESSAGE_TYPE_SENT -> "sent"
        else -> null
    }

    /**
     * Reads the body of one SMS by its provider id, only when explicitly asked.
     * The caller must have consent and must never log or store the text.
     */
    fun readMessageBody(context: Context, recordId: String): String? {
        val rowId = recordId.removePrefix("sms:").toLongOrNull() ?: return null
        if (recordId != "sms:$rowId") return null
        if (context.checkSelfPermission(Manifest.permission.READ_SMS) != PackageManager.PERMISSION_GRANTED) return null
        return try {
            val uri = ContentUris.withAppendedId(Telephony.Sms.CONTENT_URI, rowId)
            context.contentResolver.query(uri, arrayOf(Telephony.Sms.BODY), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            }
        } catch (e: SecurityException) {
            null // revoked between the check and the query
        }
    }

    /** Rows mapped by [row] (null skips one), at most [max]; empty without [permission]. */
    private fun <T> query(
        context: Context,
        permission: String,
        uri: Uri,
        projection: Array<String>,
        selection: String?,
        args: Array<String>?,
        order: String,
        max: Int,
        row: (Cursor) -> T?,
    ): List<T> {
        if (context.checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED) return emptyList()
        return try {
            context.contentResolver.query(uri, projection, selection, args, order)?.use { c ->
                buildList { while (size < max && c.moveToNext()) row(c)?.let(::add) }
            }.orEmpty()
        } catch (e: SecurityException) {
            emptyList() // revoked between the check and the query
        }
    }
}
