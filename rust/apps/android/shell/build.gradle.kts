plugins {
    kotlin("jvm") version "2.1.0"
    `java-library`
}

group = "org.appthere.rso"
version = "0.1.0"

// rust/, where cargo builds librso_ffi and where `cargo xtask bindings` runs.
val rustRoot = layout.projectDirectory.dir("../../..")
val generated = layout.buildDirectory.dir("generated/uniffi/kotlin")

val generateBindings by tasks.registering(Exec::class) {
    description = "Generates the Kotlin bindings to rso-ffi (and builds its debug library)."
    workingDir = rustRoot.asFile
    commandLine("cargo", "xtask", "bindings", "--lang", "kotlin", "--out", generated.get().asFile.absolutePath)
    inputs.dir(rustRoot.dir("crates/rso-ffi/src"))
    inputs.file(rustRoot.file("crates/rso-ffi/uniffi.toml"))
    outputs.dir(generated)
}

kotlin {
    // Android runs Java 17 bytecode; any JDK from 17 builds it.
    compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) }
    sourceSets["main"].kotlin.srcDir(generated)
}

java {
    sourceCompatibility = JavaVersion.VERSION_17
    targetCompatibility = JavaVersion.VERSION_17
}

tasks.named("compileKotlin") { dependsOn(generateBindings) }

dependencies {
    // The Android app brings the AAR; a JVM user brings the JAR.
    compileOnly("net.java.dev.jna:jna:5.15.0")
    testImplementation("net.java.dev.jna:jna:5.15.0")
    testImplementation(kotlin("test"))
    testImplementation("org.jetbrains.kotlinx:kotlinx-coroutines-test:1.9.0")
}

tasks.test {
    useJUnitPlatform()
    systemProperty("jna.library.path", rustRoot.dir("target/debug").asFile.absolutePath)
}
