fn main() {
    let path = std::env::args().nth(1).unwrap();
    let doc = rso_odf::OdtDocument::open(&std::fs::read(path).unwrap()).unwrap();
    print!("{}", rso_formats::txt::export(&doc.text));
}
