plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "org.sid.browser"
    compileSdk = 35

    defaultConfig {
        applicationId = "org.sid.browser"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"
    }

    buildFeatures { compose = true }
    sourceSets["main"].java.srcDir("build/generated/sid/kotlin")
    sourceSets["main"].jniLibs.srcDir("build/generated/sid/jniLibs")
}

kotlin { jvmToolchain(17) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.06.01"))
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.compose.material3:material3")
    implementation("net.java.dev.jna:jna:5.17.0@aar")
}
