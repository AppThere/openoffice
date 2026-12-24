// The Writer shell's logic that isn't Android: the generated UniFFI bindings to rso-ffi and the
// session, menus, keys and status text the Compose app uses. A plain JVM library, so its tests
// run anywhere against the real Rust library.
rootProject.name = "shell"

dependencyResolutionManagement {
    repositories { mavenCentral() }
}
pluginManagement {
    repositories { gradlePluginPortal() }
}
