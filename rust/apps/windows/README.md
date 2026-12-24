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

# AppThere Writer for Windows

A WinUI 3 window over `rso-ffi`, laid out like the GTK app: menu bar, toolbars, the pages and a
status bar, with the menus, toolbars and dialogs taken from the UI model.

- `Rso.Shell`: the generated C# bindings and the shell logic that is not WinUI (keys, menus,
  status text, form values, and the session that carries out forms, save prompts and reports).
  Plain .NET 8, tested on Linux and Windows.
- `Rso.Shell.Tests`: xUnit tests for it, against the real Rust library.
- `RsoWriter`: the WinUI 3 app, unpackaged and self-contained. `RsoWriter --self-test out.txt`
  drives a window and writes what it checked.

Build, from `rust/`:

```
cargo install uniffi-bindgen-cs --locked --git https://github.com/NordSecurity/uniffi-bindgen-cs --tag v0.12.1+v0.32.2
cargo xtask bindings --lang csharp --out apps/windows/Rso.Shell/Generated
dotnet test apps/windows/Rso.Shell.Tests
dotnet build apps/windows/RsoWriter -p:Platform=x64      # on Windows
```
