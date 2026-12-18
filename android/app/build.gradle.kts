plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "com.ryzex.dexai"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.ryzex.dexai"
        minSdk = 26
        targetSdk = 34
        versionCode = 1
        versionName = "0.1.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Signed with the debug key so the APK installs directly; swap for your own keystore to publish.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    packaging {
        // llama-server ถูกแพ็กเป็น libllama_server.so และต้องถูกแตกไฟล์ออกมาเพื่อรันเป็นโปรเซส
        jniLibs {
            useLegacyPackaging = true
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
