plugins {
    id("com.android.application") version "8.10.1"
    id("org.jetbrains.kotlin.android") version "2.1.21"
    id("org.jetbrains.kotlin.plugin.compose") version "2.1.21"
}

// 打包时只取共享图录和品牌母版，避免把 iOS 快捷指令等资源带入 APK。
val sharedResources = tasks.register<Sync>("syncLanyuResources") {
    from("../../Resources/gallery.json") { into("raw") }
    from("../../PaperProto/Assets.xcassets/AppIcon.appiconset/appicon.png") { into("drawable-nodpi") }
    from("../../PaperProto/Assets.xcassets/Brand.imageset/brand.png") { into("drawable-nodpi") }
    into(layout.buildDirectory.dir("generated/lanyu/res"))
}

android {
    namespace = "com.xialiu.lanyu"
    compileSdk = 36

    defaultConfig {
        applicationId = "com.xialiu.lanyu"
        minSdk = 29
        targetSdk = 36
        versionCode = 10
        versionName = "1.0.0"
    }
    androidResources.localeFilters += listOf("zh", "en")
    sourceSets["main"].res.srcDir(layout.buildDirectory.dir("generated/lanyu/res"))
    buildFeatures {
        compose = true
        buildConfig = true
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }
}

tasks.named("preBuild") { dependsOn(sharedResources) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2025.05.01"))
    implementation("androidx.activity:activity-compose:1.10.1")
    implementation("androidx.lifecycle:lifecycle-viewmodel-ktx:2.9.0")
    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.work:work-runtime-ktx:2.10.1")
    implementation("io.coil-kt:coil-compose:2.7.0")
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
    testImplementation("junit:junit:4.13.2")
}
