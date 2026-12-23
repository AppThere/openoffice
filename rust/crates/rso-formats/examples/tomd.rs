//! Dev helper: print the Markdown export of a Writer file.
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let d = rso_odf::OdtDocument::open(&std::fs::read(path).unwrap()).unwrap();
    print!("{}", rso_formats::md::export(&d.text));
}
