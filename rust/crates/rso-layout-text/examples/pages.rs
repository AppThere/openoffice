//! Prints the pages an ODT lays out to: size and the baseline of each text run.
//! `cargo run -p rso-layout-text --example pages -- file.odt [--runs]`

use rso_fonts::FontDb;
use rso_layout_text::{Compat, Options, layout};
use rso_odf::text::OdtDocument;
use rso_scene::Item;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bytes = std::fs::read(&args[1]).expect("reads");
    let d = OdtDocument::open(&bytes).expect("opens");
    let fonts = FontDb::new();
    let settings = d.package.read("settings.xml").ok().flatten().map(<[u8]>::to_vec);
    let pkg = &d.package;
    let res = |p: &str| {
        pkg.read(p)
            .ok()
            .flatten()
            .map(|b| std::sync::Arc::new(b.to_vec()))
    };
    let opts = Options {
        fonts: &fonts,
        resources: &res,
        compat: Compat::from_settings(settings.as_deref()),
    };
    let laid = layout(&d.text, &opts);
    println!("pages {}", laid.pages.len());
    if args.iter().any(|a| a == "--runs") {
        for (i, p) in laid.pages.iter().enumerate() {
            println!("page {} {:.2}x{:.2}", i + 1, p.width, p.height);
            fn walk(items: &[Item]) {
                for it in items {
                    match it {
                        Item::Glyphs(r) => println!("  {:8.2} {:8.2} {}", r.x, r.y, r.text),
                        Item::Clip { items, .. } => walk(items),
                        _ => {}
                    }
                }
            }
            walk(&p.items);
        }
    }
}
