//! Shared by the clipper test ports: what AOO 4.1.17's own `libbasegfx` produced for the same
//! inputs, recorded by `rust/oracle/basegfx` into `tests/data/aoo-clipper.tsv`.

#![allow(dead_code)] // each test file uses a different part

use rso_geom::PolyPolygon;
use rso_geom::svg::{export_svg_d, import_svg_d};

/// The recorded output named `name`, as AOO's `exportToSvgD(poly, true, true, false)` wrote it.
pub fn aoo(name: &str) -> &'static str {
    include_str!("../data/aoo-clipper.tsv")
        .lines()
        .map(|line| line.trim_end_matches('\r'))
        .find_map(|line| {
            let (key, value) = line.split_once('\t')?;
            (key == name).then_some(value)
        })
        .unwrap_or_else(|| panic!("no AOO output recorded for {name}"))
}

/// `exportToSvgD(poly, true, true, false)`, as every clipper test writes its results.
pub fn export(poly: &PolyPolygon) -> String {
    export_svg_d(poly, true, true, false)
}

/// `importFromSvgD(poly, svg, false, 0)`.
pub fn import(svg: &str) -> PolyPolygon {
    import_svg_d(svg, false).expect("valid svg:d")
}
