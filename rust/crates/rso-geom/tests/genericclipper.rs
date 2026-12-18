//! Ported from `main/basegfx/test/genericclipper.cxx` (AOO gtest suite `genericclipper`).
//!
//! AOO checks `validateAnd` only; the other three are disabled (`RUN_OLD_FAILING_TESTS 0`) because
//! their expected strings no longer match what AOO produces. The ports check all four against
//! AOO 4.1.17's actual output for the same inputs (see `common::aoo`).

mod common;

use common::{aoo, export};
use rso_geom::cutter::{
    prepare_polygon_for_polygon_operation, solve_polygon_operation_and, solve_polygon_operation_diff,
    solve_polygon_operation_or, solve_polygon_operation_xor,
};
use rso_geom::tools::polygon_from_rect;
use rso_geom::{Point, PolyPolygon, Polygon, Rect};

/// `genericclipper::SetUp` and the first half of `validate`: both inputs prepared for a polygon
/// operation.
fn inputs() -> (PolyPolygon, PolyPolygon) {
    let mut self_intersecting = Polygon::new();
    for (x, y) in [
        (0.0, 0.0),
        (0.0, 100.0),
        (75.0, 100.0),
        (75.0, 50.0),
        (25.0, 50.0),
        (25.0, 150.0),
        (100.0, 150.0),
        (100.0, 0.0),
    ] {
        self_intersecting.append(Point::new(x, y));
    }
    self_intersecting.set_closed(true);
    let shifted_rectangle = polygon_from_rect(Rect::new(0.0, 90.0, 20.0, 150.0));

    let lhs = prepare_polygon_for_polygon_operation(&self_intersecting);
    let rhs = prepare_polygon_for_polygon_operation(&shifted_rectangle);
    assert_eq!(export(&lhs), aoo("generic.lhs"), "input LHS");
    assert_eq!(export(&rhs), aoo("generic.rhs"), "input RHS");
    (lhs, rhs)
}

fn validate(name: &str, valid_svg_d: &str, op: fn(&PolyPolygon, &PolyPolygon) -> PolyPolygon) {
    let (lhs, rhs) = inputs();
    assert_eq!(export(&op(&lhs, &rhs)), valid_svg_d, "{name}");
}

/// `genericclipper.validateOr`
#[test]
fn validate_or() {
    // AOO's disabled expectation was "m0 0h100v150h-75v-50h-5v50h-20v-50-10zm75 10v-50h-50v50z".
    validate("validateOr", aoo("generic.or"), solve_polygon_operation_or);
}

/// `genericclipper.validateXor`
#[test]
fn validate_xor() {
    validate("validateXor", aoo("generic.xor"), solve_polygon_operation_xor);
}

/// `genericclipper.validateAnd`
#[test]
fn validate_and() {
    let valid = "m0 100v-10h20v10z";
    assert_eq!(valid, aoo("generic.and"));
    validate("validateAnd", valid, solve_polygon_operation_and);
}

/// `genericclipper.validateDiff`
#[test]
fn validate_diff() {
    validate("validateDiff", aoo("generic.diff"), solve_polygon_operation_diff);
}
