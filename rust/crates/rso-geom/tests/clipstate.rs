//! Ported from `main/basegfx/test/clipstate.cxx` (AOO gtest suite `clipstate`).
//!
//! AOO checks union and subtract; intersect, xor and the mixed clip are disabled
//! (`RUN_OLD_FAILING_TESTS 0`) because their expected strings no longer match what AOO produces.
//! The ports check those against AOO 4.1.17's actual output for the same calls (see
//! `common::aoo`).

mod common;

use common::{aoo, export, import};
use rso_geom::Rect;
use rso_geom::clipstate::ClipState;

/// `B2DRange(x1, y1, x2, y2)`, which orders its corners.
fn range(x1: f64, y1: f64, x2: f64, y2: f64) -> Rect {
    Rect::new(x1, y1, x2, y2).abs()
}

struct Fixture {
    union1: ClipState,
    union2: ClipState,
    intersect: ClipState,
    xor: ClipState,
    subtract: ClipState,
}

/// `clipstate::SetUp`.
fn fixture() -> Fixture {
    let center = range(100.0, 100.0, -100.0, -100.0);
    let north = range(-10.0, -110.0, 10.0, -90.0);
    let west = range(-110.0, -10.0, -90.0, 10.0);
    let south = range(-10.0, 110.0, 10.0, 90.0);
    let east = range(110.0, -10.0, 90.0, 10.0);
    let all = [center, north, west, south, east];

    let mut union1 = ClipState::new();
    let mut union2 = ClipState::new();
    union2.make_null();
    let mut intersect = ClipState::new();
    let mut xor = ClipState::new();
    xor.make_null();
    for r in all {
        union1.union_range(r);
        union2.union_range(r);
        intersect.intersect_range(r);
        xor.xor_range(r);
    }
    let mut subtract = ClipState::new();
    subtract.intersect_range(center);
    for r in [north, west, south, east] {
        subtract.subtract_range(r);
    }
    Fixture {
        union1,
        union2,
        intersect,
        xor,
        subtract,
    }
}

/// `clipstate::verifyPoly`: the clip polygon, written out and read back, equals `svg`'s.
fn verify_poly(name: &str, svg: &str, to_test: &mut ClipState) {
    let written = export(&to_test.clip_poly());
    assert_eq!(import(&written), import(svg), "{name}: {written}");
}

/// `clipstate.verifySimpleRange`
#[test]
fn verify_simple_range() {
    let union_svg = "m100 10v90h-90v10h-20v-10h-90v-90h-10v-20h10v-90h90v-10h20v10h90v90h10v20z";
    let subtract_svg = "m-90 10v-20h-10v-90h90v10h20v-10h90v90h-10v20h10v90h-90v-10h-20v10h-90v-90z";
    let mut f = fixture();

    assert!(
        f.union1.is_cleared(),
        "cleared clip stays empty under union operation"
    );
    assert_eq!(aoo("clip.union1.cleared"), "1");
    verify_poly("union", union_svg, &mut f.union2);
    // Disabled in AOO, whose expectation was
    // "m-100 10v-20h10v20zm80 90v-10h20v10zm-20-190v-10h20v10zm80 100v-20h10v20z".
    verify_poly("intersect", aoo("clip.intersect"), &mut f.intersect);
    // Disabled in AOO, whose expectation was "m-100 10h10v-20h-10zm90 110h20v-10h-20zm0-180h20v-10h-20z
    // m100 110h10v-20h-10zm10 20v90h-90v10h-20v-10h-90v-90h-10v-20h10v-90h90v-10h20v10h90v90h10v20z".
    verify_poly("xor", aoo("clip.xor"), &mut f.xor);
    verify_poly("subtract", subtract_svg, &mut f.subtract);

    // AOO's own output for the two it checks, letter for letter.
    assert_eq!(export(&f.union2.clip_poly()), aoo("clip.union"));
    assert_eq!(export(&f.subtract.clip_poly()), aoo("clip.subtract"));
}

/// `clipstate.verifyMixedClips`
#[test]
fn verify_mixed_clips() {
    let union_svg = "m100 10v90h-90v10h-20v-10h-90v-90h-10v-20h10v-90h90v-10h20v10h90v90h10v20z";
    let mut mixed = ClipState::new();
    mixed.intersect_poly_polygon(&import(union_svg));
    mixed.subtract_range(range(-20.0, -150.0, 20.0, 0.0));
    mixed.subtract_range(range(-150.0, -20.0, 0.0, 20.0));
    mixed.xor_range(range(-150.0, -150.0, 150.0, 150.0));
    // Disabled in AOO, whose expectation was "m0 0v20h-100v80h90v10h20v-10h90v-90h10v-20h-10v-90
    // h-80v100zm-40-20v-80h-80v80zm-50 170v-300h300v300z".
    verify_poly("mixed clip", aoo("clip.mixed"), &mut mixed);
}
