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

# Writer for Android

A Jetpack Compose app over `rso-ffi`, the same Rust document as the GTK and Windows apps.

- `shell/` is the app's logic in plain Kotlin (menus, status texts, form values, the session
  that carries out what the document asks for). It builds and tests on the JVM against the
  desktop `librso_ffi`, so it runs without an emulator.
- `app/` is the Compose screen: the document first, with a pencil to start editing, the
  compact formatting bar above the keyboard, the menus in a sheet, and touch selection
  (long-press or double-tap for a word, drag the handles to extend).

## Build

From `rust/`:

```sh
# The shell's tests (builds rso_ffi and its Kotlin bindings first)
apps/android/gradlew -p apps/android/shell test

# rso_ffi for a phone (arm64) and the emulator (x86_64), then the app
cargo install cargo-ndk
cargo ndk -t arm64-v8a -t x86_64 -o apps/android/app/src/main/jniLibs build -p rso-ffi --release
apps/android/gradlew -p apps/android :app:assembleDebug

# The screen's tests on a running emulator or device
apps/android/gradlew -p apps/android :app:connectedDebugAndroidTest
```

## Not done yet

- Pages are drawn on the CPU, on the UI thread; a page re-renders after each edit.
- The keyboard sees the caret's paragraph only, so suggestions don't reach across paragraphs.
- No system clipboard sync, no spell-check underlines, no printing.
