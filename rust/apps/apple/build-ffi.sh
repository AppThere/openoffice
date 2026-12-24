#!/bin/sh
# Builds rso_ffi for the Mac (both chips), iPhones and iPads, and the iOS simulator, into one
# XCFramework, and writes its Swift bindings; the Swift package and the apps build from these.
# Run on a Mac from anywhere: build-ffi.sh [debug|release] (release by default).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
rust=$(cd "$here/../.." && pwd)
profile=${1:-release}
flag=""
[ "$profile" = release ] && flag="--release"
out="$here/Generated"
work="$rust/target/apple-ffi"

rm -rf "$out" "$work"
mkdir -p "$out/Sources/RsoFfi" "$work/headers"

cd "$rust"
cargo xtask bindings --lang swift --out "$work/swift"
cp "$work/swift/RsoFfi.swift" "$out/Sources/RsoFfi/"
cp "$work/swift/rso_ffiFFI.h" "$work/headers/"
# An XCFramework's headers need their module map named module.modulemap.
cp "$work/swift/rso_ffiFFI.modulemap" "$work/headers/module.modulemap"

for t in aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios; do
    rustup target add "$t" >/dev/null
    cargo rustc -p rso-ffi --lib $flag --target "$t" --crate-type staticlib
done

lib() { echo "$rust/target/$1/$profile/librso_ffi.a"; }
mkdir -p "$work/macos" "$work/sim"
lipo -create "$(lib aarch64-apple-darwin)" "$(lib x86_64-apple-darwin)" -output "$work/macos/librso_ffi.a"
lipo -create "$(lib aarch64-apple-ios-sim)" "$(lib x86_64-apple-ios)" -output "$work/sim/librso_ffi.a"

xcodebuild -create-xcframework \
    -library "$work/macos/librso_ffi.a" -headers "$work/headers" \
    -library "$(lib aarch64-apple-ios)" -headers "$work/headers" \
    -library "$work/sim/librso_ffi.a" -headers "$work/headers" \
    -output "$out/RsoFfiFFI.xcframework"
echo "rso_ffi for Apple platforms in $out"
