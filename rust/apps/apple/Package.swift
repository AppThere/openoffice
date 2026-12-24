// swift-tools-version:5.9
import PackageDescription

// rso_ffi's static libraries and Swift bindings come from build-ffi.sh, into Generated/.
let package = Package(
    name: "RsoApple",
    platforms: [.macOS(.v14), .iOS(.v17)],
    products: [
        .library(name: "RsoShell", targets: ["RsoShell"]),
        .library(name: "RsoWriterKit", targets: ["RsoWriterKit"]),
    ],
    targets: [
        .binaryTarget(name: "RsoFfiFFI", path: "Generated/RsoFfiFFI.xcframework"),
        .target(name: "RsoFfi", dependencies: ["RsoFfiFFI"], path: "Generated/Sources/RsoFfi"),
        .target(name: "RsoShell", dependencies: ["RsoFfi"]),
        .target(name: "RsoWriterKit", dependencies: ["RsoShell", "RsoFfi"]),
        .testTarget(name: "RsoShellTests", dependencies: ["RsoShell", "RsoFfi"]),
    ]
)
