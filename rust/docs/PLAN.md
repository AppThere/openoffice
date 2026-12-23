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

# AppThere OpenOffice: Rust rewrite and native UI plan

Draft for Kevin's review, 2026-12-16. Nothing has been scaffolded or pushed yet; the repository is untouched.

## 1. Summary

The plan is to build a new Rust core for the suite, with one command registry that every surface drives: the native UIs on four platforms, a command-line tool, a JSON control channel and an MCP server for agents. That is the "ArtCraft style" pattern (section 3).

The recommendation is a **port, not a wrap**. AppThere/openoffice is about 7.4 million lines, and VCL is threaded through Writer, Calc and Impress so deeply that the C++ applications cannot be moved onto SwiftUI or Jetpack Compose piece by piece. The C++ code stays as the reference and as a test oracle: each Rust module is written from AOO's behaviour and checked against what AOO produces for the same files.

Work runs as a **test-first red/green/refactor loop** driven by the tests already in the codebase: each existing test, or each document an oracle check covers, is first written as a failing Rust test, then made to pass, then cleaned up (section 6). The workspace is a set of small crates, and **existing crates.io crates are reused wherever one fits**: harfrust for HarfBuzz shaping, tiny-skia and vello for drawing, wgpu for the GPU, quick-xml for XML, zip, ICU4X and so on. New crates are written only where nothing suitable exists, and section 7 maps every C++ module and bundled library to its replacement.

The first milestone is small and runs on every desktop OS from one binary: a headless CLI that loads ODT files, prints their structure, converts them to text, HTML and Markdown, round-trips ODT, lists its commands and serves them over MCP.

## 2. What is in the repository today

Read from a shallow clone of `trunk` at commit `7246410b` (1 June 2026, "C++20 transition, legacy platform cleanups, and the verification of the vcl library target build under C++20 on Windows x64").

### 2.1 Size by module (lines of C/C++/ObjC/Java/IDL, approximate)

| Module | Lines | What it is |
| --- | --- | --- |
| sw | 746k | Writer: document model, layout, filters (ww8, rtf, html, xml) |
| sc | 693k | Calc: model, formula interpreter (`interpr*.cxx` alone is 23k), filters |
| svx | 470k | shared drawing layer, shapes, galleries, dialogs |
| vcl | 435k | the visual class library (section 2.2) |
| offapi + udkapi | 380k | UNO IDL API definitions |
| sd | 322k | Impress and Draw |
| svtools | 225k | shared widgets and utilities above VCL |
| dbaccess, connectivity | 389k | Base and database drivers |
| xmloff | 217k | ODF import and export |
| sfx2, framework | 360k | document shell, dispatch, menus, toolbars |
| chart2 | 176k | charts |
| sal, tools, comphelper, basegfx | 353k | runtime, strings, helpers, 2D geometry |
| oox, writerfilter, filter | 326k | OOXML and other filters |
| editeng | 105k | rich text editing engine shared by Calc/Impress/Draw |
| cppu, cppuhelper, bridges, stoc, binaryurp | 165k | UNO component runtime |
| basic, basctl, scripting | 162k | StarBasic and macro IDE |

Total across `main/` is about 7.45 million lines, including bundled third-party code.

### 2.2 How VCL reaches the platform today

VCL draws everything itself on top of a thin abstraction:

- `vcl/inc/salinst.hxx`: `SalInstance`, the per-platform factory. About 40 virtuals: frames, child frames, virtual devices, printers, timers, bitmaps, menus, clipboard and drag-and-drop, the yield mutex and the event loop (`Yield`, `AnyInput`).
- `salframe.hxx` (about 49 virtuals): a top-level window. `salgdi.hxx` (about 69 virtuals): drawing lines, polygons, bitmaps and glyphs.
- Back ends: `win` (24k lines), `aqua` (27k), `unx/generic` X11 (56k), `unx/gtk` GTK 2 (18k), `unx/kde` and `kde4`, `os2` (13k) and `unx/headless` (`svp`, 6k), which renders into memory.
- Widgets (`source/window`, `source/control`, 90k lines) are VCL's own, drawn with `OutputDevice`. Native toolkits are used only for window frames, menus and theming.

So today's model is "own widgets, platform gives a canvas". WinUI, GTK 4, SwiftUI and Compose want the opposite: platform widgets, with the app supplying state. That is why a new `SalInstance` per platform would give native windows but not a native UI, and why the plan moves to a view-model design instead (section 4.5).

### 2.3 Existing command and headless support worth keeping

