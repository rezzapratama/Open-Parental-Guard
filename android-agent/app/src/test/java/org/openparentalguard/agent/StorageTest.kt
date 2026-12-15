package org.openparentalguard.agent

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.opg_core.RecordInput
import uniffi.opg_core.RecordKind
import uniffi.opg_core.Storage

/** The Kotlin binding over the host build: record, retention and backup APIs. */
class StorageTest {
    private val secret = ByteArray(16) { 3 }

    private fun withDir(block: (File) -> Unit) {
        NativePolicy.load()
        val dir = kotlin.io.path.createTempDirectory("opg-storage-test").toFile()
        try {
            block(dir)
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun records_round_trip_and_prune() = withDir { dir ->
        val path = File(dir, "state.db").absolutePath
        val storage = Storage.open(path, secret)
        val now = System.currentTimeMillis().toULong()
        storage.append(RecordInput("a", RecordKind.EVENT, "dev", now, "{}"))
        assertEquals(1, storage.query(RecordKind.EVENT, 0uL, ULong.MAX_VALUE, 1000u, 0u).size)
        storage.setRetentionDays(RecordKind.EVENT, 1u)
        assertEquals(1uL, storage.prune(now + 86_400_001uL))
        storage.closeConnection()

        val again = Storage.open(path, secret)
        assertEquals(0, again.query(RecordKind.EVENT, 0uL, ULong.MAX_VALUE, 1000u, 0u).size)
        again.closeConnection()
    }

    @Test
    fun export_and_import_round_trip() = withDir { dir ->
        val path = File(dir, "state.db").absolutePath
        val backup = File(dir, "backup.opgx").absolutePath
        val storage = Storage.open(path, secret)
        val now = System.currentTimeMillis().toULong()
        storage.append(
            RecordInput("a", RecordKind.KEYWORD, "dev", now, """{"word":"judi"}"""),
        )
        storage.export(backup, "correct horse")
        assertEquals(1uL, storage.deleteAll())
        assertEquals(0, storage.query(RecordKind.KEYWORD, 0uL, ULong.MAX_VALUE, 1000u, 0u).size)
        val report = storage.import(backup, "correct horse")
        assertEquals(1uL, report.inserted)
        assertEquals(1, storage.query(RecordKind.KEYWORD, 0uL, ULong.MAX_VALUE, 1000u, 0u).size)
        storage.closeConnection()
    }
}
