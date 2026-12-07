plugins {
    id("com.android.application") version "9.0.1"
}

android {
    namespace = "com.aymmora.player"
    compileSdk = 36
    buildFeatures.buildConfig = true
    defaultConfig {
        applicationId = "com.aymmora.player"
        minSdk = 28
        targetSdk = 36
        versionCode = 2
        versionName = "0.1.1"
    }
    val releaseStore = providers.environmentVariable("AYMMORA_KEYSTORE")
    if (releaseStore.isPresent) {
        signingConfigs.create("release") {
            storeFile = file(releaseStore.get())
            storePassword = providers.environmentVariable("AYMMORA_KEYSTORE_PASSWORD").get()
            keyAlias = "aymmora"
            keyPassword = storePassword
        }
        buildTypes.getByName("release").signingConfig = signingConfigs.getByName("release")
    }
    sourceSets.getByName("main").assets.directories.add(layout.buildDirectory.dir("generated/pwa").get().asFile.path)
}

val stagePwa by tasks.registering(Sync::class) {
    from(rootProject.file("../app")) {
        include("*.html", "*.css", "*.js", "*.wasm", "*.webp", "catalog-index.json", "*.webmanifest", "icons/**")
        exclude("sw.js")
    }
    into(layout.buildDirectory.dir("generated/pwa"))
}
tasks.named("preBuild") {
    dependsOn(stagePwa)
}

dependencies {
    implementation("androidx.activity:activity:1.10.1")
    implementation("androidx.webkit:webkit:1.14.0")
    implementation("androidx.media3:media3-exoplayer:1.9.4")
    implementation("androidx.media3:media3-session:1.9.4")
}
