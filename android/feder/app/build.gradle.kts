plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "app.feder.office"
    compileSdk = 35

    defaultConfig {
        applicationId = "app.feder.office"
        minSdk = 26
        targetSdk = 34 // 35 würde Rand-zu-Rand erzwingen (Tastatur würde Text verdecken)
        versionCode = 2
        versionName = "0.2-test"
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
    implementation("androidx.webkit:webkit:1.12.1")
}
