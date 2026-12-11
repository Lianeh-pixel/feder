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
        versionCode = 17
        versionName = "1.10"
    }

    // Fester App-Schlüssel (GitHub-Geheimnisse FEDER_KEYSTORE_B64/FEDER_KEYSTORE_PASSWORD, im Bau nach
    // FEDER_KEYSTORE geschrieben). Ohne ihn baut der Workflow wie bisher eine Testfassung.
    val federKeystore = System.getenv("FEDER_KEYSTORE")
    signingConfigs {
        if (federKeystore != null) {
            create("feder") {
                storeFile = file(federKeystore)
                storePassword = System.getenv("FEDER_KEYSTORE_PASSWORD")
                keyAlias = "feder"
                keyPassword = System.getenv("FEDER_KEYSTORE_PASSWORD")
                storeType = "pkcs12"
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            if (federKeystore != null) signingConfig = signingConfigs.getByName("feder")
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
