plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "org.openparentalguard.agent"
    compileSdk = 35

    defaultConfig {
        applicationId = "org.openparentalguard.agent"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.7.0")

    // Runtime model gambar (M9). Hanya skor yang keluar dari classifier.
    implementation("com.google.ai.edge.litert:litert:1.4.2")

    // UniFFI (binding opg-core) memakai JNA. @aar membawa jnidispatch Android untuk
    // perangkat; jar polos pada classpath unit test membawa jnidispatch host (macOS/Linux)
    // agar `testDebugUnitTest` bisa memuat libopg_core host.
    implementation("net.java.dev.jna:jna:5.14.0@aar")

    // Node Tailscale dalam proses (tsnet lewat gomobile). Memakai TUN palsu,
    // jadi tidak mengambil slot VpnService yang dipakai filter web.
    implementation(files("libs/tsnetshim.aar"))

    testImplementation("junit:junit:4.13.2")
    testImplementation("net.java.dev.jna:jna:5.14.0")
    // Real org.json on the unit-test classpath; android.jar's is a stub that throws.
    testImplementation("org.json:json:20240303")

    // Instrumented test: membuktikan libopg_core.so per-ABI benar-benar ter-dlopen
    // dan FFI jalan di runtime perangkat (JNA memuat .so terbundel dari APK; tanpa
    // trik jna.library.path yang dipakai unit test host).
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test:runner:1.6.2")
}
