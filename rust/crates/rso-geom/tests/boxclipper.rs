//! Ported from `main/basegfx/test/boxclipper.cxx` (AOO gtest suite `boxclipper`).
//!
//! `validatePoly` checks, as in AOO, that the box clipper and the generic polygon cutter agree.
//! `verifyPoly` is disabled in AOO (`RUN_OLD_FAILING_TESTS 0`) because its expected strings no
//! longer match what AOO produces, and `getPolyPolygon` only dumps its results; the ports check
//! both against AOO 4.1.17's actual output for the same ranges (see `common::aoo`).

mod common;

use common::{aoo, export, import};
use rso_geom::tools::{orientation, polygon_from_rect, remove_neutral_points};
use rso_geom::{Orientation, Point, PolyPolygon, PolyRange, Polygon, Rect, cutter};

/// The random ranges AOO builds without `GENERATE_RANDOM`, one rectangle per subpath.
const RANDOM_SVG: &str = "m394 783h404v57h-404zm-197-505h571v576h-571zm356-634h75v200h-75zm-40-113h403v588h-403zm93-811h111v494h-111zm-364-619h562v121h-562zm-134-8h292v27h-292zm110 356h621v486h-621zm78-386h228v25h-228zm475-345h201v201h-201zm-2-93h122v126h-122zm-417-243h567v524h-567zm-266-738h863v456h-863zm262-333h315v698h-315zm-328-826h43v393h-43zm830-219h120v664h-120zm-311-636h221v109h-221zm-500 137h628v19h-628zm681-94h211v493h-211zm-366-646h384v355h-384zm-189-199h715v247h-715zm165-459h563v601h-563zm258-479h98v606h-98zm270-517h65v218h-65zm-44-259h96v286h-96zm-599-202h705v468h-705zm216-803h450v494h-450zm-150-22h26v167h-26zm-55-599h50v260h-50zm190-278h490v387h-490zm-290-453h634v392h-634zm257 189h552v300h-552zm-151-690h136v455h-136zm12-597h488v432h-488zm501-459h48v39h-48zm-224-112h429v22h-429zm-281 102h492v621h-492zm519-158h208v17h-208zm-681-563h56v427h-56zm126-451h615v392h-615zm-47-410h598v522h-598zm-32 316h79v110h-79zm-71-129h18v127h-18zm126-993h743v589h-743zm211-430h428v750h-428zm61-554h100v220h-100zm-353-49h658v157h-658zm778-383h115v272h-115zm-249-541h119v712h-119zm203 86h94v40h-94z";

/// `B2DRange(x1, y1, x2, y2)`, which orders its corners.
fn range(x1: f64, y1: f64, x2: f64, y2: f64) -> Rect {
    Rect::new(x1, y1, x2, y2).abs()
}

fn poly_range(rects: &[Rect]) -> PolyRange {
    let mut r = PolyRange::new();
    for &rect in rects {
        r.append_element(rect, Orientation::Negative);
    }
    r
}

/// `boxclipper::SetUp`, by the names the tests print.
fn fixture() -> Vec<(&'static str, PolyRange)> {
    let center = range(100.0, 100.0, -100.0, -100.0);
    let offside = range(800.0, 800.0, 1000.0, 1000.0);
    let north = range(100.0, 0.0, -100.0, -200.0);
    let south = range(100.0, 200.0, -100.0, 0.0);
    let east = range(0.0, 100.0, 200.0, -100.0);
    let west = range(-200.0, 100.0, 0.0, -100.0);
    let north_east = range(0.0, 0.0, 200.0, -200.0);
    let south_east = range(0.0, 0.0, 200.0, 200.0);
    let south_west = range(0.0, 0.0, -200.0, 200.0);
    let north_west = range(0.0, 0.0, -200.0, -200.0);
    let north2 = range(-150.0, 50.0, 150.0, 350.0);
    let south2 = range(-150.0, -50.0, 150.0, -350.0);
    let east2 = range(50.0, -150.0, 350.0, 150.0);
    let west2 = range(-50.0, -150.0, -350.0, 150.0);

    let ring = [north2, east2, south2];
    let ring2 = [north2, east2, south2, west2];
    let extra_strip = [north2, east2, south2, west2, range(0.0, -25.0, 200.0, 25.0)];
    let complex = [
        center, offside, center, north, east, south, west, north_east, south_east, south_west, north_west,
    ];

    let mut random = PolyRange::new();
    for polygon in import(RANDOM_SVG).iter() {
        let bounds = polygon.bounds().expect("a rectangle");
        random.append_element(bounds, Orientation::Negative);
    }

    vec![
        ("disjunct", poly_range(&[center, offside])),
        ("equal", poly_range(&[center, center])),
        ("intersectionN", poly_range(&[center, north])),
        ("intersectionE", poly_range(&[center, east])),
        ("intersectionS", poly_range(&[center, south])),
        ("intersectionW", poly_range(&[center, west])),
        ("intersectionNE", poly_range(&[center, north_east])),
        ("intersectionSE", poly_range(&[center, south_east])),
        ("intersectionSW", poly_range(&[center, south_west])),
        ("intersectionNW", poly_range(&[center, north_west])),
        ("ringIntersection", poly_range(&ring)),
        ("ringIntersection2", poly_range(&ring2)),
        ("ringIntersectExtraStrip", poly_range(&extra_strip)),
        ("complexIntersections", poly_range(&complex)),
        ("randomIntersections", random),
    ]
}

