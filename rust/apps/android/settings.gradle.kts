pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "rso-android"

// The shell's logic is plain Kotlin, tested on the JVM against the desktop build of rso_ffi;
// it's a build of its own so the Kotlin JVM plugin and the Android plugin don't share a classpath.
includeBuild("shell")
include(":app")
