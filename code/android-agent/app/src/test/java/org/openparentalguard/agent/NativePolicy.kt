package org.openparentalguard.agent

import java.io.File
import org.junit.Assume
import uniffi.opg_core.PolicyEngine

/**
 * Loads the host build of `libopg_core` through JNA and builds engines for
 * JVM tests. The working directory of a unit test is the app module.
 */
object NativePolicy {
    private val ready: Unit by lazy {
        val dir = File("../../opg-core/target/debug").canonicalFile
        val built = dir.listFiles { f -> f.name.matches(Regex("libopg_core\\.(dylib|so)")) }
        // CI Linux does not build the host library: skip, do not fail.
        Assume.assumeTrue(
            "Native opg-core host belum dibuild — uji dilewati. Jalankan: (cd opg-core && cargo build --lib). Dicari di $dir",
            built != null && built.isNotEmpty(),
        )
        val prev = System.getProperty("jna.library.path")
        System.setProperty(
            "jna.library.path",
            if (prev.isNullOrEmpty()) dir.path else "$prev${File.pathSeparator}${dir.path}",
        )
        Unit
    }

    fun load() {
        ready
    }

    fun engine(json: String): PolicyEngine {
        load()
        return PolicyEngine().apply { replaceRulesJson(json) }
    }
}
