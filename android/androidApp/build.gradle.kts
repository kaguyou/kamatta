plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "jp.kamatta.app"
    compileSdk {
        version = release(37) {
            minorApiLevel = 1
        }
    }

    defaultConfig {
        applicationId = "jp.kamatta.app"
        minSdk = 24
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
        // API の URL。エミュレータから見たホストは 10.0.2.2。実機は -PkamattaApiUrl=... で上書きする
        buildConfigField(
            "String",
            "API_BASE_URL",
            "\"${project.findProperty("kamattaApiUrl") ?: "http://10.0.2.2:8080"}\""
        )
        // Google OAuth サーバークライアント ID。-PkamattaGoogleClientId=... で渡す
        buildConfigField(
            "String",
            "GOOGLE_CLIENT_ID",
            "\"${project.findProperty("kamattaGoogleClientId") ?: ""}\""
        )
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    lint {
        checkDependencies = true
    }
}

dependencies {
    implementation(project(":shared"))
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
}
