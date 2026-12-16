# Rust rewrite (phase 0)

A Rust port of Apache OpenOffice, built test-first against AOO's own test suites. The full plan is
in [docs/PLAN.md](docs/PLAN.md).

> **Placeholder name.** `oo` (the binary) and the `oo-` crate prefix are stand-ins until a product
> name is chosen. "OpenOffice" is an Apache trademark and can't be the new product's name. Renaming
> is a search and replace in this directory.

## Layout

| Crate | Layer | Replaces | Built on |
|---|---|---|---|
| `oo-base` | 0 | `rtl::math`, `basegfx::fTools` | std |
| `oo-geom` | 1 | `main/basegfx` | kurbo |
| `oo-engine` | 4 | the `.uno:` dispatch layer | serde_json, thiserror |
| `oo-cli` | 6 | `soffice -headless` | clap |
| `xtask` | | build chores | toml, serde |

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
cargo xtask layers             # dependency direction
cargo run -p oo-cli -- commands
cargo run -p oo-cli -- run --cmd app.version
```

## Licence

Apache-2.0, as AOO. Code ported from AOO keeps the Apache Software Foundation's notice; see
[NOTICE](NOTICE).