- About 1,624 unique `.uno:` dispatch commands are declared in `officecfg/.../UI/*Commands.xcu`, backed by about 793 `SID_` slot ids in `sfx2`. This is already a command registry; the Rust registry keeps these names as aliases so existing menus, docs and macros map across.
- `desktop/source/app/cmdlineargs.cxx` already has `-headless`, `-invisible`, a conversion mode and `-accept=` for the UNO socket.

### 2.4 Work already under way in the fork

A CMake build with C++20 has been started: 13 `CMakeLists.txt` files (sal, salhelper, store, registry, ucpp, idlc, codemaker, udkapi, offapi, cppu, cppuhelper, vcl). `build_log.txt` shows the Windows build stopping in `idlc` on `udkapi` (illegal redefinition errors in `TolerantPropertySetResultType.idl`). Decision 3 in section 11 is about what happens to this line of work.

## 3. ArtCraft's headless and command interface

ArtCraft is the storytold team's suite of "Crafting Apps", all in Rust and licensed MIT OR Apache-2.0. Three map straight onto this project: **WordCraft** (word processor), **GridCraft** (spreadsheet) and **DeckCraft** (presentations). I read WordCraft's repository directly (`storytold/wordcraft`, about 470k lines of Rust, last commit 15 December 2026). I'm treating this as the ArtCraft Kevin means, since it's the only one with an office suite and a CLI/MCP design; please say if you meant something else.

The pattern:

1. **Every action is a command with an id.** WordCraft's engine holds a registry of 422 `CommandSpec` entries. Each has an id (`text.insert`), a label, where it lives in the UI (`Home › Font`), a default shortcut, a parameter description for agents, whether it changes the document, an "enabled" check and a `run(&mut Session, &Value) -> Result<Value, CmdError>` function. A failed command leaves the document unchanged.
2. **One registry, many front doors.** The ribbon, keyboard shortcuts, command search, the CLI, a JSON control channel and the MCP server all call the same commands. Macros are a recorded list of commands.
3. **The CLI.** `run` opens a file, applies a chain of `--cmd`/`--params` (JSON) steps, prints each step's JSON result and saves with `--out`; `commands` dumps the registry; `info` inspects a document.
4. **JSON control channel.** One JSON object per line on a loopback port, with token authentication once per connection, connection limits and timeouts.
5. **MCP server.** `cli mcp` over stdio, with tools such as `list_commands`, `execute`, `batch`, `type_text`, `select_text`, `inspect_document`, `render_page` and `save_document`, so agents check their work from structured data instead of screenshots. It refuses to start without `--automation-read-root` and `--automation-write-root`, which confine what an agent may read and write. Driving the open window is off until the person turns it on.
6. **Strict layering.** `geom` → `doc`/`fonts` → `layout`/`docx`/`formats` → `render`/`pdf` → `engine` → `mcp` → `ui-egui`, checked in CI. The UI is a swappable top layer.

One difference matters: WordCraft draws its whole UI itself with egui on the GPU. AppThere wants platform-native UI, so this plan keeps ArtCraft's engine and command design and replaces its UI layer with native front ends.

## 4. Target architecture

### 4.1 Principles

- The engine knows nothing about any UI toolkit. Everything a UI can do is a command; everything a UI shows is state the engine publishes.
- The document canvas is drawn by Rust on every platform, so pages look identical everywhere. The chrome around it (menus, toolbars, sidebar, dialogs) is native.
- Headless is the default. The desktop and mobile apps are clients of the same engine the CLI uses.
- Layering is enforced by a CI check, as WordCraft does.
- Reuse before writing: a crates.io crate is the default for anything that isn't specific to office documents (section 7). A new crate is justified only when nothing suitable exists or the existing ones can't meet AOO's behaviour.
- No code without a failing test first (section 6).

### 4.2 Workspace layout

Crates use the `rso-` prefix and the binary is `rso` (decision 6, settled on 18 December 2026). The display name shown to people is still open.

Each crate is thin where crates.io already does the work: our crates hold the office-specific logic and the glue, and depend on established crates for everything else.

