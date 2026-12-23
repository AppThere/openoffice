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

# Rust rewrite (phase 1: headless ODT CLI)

A Rust port of Apache OpenOffice, built test-first against AOO's own test suites. The full plan is
in [docs/PLAN.md](docs/PLAN.md).

> **Name.** The binary is `rso` and the crates use the `rso-` prefix. "OpenOffice" is an Apache
> trademark and can't be the new product's name; the display name shown to people is still open.

## Layout

Every crate of the plan exists. Most are empty shells until their first ported test goes red;
`rso-base`, `rso-geom`, `rso-engine` and `rso-cli` have code.

| Layer | Crates | Built on |
| --- | --- | --- |
| 0 | `rso-base`, `rso-i18n`, `rso-fonts` | std, ICU4X, skrifa, fontique |
| 1 | `rso-geom` (replaces `main/basegfx`), `rso-model-core`, `rso-model-text`, `rso-model-sheet`, `rso-model-draw`, `rso-model-chart`, `rso-formula`, `rso-numfmt` | kurbo, i_overlay |
| 2 | `rso-odf`, `rso-odf-package`, `rso-ooxml`, `rso-formats`, `rso-legacy` | quick-xml, zip, cfb |
| 3 | `rso-layout-text`, `rso-layout-sheet`, `rso-scene`, `rso-render`, `rso-pdf` | harfrust, vello, tiny-skia, krilla |
| 4 | `rso-engine`: the command registry every front end shares | serde_json, schemars |
| 5 | `rso-control`, `rso-mcp` | tokio, rmcp |
| 6 | `rso-ui-model`, `rso-ffi`, `rso-surface`, `rso-a11y` | uniffi, wgpu, AccessKit |
| 7 | `rso-cli`, the `rso` binary | clap |
| | `xtask`: build chores | toml, serde |

The crates.io versions are pinned once, in the workspace `Cargo.toml`. `rso-gtk` is left out
until CI installs GTK 4.

A crate may only depend on crates in lower layers. `cargo xtask layers` checks this, using
`package.metadata.rso.layer` in each `Cargo.toml`.

## The loop

1. Pick a `todo` entry in [`tests/ledger.toml`](tests/ledger.toml): one AOO test.
2. **Red.** Port it as a Rust test that names its AOO source, keeping AOO's assertions. Commit it
   failing and set the entry to `red`.
3. **Green.** Write the least code that passes, reusing a crates.io crate wherever one exists.
4. **Refactor.** Then set the entry to `green` with the Rust test's path.

`retired` means the AOO test checks something Rust's standard library or a reused crate now owns
(all of `sal`, for example). `differs` means we deliberately behave differently, with a note.

## Commands

```sh
cargo test --workspace         # every test
cargo xtask ledger --summary   # rebuild the ledger and print counts by status
cargo xtask ledger --check     # what CI runs: ledger fresh, every green entry has its test
cargo xtask layers             # dependency direction, and every planned crate in its layer
cargo xtask corpus --check     # the corpus list matches AOO's test documents
cargo deny check               # licences, advisories, sources
cargo run -p rso-cli -- commands
cargo run -p rso-cli -- run --cmd app.version
```

## Comparing against AOO

[`oracle/`](oracle/README.md) runs Apache OpenOffice 4.1.17 headless over the corpus and keeps its
output as golden files in `tests/golden/`.

## Licence

Apache-2.0, as AOO. Code ported from AOO keeps the Apache Software Foundation's notice; see
[NOTICE](NOTICE).
