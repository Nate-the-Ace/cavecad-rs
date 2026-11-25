plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "app.cavecad.android"
    compileSdk = 34
    defaultConfig {
        applicationId = "app.cavecad.android"
        minSdk = 29
        targetSdk = 34
        versionCode = 1
        versionName = "0.1"
    }
    buildFeatures { buildConfig = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    // The shared contract fixtures (apps/native-contract/fixtures) load as test resources.
    sourceSets { getByName("test") { resources.srcDir("../../native-contract") } }
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.webkit:webkit:1.11.0")
    testImplementation("junit:junit:4.13.2")
    testImplementation("org.json:json:20231013")
}

// Bundle fresh web code into assets/ on every build.
val buildWeb by tasks.registering(Exec::class) {
    workingDir = rootProject.projectDir
    commandLine("bash", "scripts/build-web.sh")
}
tasks.named("preBuild") { dependsOn(buildWeb) }