| Layer | Our crates | Built on (crates.io) | Job |
| --- | --- | --- | --- |
| L0 | `rso-base` (units: twips, 1/100 mm, EMU; ids; errors; colours), `rso-i18n` (locale data glue), `rso-fonts` (font database, fallback rules, metric-compatible substitution) | `kurbo`, `thiserror`, `jiff`, `encoding_rs`, `url`, `icu` (ICU4X: collation, segmentation, calendars, decimals, plural rules), `skrifa`/`read-fonts`, `fontique`, `harfrust` | foundations, no document knowledge |
| L1 | `rso-model-core` (styles, property sets, undo journal, change tracking, fields), `rso-model-text`, `rso-model-sheet`, `rso-formula`, `rso-numfmt` (AOO number format codes), `rso-model-draw`, `rso-model-chart` | `serde`, `slotmap`, `smallvec`, `rust_decimal` where exact decimals matter, `regex`/`fancy-regex` for find and replace | document models and editing operations |
| L2 | `rso-odf` (ODF XML both ways, keeps unknown elements), `rso-odf-package` (manifest, encryption), `rso-ooxml`, `rso-formats` (txt, csv, html, md, rtf), `rso-legacy` (doc/xls/ppt, later) | `quick-xml` (streaming read and write), `roxmltree` (tests and small parts), `zip`, `flate2` on `zlib-rs`, `aes`/`blowfish`/`sha1`/`sha2`/`pbkdf2` (ODF encryption), `cfb` (OLE compound files), `csv`, `pulldown-cmark` | file I/O |
| L3 | `rso-layout-text` (line breaking, pagination, tables, notes, hit testing), `rso-layout-sheet`, `rso-scene` (display list), `rso-render`, `rso-pdf` | `harfrust` (HarfBuzz port) for shaping, `icu_segmenter` for line and word breaks, `unicode-bidi`, `hyphenation`, `vello` on `wgpu` for the GPU canvas, `tiny-skia` or `vello_cpu` for headless raster, `lyon` for tessellation, `i_overlay` for polygon clipping, `image`/`zune-jpeg`/`png`, `resvg`/`usvg` for SVG, `krilla` for PDF export | layout and drawing |
| L4 | `rso-engine`: sessions, documents, selection, view state, the command registry with `.uno:` aliases, undo, macros as command logs, document inspection | `serde_json`, `schemars` (parameter schemas for agents) | the single source of behaviour |
| L5 | `rso-control` (JSON-lines channel), `rso-mcp` (tool definitions and root confinement) | `rmcp` (the official Rust MCP SDK), `tokio`, `clap` for the CLI | automation |
| L6 | `rso-ui-model` (menus, toolbars, sidebar panels and dialogs as data; command state subscriptions; view-models), `rso-ffi`, `rso-surface`, `rso-a11y` | `uniffi` (Swift and Kotlin bindings; C# through the `uniffi-bindgen-cs` generator), `wgpu` surfaces, `accesskit`, `raw-window-handle` | what native front ends bind to |
| apps | `rso-cli`, `rso-gtk`, `winui/`, `apple/`, `android/`, later `rso-web` | `gtk4`, `libadwaita`, `cargo-ndk`, `arboard` for the GTK clipboard | entry points |

Test tooling for the whole workspace: `cargo-nextest`, `insta` (snapshot tests), `proptest` (property tests), `rstest` (table-driven cases), `criterion` (benchmarks), `image-compare` or `dssim` (page image comparison), `cargo-deny` (licences), `cargo-llvm-cov` (coverage).

### 4.3 The command interface

- `CommandSpec` along WordCraft's lines: `id`, `label` (localised key), `location`, `shortcut`, JSON parameter schema, `mutates`, `enabled(&Session)`, `run(&mut Session, &Value)`. Ids are namespaced by application (`writer.text.insert`, `calc.cell.set`), with a table mapping the 1,624 `.uno:` names onto them.
- State is published, not polled: front ends subscribe to command state (enabled, checked, current value such as font size), the same job AOO's `XStatusListener` does today.
- Every command run goes through one entry point that records it, so undo, macro recording, the agent log and crash recovery share one path.
- Command results are JSON, so the CLI, control channel and MCP tools return the same thing.

### 4.4 The headless and command surfaces

- `rso convert IN OUT [--to fmt]` replaces `soffice -headless -convert-to`.
- `rso info FILE` prints document structure, styles, page count and warnings as JSON.
- `rso run FILE --cmd ID --params JSON ... --out FILE` applies a chain of commands.
- `rso commands [--app writer|calc|impress]` prints the registry.
- `rso render FILE --page N --out page.png` for visual checks.
- `rso mcp --headless --automation-read-root DIR --automation-write-root DIR`, with tools `list_commands`, `execute`, `batch`, `inspect_document`, `render_page`, `open_document`, `save_document`. Refuses to start without both roots.
- `rso serve --control PORT`: JSON-lines control channel on loopback with token authentication, for the desktop app and tests.
- Driving an open window from an agent is off by default and only the person can turn it on in the app's own settings.

### 4.5 Native UI on four platforms

Each front end is a thin native app over the same engine:

| Platform | UI | How it reaches Rust | Canvas |
| --- | --- | --- | --- |
| Linux (and BSD) | GTK 4 + libadwaita | directly, gtk4-rs in Rust, no FFI | wgpu (Vulkan/GL) into a `GtkGLArea` or a GDK texture |
| Windows | WinUI 3 (Windows App SDK) in C# | UniFFI with the C# generator (`uniffi-bindgen-cs`) over a C ABI | wgpu on DirectX 12 into a `SwapChainPanel` |
| macOS, iOS, iPadOS | SwiftUI | UniFFI Swift bindings, Rust shipped as an XCFramework in a Swift package | wgpu on Metal in a `CAMetalLayer` view, wrapped with `NSViewRepresentable`/`UIViewRepresentable` |
| Android | Jetpack Compose | UniFFI Kotlin bindings, Rust built with cargo-ndk into an AAR | wgpu on Vulkan into a `SurfaceView` hosted in Compose |

How the chrome stays consistent without writing everything four times:

- **Menus, toolbars, ribbon tabs, context menus and the sidebar are data** in `rso-ui-model` (as `officecfg`'s XCU files are today). Each front end renders that data with its own controls and binds each item to a command id and its published state.
- **Dialogs:** the common property dialogs (Character, Paragraph, Page Style, Cell Format and so on) are described once as a form schema with fields bound to command parameters, and each platform renders the schema natively. A few surfaces where the platform conventions matter (file open/save, print, start screen, mobile editing toolbars) are written natively per platform.
- **Text input** goes through each platform's input protocol (TSF on Windows, `NSTextInputClient`/`UITextInput`, `GtkIMContext`, Android `InputConnection`) into one engine-side IME interface.
- **Accessibility:** the canvas exposes an AccessKit tree (UI Automation, NSAccessibility, AT-SPI, Android); native chrome is accessible for free.
- **Mobile** shares the engine and the canvas, with its own layout of the chrome: a viewer-first mode, a compact formatting toolbar and touch selection handles.

The FFI surface is deliberately narrow: open/close documents, run a command, subscribe to state, fetch the UI model, attach a render surface, send input events. A narrow surface is what keeps three generated bindings maintainable.

## 5. Port or wrap: how the C++ code is used

**Recommended: port module by module, with AOO as specification and oracle.**

- AOO is Apache-2.0, so translating its algorithms into Rust is allowed, as long as the license and NOTICE travel with the code (section 10). Where AOO's behaviour is the spec (numbering, formula semantics, ODF quirks), the Rust is written from reading the C++.
- **The oracle:** CI runs a released AOO 4.1.x (or this fork's own build, if it builds headless on Linux) in headless mode over a test corpus and compares its output with the Rust output: extracted text, ODF round-trips, PDF page images and Calc formula results.
- **Where `cxx` fits:** only for leaf libraries that stand on their own, and only during the transition. Good candidates are `basegfx` (2D geometry) and possibly the Calc interpreter's numeric functions, as a cross-check. Wrapping larger modules (sw, sc, sd, xmloff) is not practical: each pulls in sal, tools, svl, UNO and VCL, which is most of the 7.4 million lines.
- **UNO** is not carried over as a binary component model. Automation moves to the command API and MCP. A compatibility layer for StarBasic macros and the most-used UNO calls comes late (phase 7), implemented on top of commands.

The alternative, rebuilding VCL as a new `SalInstance` for each toolkit and keeping the C++ apps, would give native windows but still self-drawn widgets, no mobile story and the whole C++ stack on Android and iOS. I don't recommend it, but it is decision 1 because it changes everything after it.

## 6. Test-first development loop

### 6.1 What tests the codebase already has

Counted in `trunk` at `7246410b`:

| Suite | Where | Size | What it tests | How it is used |
| --- | --- | --- | --- | --- |
| UNO functional tests (Java, JUnit) | `test/testuno/source/fvt` | 379 tests: Writer 217, Impress/Draw 94, Calc 58, mixed 7, other 3; 29 sample files in `test/testuno/data` | Behaviour through the document API: set a property, save as ODT and as DOC/XLS/PPT, reopen, assert it survived. Example: `sw/puretext/CharacterBackColor.java` sets a character background colour, saves both formats, reloads and checks the colour | **The main specification.** Each test is translated into a Rust integration test against `rso-engine` commands and `rso-odf` round-trips. Legacy-format halves wait for `rso-legacy` and are marked as pending in the ledger |
| GUI tests (Java) | `test/testgui` | 222 tests, with sample data | Menus, dialogs and typing in the running app | Become UI tests per front end in phases 4 and 5; until then, their assertions are rewritten as engine command tests where they test behaviour rather than widgets |
| gtest unit tests (C++) | `*/qa`, `*/test` | about 2,480 tests, of which about 2,230 are `sal` (strings, threads, files) | Mostly the runtime that Rust's standard library replaces. The ones that matter: `basegfx` (polygons, clipping, lines; about 50), `sw/qa/core` (20), `basebmp`, `slideshow`, `sax`, `unoxml` DOM, `svl` URI helper | `sal` tests are dropped (no `sal` in Rust). The others are ported one to one as `#[test]`s on the crate that replaces the module (for example `basegfx` clipping cases against our `i_overlay` wrapper) |
| CppUnit (older C++) | `writerfilter/qa`, `sal` | 124 tests | OOXML tokenizer pieces | Ported where the code they cover is rewritten; otherwise retired |
| UNO API conformance (Java) | `qadevOOo` | about 1,545 files, 63 test documents | That every UNO service implements its interfaces | Not ported, since binary UNO isn't kept. Its test documents join the corpus. It comes back only if the UNO compatibility layer is built (phase 7) |
| Visual comparison ("convwatch") | `testgraphical` | small document pool and references | Renders documents and compares page images with references | Becomes the page-image oracle in section 6.3, with a much larger corpus |
| Filter test documents | `writerfilter/qa/documents`, `sw/qa/*/testdocuments`, `sc/qa/unoapi/testdocuments`, `xmloff/qa` | about 90 files, mostly .docx | Import of tables, pictures, numbering, tracked changes | Corpus for `rso-ooxml` and `rso-odf` |
| Smoke test | `test/smoketestdoc` | one end-to-end macro run | Install and basic operation | Rewritten as a CLI smoke test |

The honest picture: AOO has thin unit coverage of document logic. The behavioural specification lives in the Java functional tests and in what AOO does with real files. So the loop leans on two things: translated functional tests, and differential checks against AOO itself.

### 6.2 The loop

For every feature, in order:

1. **Pick the next tests from the ledger.** `tests/ledger.toml` lists every existing test and corpus document with its source path, the Rust test that replaces it and its status (`todo`, `red`, `green`, `pending-format`, `retired` with a reason). CI prints the counts, so progress is the number of AOO tests now green in Rust.
2. **Red.** Translate the test into Rust, keeping its name and its assertions, and run it to see it fail for the right reason. A test that passes before any code is written is a wrong translation.
3. **Green.** Write the smallest code that passes, using crates.io crates first.
4. **Refactor** with all tests green, then run the full suite, the layering check and clippy.
5. **Oracle check.** If the feature affects files or rendering, add the related corpus documents to the differential checks in 6.3 and fix any differences, each one starting as a red test.

The translated `CharacterBackColor` test, for example, becomes:

```rust
#[test]
fn character_back_color_survives_odt_round_trip() {
    let mut s = Session::new_text_document();
    s.run("writer.text.insert", json!({"text": "Hello"})).unwrap();
    s.run("writer.select.all", json!({})).unwrap();
    s.run("writer.format.set", json!({"backColor": "#00FF00"})).unwrap();
    let reopened = Session::open_bytes(&s.save_as(Format::Odt).unwrap()).unwrap();
    assert_eq!(reopened.inspect_char_at(0).back_color, Some(Color::rgb(0x00, 0xFF, 0x00)));
}
```

Its `.doc` half stays in the ledger as `pending-format` until `rso-legacy` exists.

### 6.3 Differential checks against AOO

Tests written from AOO's behaviour need AOO to tell us what the behaviour is:

- CI keeps a released AOO 4.1.x (or the fork's own build, decision 3) in a container and runs it headless over the corpus once per corpus change. Its outputs are committed as golden files: text export, ODF after a save, PDF and page images, Calc results for every formula cell.
- Rust tests compare against those goldens with `insta` snapshots. Text and XML compare exactly after normalising; page images compare with `dssim` or `image-compare` within a tolerance; formula results compare exactly for text and integers and within a stated tolerance for floating point.
- The corpus starts with every document in the suites above and grows with public sets whose licences allow it (to be checked one by one before any are added).
- `proptest` adds generated cases where AOO has rules rather than examples: ODF round-trips of random style trees, formula functions over random inputs checked against AOO's results.

### 6.4 Rules that keep it honest

- No production code without a red test. A pull request shows the test failing on the commit before.
- A failing AOO behaviour that we intend to change on purpose (a known AOO bug) is recorded in the ledger as `differs` with the reason, never silently skipped.
- Tests are never disabled to get a green build.

## 7. Reusing crates.io: what replaces each C++ module and bundled library

"Reuse" means the crate does the job; "glue" means a thin crate of ours over it; "new" means nothing suitable exists, so we write it with tests ported or written first.

### 7.1 Bundled third-party libraries

| AOO bundles | Replaced by | Status |
| --- | --- | --- |
| `icu` | `icu` (ICU4X) | reuse |
| `zlib` | `flate2` on `zlib-rs` | reuse |
| `libxml2`, `expat`, `sax`, `unoxml` | `quick-xml`, `roxmltree` | reuse |
| `libxslt`, `saxon`, `xsltml` (XSLT filters) | none mature in pure Rust (`xrust` is early) | new, or drop the XSLT-based filters; decision 8 |
| `cairo`, `basebmp`, `canvas`, `cppcanvas` | `vello` + `wgpu` on screen; `tiny-skia` or `vello_cpu` headless; `skia-safe` if decision 9 picks Skia | reuse |
| `graphite` | `harfrust` doesn't do Graphite fonts | drop (rare fonts) |
| `jpeg`, `libpng`, `vigra` | `image`, `zune-jpeg`, `png` | reuse |
| `hunspell`, `hyphen`, `mythes`, `lingucomponent` | `spellbook` (Hunspell-compatible), `hyphenation`; thesaurus reader | reuse; small new crate for MyThes files |
| `libtextcat` (language guessing) | `whatlang` | reuse |
| `coinmp` (Calc Solver) | `good_lp` with `microlp` | reuse |
| `mdds`, `boost`, `stlport`, `o3tl` | standard library, `slotmap`, `smallvec` | reuse |
| `nss`, `openssl`, `libxmlsec` (signatures, encryption) | RustCrypto (`aes`, `sha2`, `rsa`, `x509-cert`), `rustls` | reuse; new crate for XML-DSig canonicalisation |
| `curl`, `ucb` WebDAV | `ureq` or `reqwest`; `opendal` for WebDAV | reuse |
| `lucene` (help search) | `tantivy` | reuse |
| `redland` (RDF metadata) | `oxrdf` | reuse |
| `hsqldb`, `unixODBC`, `connectivity` | `rusqlite`; `odbc-api` if ODBC is still wanted | reuse; Base is phase 7 or dropped |
| `ucpp`, `idlc`, `codemaker`, `rsc` (build tools) | not needed | drop |
| `rhino`, `beanshell`, Java runtime | not carried over | drop |
| `sane`, `twain` (scanners), `epm`, `x11_extensions` | platform APIs if wanted at all | drop |
| `gtest`, `cppunit` | Rust's built-in tests, `cargo-nextest`, `insta`, `proptest`, `rstest` | reuse |

### 7.2 AOO's own modules

| AOO module | Replaced by | Status |
| --- | --- | --- |
| `sal`, `salhelper`, `osl`, `rtl` | standard library, `encoding_rs` for text encodings | reuse |
| `tools` | `rso-base` over `kurbo`, `jiff`, `url` | glue |
| `basegfx` | `kurbo`, `lyon`, `i_overlay` | glue; port its ~50 gtests first |
| `i18npool`, `i18nutil` | `icu` (ICU4X) | glue |
| `svl` number formatter | `rso-numfmt` | new; port from `svl/source/numbers` |
| `vcl` text layout and fonts | `harfrust`, `skrifa`, `fontique`, `icu_segmenter`, `unicode-bidi` | glue in `rso-fonts`; Writer's own paragraph layout is new |
| `vcl` drawing, `drawinglayer` | `rso-scene` + `vello`/`tiny-skia` | glue |
| `vcl` PDF writer | `krilla` | reuse |
| `vcl` widgets, `toolkit`, `svtools` widgets, `UnoControls` | native UIs | replaced |
| `vcl` platform back ends | `wgpu` surfaces, `gtk4`, `uniffi` | replaced |
| `accessibility`, `winaccessibility` | `accesskit` | reuse |
| `dtrans`, `fpicker` | `arboard` on GTK; native clipboard and file pickers elsewhere | reuse/native |
| `package` | `zip` + RustCrypto in `rso-odf-package` | glue |
| `xmloff` | `rso-odf` on `quick-xml` | new |
| `oox`, `writerfilter` | `rso-ooxml` on `quick-xml` | new |
| `sw` filters `ww8`, `sc` binary, `sd` binary | `rso-legacy` on `cfb` | new |
| `filter` graphics (WMF/EMF, SVG) | `usvg`/`resvg` for SVG; WMF/EMF new, or adapt `craft-metafile` from craft-libs (MIT OR Apache-2.0) | reuse + new |
| `sdext` PDF import | `hayro` (PDF parsing and rendering) | reuse |
| `sw`, `sc`, `sd`, `svx`, `editeng`, `chart2`, `starmath` | `rso-model-*`, `rso-layout-*`, `rso-formula` | new; this is the core of the work |
| `sfx2`, `framework`, `desktop` | `rso-engine`, `rso-ui-model`, apps | new |
| `configmgr`, `officecfg` | `serde` with TOML/JSON; XCU menu and command data converted once by a script | new (small) |
| `basic`, `basctl`, `scripting` | `rso-basic` interpreter over commands | new, phase 7 |
| `cppu`, `cppuhelper`, `bridges`, `stoc`, `binaryurp`, `remotebridges`, `udkapi`, `offapi` | command API, control channel, MCP | replaced |
| `l10ntools`, `extras/l10n` translations | `fluent` with the existing `.po` translations converted, or kept as `.po` | reuse |
| `slideshow`, `avmedia` | `rso-slideshow` on `wgpu`; native media players | new |
| `ucb`, `ucbhelper` | `std::fs`, `url`, `opendal` | reuse |

Every reused crate is pinned in the workspace `Cargo.toml`, checked by `cargo deny`, and wrapped behind our own crate's API, so swapping one later (for example `tiny-skia` for `skia-safe`) touches one crate.

## 8. Phased plan

Each phase ends with something that runs. Sizes are relative, not dates.

Every phase runs the loop in section 6: its features are chosen from the test ledger, each starts as a red test, and the phase is done when its ledger entries are green.

**Phase 0: foundations.** Cargo workspace with the crates of section 4.2 as empty shells and their crates.io dependencies pinned; CI on Linux, Windows and macOS with `cargo-nextest`, clippy, the layering check and `cargo deny`; the test ledger generated from the inventory in 6.1; the corpus gathered from AOO's own test folders; the AOO oracle container and its first golden files.

**Phase 1, the first milestone: headless ODT CLI.**

- `rso-odf` reads the ODF package and `content.xml`/`styles.xml`/`meta.xml` for text documents: paragraphs, spans, paragraph and character styles, lists, tables, sections, frames as anchors, and fields as text. Unknown elements and attributes are kept and written back.
- `rso convert` to `.txt`, `.html`, `.md` and back to `.odt`; `rso info`; `rso commands`; `rso mcp --headless` with read-only tools (`inspect_document`, `list_commands`).
- Tests first: the `basegfx` gtests the layout code will need, and the ODT halves of the Writer functional tests in `test/testuno/source/fvt/uno/sw` (`puretext`, `paragraph`, `table`, `field`, `bookmark`), built through the document model and checked after a save and reload.
- Done when: those ledger entries are green; it loads every ODT in the corpus without a panic; its text output matches AOO's text export on at least 99% of paragraphs; an ODT that goes through open and save opens in AOO and LibreOffice with no visible change; one binary runs on Linux, Windows and macOS.

**Phase 2: Writer layout and PDF.** Line breaking, pagination, tables, headers/footers, footnotes; `rso convert odt→pdf`, `rso render`; page images compared with AOO's PDF export.

**Phase 3: editing engine.** Session, selection, undo, change tracking; the first 100 or so Writer commands, mapped to their `.uno:` names; MCP editing tools (`execute`, `batch`, `save_document`); macro recording.

**Phase 4: first native shell, GTK 4.** It needs no FFI, so it proves the UI model, the canvas hosting, IME and accessibility fastest.

**Phase 5: the FFI shells.** WinUI and SwiftUI on macOS first (desktop), then SwiftUI on iPadOS/iOS and Compose on Android with the mobile chrome.

**Phase 6: Calc and Impress/Draw.** Sheet model, formula engine (checked against AOO's interpreter on generated test sheets), ODS; then shapes, slides and slideshow, ODP.

**Phase 7: breadth.** OOXML, legacy binary formats, charts, printing, StarBasic compatibility, extensions, Base if still wanted.

## 9. Risks

- **Scope.** Writer, Calc, svx and Impress alone are about 2.2 million lines. Without a clear cut of features for the first release, the rewrite never ships. WordCraft shows a Writer-class Rust word processor is about half a million lines.
- **Layout fidelity.** Matching AOO's line breaking and pagination closely enough that existing documents don't reflow is the hardest single problem. The oracle comparisons exist to catch it early.
- **Text input and IME** across four platform protocols, especially for CJK and on mobile.
- **FFI maturity on Windows.** UniFFI's C# generator is a community project; if it lags, the fallback is a hand-written C ABI with a small C# wrapper, or C++/WinRT instead of C#.
- **Accessibility** of a custom-drawn canvas has to be built in from phase 4, not added later.
- **Four UIs to maintain.** The UI-as-data design and the narrow FFI surface are the main defences.
- **Duplicated effort with WordCraft, GridCraft and DeckCraft**, which already solve much of the engine side under compatible licences (decision 2).
- **Thin existing tests.** Most of AOO's unit tests cover `sal`, which disappears. The real specification is 379 Java functional tests plus AOO's behaviour on files, so the oracle harness and the corpus are as important as the code.
- **Crates we depend on changing under us.** Several key crates (`vello`, `harfrust`, `krilla`, `wgpu`) are pre-1.0 and change their APIs often. Pinning versions and keeping each behind one of our own crates limits the damage.
- **Team size.** The phases assume a small team; the order puts the most reusable work (engine, CLI, MCP) first so it pays off even if the UIs come slowly.

## 10. Licensing

- The fork's code is Apache-2.0. Rust code translated from it is a derivative work, so the new crates should be **Apache-2.0**, keep AOO's `LICENSE` and `NOTICE`, and say in each crate which AOO module it was ported from.
- Code written fresh, with no AOO source behind it, could be dual MIT OR Apache-2.0 like the ArtCraft crates; mixing the two in one workspace is fine but needs per-crate clarity.
- "Apache OpenOffice" and "OpenOffice" are trademarks of the Apache Software Foundation. The product and its binaries need a different name (decision 6).
- WordCraft, GridCraft, DeckCraft and craft-libs are MIT OR Apache-2.0, so their crates can be used or adapted with attribution. Their names and branding cannot.
- GTK 4 is LGPL-2.1 and fine to link dynamically. Dependencies get checked by `cargo deny`; GPL dependencies are kept out of the core so the whole stays distributable under Apache-2.0.
- AOO's bundled third-party code in `ext_sources`/`main/*` is not carried over; Rust crates replace it.

## 11. Decisions for Kevin

1. **Port or wrap.** Recommended: port into a new Rust core with AOO as the oracle (section 5), rather than new VCL back ends under the existing C++ apps.
2. **Build on ArtCraft's crates or write our own.** WordCraft's layout, docx and engine crates (and GridCraft/DeckCraft) are licence-compatible. Reusing them would shorten phases 2 and 3 a lot, at the cost of depending on another team's design and egui-oriented assumptions. Writing our own keeps ODF and AOO behaviour as the centre.
3. **The C++20/CMake work already in the fork.** Keep it going as the oracle and maintenance line, or pause it and use a released AOO 4.1.x as the oracle.
4. **Where the Rust code lives.** A `rust/` folder in AppThere/openoffice on a new branch, or a new repository.
5. **First application and format priority.** Recommended: Writer first, ODF before OOXML.
6. **Product name**, since "OpenOffice" can't be used for the new binaries. Settled on 18 December 2026 for the crates and the binary: `rso`. The display name is still open.
7. **Which platform ships first** after GTK 4: WinUI, macOS or a mobile app.
8. **XSLT-based filters** (DocBook, MS Office 2003 XML, XHTML export and others). No mature pure-Rust XSLT engine exists, so they are dropped, rewritten as Rust code, or kept by calling an external XSLT tool.
9. **Drawing library.** Recommended: `vello` on `wgpu` for the on-screen canvas and `tiny-skia` for headless rendering, both pure Rust. The alternative is `skia-safe` (bindings to Google's C++ Skia): more mature and closer to what browsers do, but it brings a large C++ build back into every platform, including Android and iOS.

Once these are settled, the next step is scaffolding the phase 0 workspace and phase 1 CLI, which waits for your go-ahead.

## Sources

- AppThere/openoffice, `trunk` at `7246410b`: <https://github.com/AppThere/openoffice>
- WordCraft README, architecture and agent sections: <https://github.com/storytold/wordcraft>
- WordCraft control protocol: <https://github.com/storytold/wordcraft/blob/main/docs/control-protocol.md>
- WordCraft MCP server: <https://github.com/storytold/wordcraft/blob/main/docs/mcp.md>
- Review of ArtCraft's Crafting Apps CLI and MCP: <https://jacar.es/en/artcraft-crafting-apps-open-source-rust/>