/// The `compare` helper: by x, then y, exactly.
fn less(left: Point, right: Point) -> bool {
    left.x < right.x || (left.x == right.x && left.y < right.y)
}

/// `boxclipper::normalizePoly`: positive orientation, no neutral points, each polygon starting at
/// its smallest point and the polygons sorted by that point, so equal shapes compare equal.
fn normalize_poly(poly: &PolyPolygon) -> PolyPolygon {
    let mut res = PolyPolygon::new();
    for polygon in poly.iter() {
        let mut tmp = polygon.clone();
        if orientation(&tmp) == Orientation::Negative {
            tmp.flip();
        }
        let tmp = remove_neutral_points(&tmp);
        let points: Vec<Point> = (0..tmp.count()).map(|i| tmp.point(i)).collect();
        let mut smallest = None;
        for (i, &p) in points.iter().enumerate() {
            if smallest.is_none_or(|s: usize| less(p, points[s])) {
                smallest = Some(i);
            }
        }
        let mut rotated = Polygon::new();
        let start = smallest.unwrap_or(0);
        for &p in points[start..].iter().chain(&points[..start]) {
            rotated.append(p);
        }
        rotated.set_closed(tmp.is_closed());
        res.append(rotated);
    }
    let res = cutter::strip_neutral_polygons(&res);
    let mut sorted: Vec<Polygon> = res.iter().cloned().collect();
    sorted.sort_by(|a, b| {
        if less(a.point(0), b.point(0)) {
            std::cmp::Ordering::Less
        } else if less(b.point(0), a.point(0)) {
            std::cmp::Ordering::Greater
        } else {
            std::cmp::Ordering::Equal
        }
    });
    let mut out = PolyPolygon::new();
    for polygon in sorted {
        out.append(polygon);
    }
    out
}

/// `boxclipper::validatePoly`: the box clipper and the generic cutter give the same shape.
fn validate_poly(name: &str, ranges: &PolyRange) {
    let mut generic_clip = PolyPolygon::new();
    for i in 0..ranges.count() {
        let (rect, orient) = ranges.element(i);
        let mut polygon = polygon_from_rect(rect);
        if orient == Orientation::Negative {
            polygon.flip();
        }
        generic_clip.append(polygon);
    }
    let box_clip_result = ranges.solve_crossovers();
    let box_clip_svg = export(&normalize_poly(&box_clip_result));
    let generic_clip = cutter::solve_crossovers(&generic_clip);
    let generic_clip_svg = export(&normalize_poly(&generic_clip));
    assert_eq!(generic_clip_svg, box_clip_svg, "{name}");

    // AOO's own results for the same ranges, letter for letter.
    assert_eq!(
        export(&box_clip_result),
        aoo(&format!("box.{name}")),
        "{name} box clipper"
    );
    assert_eq!(
        export(&generic_clip),
        aoo(&format!("generic.{name}")),
        "{name} generic clipper"
    );
}

/// `boxclipper.validatePoly`
#[test]
fn validate_poly_test() {
    for (name, ranges) in fixture().iter().take(10) {
        validate_poly(name, ranges);
    }
}

/// `boxclipper.verifyPoly`
///
/// AOO compares each result, normalised, with a hand-written expectation, but every check is
/// disabled. The port compares each with what AOO itself produces for the same ranges.
#[test]
fn verify_poly() {
    for (name, ranges) in fixture() {
        let expected = import(aoo(&format!("box.{name}")));
        let written = export(&ranges.solve_crossovers());
        assert_eq!(
            normalize_poly(&import(&written)),
            normalize_poly(&expected),
            "{name}"
        );
    }
}

/// `boxclipper.getPolyPolygon`
///
/// AOO only prints the results and asserts `true`; the port checks each against AOO's output.
#[test]
fn get_poly_polygon() {
    for (name, ranges) in fixture() {
        let written = export(&ranges.solve_crossovers());
        assert_eq!(written, aoo(&format!("box.{name}")), "{name}");
    }
}
