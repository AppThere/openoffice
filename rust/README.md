# Rust rewrite (phase 0)

A Rust port of Apache OpenOffice, built test-first against AOO's own test suites. The full plan is
in [docs/PLAN.md](docs/PLAN.md).

> **Placeholder name.** `oo` (the binary) and the `oo-` crate prefix are stand-ins until a product
> name is chosen. "OpenOffice" is an Apache trademark and can't be the new product's name. Renaming
> is a search and replace in this directory.

## Layout

Every crate of the plan exists. Most are empty shells until their first ported test goes red;
`oo-base`, `oo-geom`, `oo-engine` and `oo-cli` have code.

| Layer | Crates | Built on |
|---|---|---|
| 0 | `oo-base`, `oo-i18n`, `oo-fonts` | std, ICU4X, skrifa, fontique |
| 1 | `oo-geom` (replaces `main/basegfx`), `oo-model-core`, `oo-model-text`, `oo-model-sheet`, `oo-model-draw`, `oo-model-chart`, `oo-formula`, `oo-numfmt` | kurbo, i_overlay |
| 2 | `oo-odf`, `oo-odf-package`, `oo-ooxml`, `oo-formats`, `oo-legacy` | quick-xml, zip, cfb |
| 3 | `oo-layout-text`, `oo-layout-sheet`, `oo-scene`, `oo-render`, `oo-pdf` | harfrust, vello, tiny-skia, krilla |
| 4 | `oo-engine`: the command registry every front end shares | serde_json, schemars |
| 5 | `oo-control`, `oo-mcp` | tokio, rmcp |
| 6 | `oo-ui-model`, `oo-ffi`, `oo-surface`, `oo-a11y` | uniffi, wgpu, AccessKit |
| 7 | `oo-cli`, the `oo` binary | clap |
| | `xtask`: build chores | toml, serde |

The crates.io versions are pinned once, in the workspace `Cargo.toml`. `oo-gtk` is left out
until CI installs GTK 4.

A crate may only depend on crates in lower layers. `cargo xtask layers` checks this, using
`package.metadata.oo.layer` in each `Cargo.toml`.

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
cargo run -p oo-cli -- commands
cargo run -p oo-cli -- run --cmd app.version
```

## Comparing against AOO

[`oracle/`](oracle/README.md) runs Apache OpenOffice 4.1.17 headless over the corpus and keeps its
output as golden files in `tests/golden/`.

## Licence

Apache-2.0, as AOO. Code ported from AOO keeps the Apache Software Foundation's notice; see
[NOTICE](NOTICE).
