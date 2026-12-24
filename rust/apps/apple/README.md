<!--
 Licensed to the Apache Software Foundation (ASF) under one
 or more contributor license agreements.  See the NOTICE file
 distributed with this work for additional information
 regarding copyright ownership.  The ASF licenses this file
 to you under the Apache License, Version 2.0 (the
 "License"); you may not use this file except in compliance
 with the License.  You may obtain a copy of the License at

   http://www.apache.org/licenses/LICENSE-2.0

 Unless required by applicable law or agreed to in writing,
 software distributed under the License is distributed on an
 "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY
 KIND, either express or implied.  See the License for the
 specific language governing permissions and limitations
 under the License.
-->

# AppThere Writer for Mac, iPad and iPhone

SwiftUI apps over the shared Rust layer (`rso-ffi`), mirroring the GTK, Windows and Android
apps. The Mac app has the desktop menus and toolbars; the iPad and iPhone app opens documents
for reading, and Edit brings the keyboard with a compact formatting bar above it.

**Status:** written but not yet built or run. GitHub's macOS runners haven't been picking up
this repository's jobs, and there's no Swift toolchain on Linux in this workspace. The
`apple` workflow builds and tests everything once a macOS runner takes the job.

## Layout

- `Package.swift`: the Swift package. `RsoFfi` is the generated binding over the
  `RsoFfiFFI` XCFramework; `RsoShell` is the logic shared with the other shells (keys,
  menus, status text, the session that answers the document's requests), with unit tests;
  `RsoWriterKit` is the SwiftUI views and the page canvases.
- `Apps/Mac`, `Apps/Touch`: the two thin apps. `Apps/TouchUITests`: UI tests that drive the
  iPhone app as the Android screen tests drive theirs.
- `project.yml`: the XcodeGen spec for the app targets.

## Building (on a Mac with Xcode 16)

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios
./build-ffi.sh            # or ./build-ffi.sh debug
swift test                # the shared Swift logic
brew install xcodegen && xcodegen generate
open AppThereWriter.xcodeproj
```

## Text input

Both canvases treat the caret's paragraph as the text the system keyboard sees, in UTF-16
units (`surrounding`, `selectSurrounding`, `deleteSurrounding`, `setPreedit`, `commit`), so
dead keys, autocorrect, dictation and Japanese input compose as they do in other apps.
