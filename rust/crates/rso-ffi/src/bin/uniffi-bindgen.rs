//! `cargo run -p rso-ffi --features bindgen --bin uniffi-bindgen -- generate --library
//! target/debug/librso_ffi.so --language swift --out-dir out`
fn main() {
    uniffi::uniffi_bindgen_main()
}
