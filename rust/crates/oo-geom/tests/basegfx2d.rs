//! Ported from `main/basegfx/test/basegfx2d.cxx` (AOO gtest suite `basegfx2d`).
//!
//! Each test names the AOO fixture and test it replaces, so `cargo xtask ledger` can match them.
//! Assertions keep AOO's comparisons: matrices with `fTools::equal`, points and colours exactly.

use std::f64::consts::PI;

use oo_geom::color::{hsl_to_rgb, hsv_to_rgb, rgb_to_ciexyz, rgb_to_hsl, rgb_to_hsv};
use oo_geom::tools::{is_rectangle, polygon_from_rect};
use oo_geom::{Color, Continuity, HomMatrix, Point, Polygon, Rect};

// ---------------------------------------------------------------------------------------------
// b2dhommatrix (basegfx2d.cxx:514-825)

fn matrix(values: &[(usize, usize, f64)]) -> HomMatrix {
    let mut m = HomMatrix::identity();
    for &(r, c, v) in values {
        m.set(r, c, v);
    }
    m
}

struct Fixture {
    identity: HomMatrix,
    scale: HomMatrix,
    translate: HomMatrix,
    shear: HomMatrix,
    affine: HomMatrix,
    perspective: HomMatrix,
}

/// `b2dhommatrix::SetUp`.
fn fixture() -> Fixture {
    Fixture {
        identity: matrix(&[
            (0, 0, 1.0),
            (0, 1, 0.0),
            (0, 2, 0.0),
            (1, 0, 0.0),
            (1, 1, 1.0),
            (1, 2, 0.0),
        ]),
        scale: matrix(&[(0, 0, 2.0), (1, 1, 20.0)]),
        translate: matrix(&[(0, 2, 20.0), (1, 2, 2.0)]),
        shear: matrix(&[(0, 1, 3.0), (1, 0, 7.0), (1, 1, 22.0)]),
        affine: matrix(&[
            (0, 0, 1.0),
            (0, 1, 2.0),
            (0, 2, 3.0),
            (1, 0, 4.0),
            (1, 1, 5.0),
            (1, 2, 6.0),
        ]),
        perspective: matrix(&[
            (0, 0, 1.0),
            (0, 1, 2.0),
            (0, 2, 3.0),
            (1, 0, 4.0),
            (1, 1, 5.0),
            (1, 2, 6.0),
            (2, 0, 7.0),
            (2, 1, 8.0),
            (2, 2, 9.0),
        ]),
    }
}

/// `b2dhommatrix.equal`
#[test]
fn b2dhommatrix_equal() {
    let a = fixture();
    let b = fixture();
    assert_eq!(a.identity, b.identity, "operator==: identity matrix");
    assert_eq!(a.scale, b.scale, "operator==: scale matrix");
    assert_eq!(a.translate, b.translate, "operator==: translate matrix");
    assert_eq!(a.shear, b.shear, "operator==: shear matrix");
    assert_eq!(a.affine, b.affine, "operator==: affine matrix");
    assert_eq!(a.perspective, b.perspective, "operator==: perspective matrix");
    // Not in the AOO test, but the inverse of what it checks: different matrices differ.
    assert_ne!(a.affine, a.perspective);
}

/// `b2dhommatrix.identity`
#[test]
fn b2dhommatrix_identity() {
    assert_eq!(fixture().identity, HomMatrix::default(), "identity");
    assert!(HomMatrix::default().is_identity());
}

/// `b2dhommatrix.scale`
#[test]
fn b2dhommatrix_scale() {
    let mut mat = HomMatrix::default();
    mat.scale(2.0, 20.0);
    assert_eq!(fixture().scale, mat, "scale");
}

/// `b2dhommatrix.translate`
#[test]
fn b2dhommatrix_translate() {
    let mut mat = HomMatrix::default();
    mat.translate(20.0, 2.0);
    assert_eq!(fixture().translate, mat, "translate");
}

/// `b2dhommatrix.shear`
#[test]
fn b2dhommatrix_shear() {
    let mut mat = HomMatrix::default();
    mat.shear_x(3.0);
    mat.shear_y(7.0);
    assert_eq!(fixture().shear, mat, "shear");
}

/// `b2dhommatrix.multiply`
#[test]
fn b2dhommatrix_multiply() {
    let f = fixture();
    let affine_affine = matrix(&[
        (0, 0, 9.0),
        (0, 1, 12.0),
        (0, 2, 18.0),
        (1, 0, 24.0),
        (1, 1, 33.0),
        (1, 2, 48.0),
    ]);
    let full = |v: [f64; 9]| {
        let mut m = HomMatrix::identity();
        for (i, x) in v.into_iter().enumerate() {
            m.set(i / 3, i % 3, x);
        }
        m
    };
    let affine_perspective = full([30.0, 36.0, 42.0, 66.0, 81.0, 96.0, 7.0, 8.0, 9.0]);
    let perspective_affine = full([9.0, 12.0, 18.0, 24.0, 33.0, 48.0, 39.0, 54.0, 78.0]);
    let perspective_perspective = full([30.0, 36.0, 42.0, 66.0, 81.0, 96.0, 102.0, 126.0, 150.0]);

    let mut temp = f.affine;
    temp.multiply(&f.affine);
    assert_eq!(temp, affine_affine, "multiply: both compact");

    let mut temp = f.perspective;
    temp.multiply(&f.affine);
    assert_eq!(temp, affine_perspective, "multiply: first compact");

    let mut temp = f.affine;
    temp.multiply(&f.perspective);
    assert_eq!(temp, perspective_affine, "multiply: second compact");

    let mut temp = f.perspective;
    temp.multiply(&f.perspective);
    assert_eq!(temp, perspective_perspective, "multiply: none compact");
}

/// `b2dhommatrix::impFillMatrix`
fn fill_matrix(scale_x: f64, scale_y: f64, shear_x: f64, rotate: f64) -> HomMatrix {
    let mut m = HomMatrix::identity();
    m.scale(scale_x, scale_y);
    m.shear_x(shear_x);
    m.rotate(rotate);
    m
}

/// `b2dhommatrix::impDecomposeComposeTest`
fn decompose_compose(scale_x: f64, scale_y: f64, shear_x: f64, rotate: f64) -> bool {
    let source = fill_matrix(scale_x, scale_y, shear_x, rotate);
    let Some(d) = source.decompose() else { return false };
    let recombined = fill_matrix(d.scale.x, d.scale.y, d.shear_x, d.rotate);
    source == recombined
}

/// `b2dhommatrix.decompose`
#[test]
fn b2dhommatrix_decompose() {
    let sx = 10.0;
    let sy = 12.0;
    let r = 45.0 * PI / 180.0;
    let s = 15.0 * PI / 180.0;
    let cases = [
        ("A", 0.0, 0.0),
        ("B", 0.0, r),
        ("C", 0.0, -r),
        ("D", s.tan(), 0.0),
        ("E", (-s).tan(), 0.0),
        ("F", s.tan(), r),
        ("G", s.tan(), -r),
        ("H", (-s).tan(), r),
        ("I", (-s).tan(), -r),
    ];
    for (name, shear, rot) in cases {
        for (n, (x, y)) in [(sx, sy), (-sx, sy), (sx, -sy), (-sx, -sy)]
            .into_iter()
            .enumerate()
        {
            assert!(
                decompose_compose(x, y, shear, rot),
                "decompose: error test {name}{}",
                n + 1
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// b2dpolygon (basegfx2d.cxx:855-905)

/// `b2dpolygon.testBasics`
#[test]
fn b2dpolygon_test_basics() {
    let p = Point::new;
    let mut poly = Polygon::new();
    poly.append_bezier_segment(p(1.0, 1.0), p(2.0, 2.0), p(3.0, 3.0));

    assert_eq!(poly.point(0), p(3.0, 3.0), "#1 first polygon point wrong");
    assert_eq!(
        poly.prev_control_point(0),
        p(2.0, 2.0),
        "#1 first control point wrong"
    );
    assert_eq!(
        poly.next_control_point(0),
        p(3.0, 3.0),
        "#1 second control point wrong"
    );
    assert!(!poly.is_next_control_point_used(0), "next control point not used");

    poly.set_next_control_point(0, p(4.0, 4.0));
    assert_eq!(
        poly.next_control_point(0),
        p(4.0, 4.0),
        "#1.1 second control point wrong"
    );
    assert!(poly.is_next_control_point_used(0), "next control point used");
    assert!(poly.are_control_points_used(), "areControlPointsUsed() wrong");
    assert_eq!(
        poly.continuity_in_point(0),
        Continuity::C2,
        "getContinuityInPoint() wrong"
    );

    poly.reset_control_points();
    assert_eq!(poly.point(0), p(3.0, 3.0), "resetControlPoints() did not clear");
    assert_eq!(
        poly.prev_control_point(0),
        p(3.0, 3.0),
        "resetControlPoints() did not clear"
    );
    assert_eq!(
        poly.next_control_point(0),
        p(3.0, 3.0),
        "resetControlPoints() did not clear"
    );
    assert!(!poly.are_control_points_used(), "areControlPointsUsed() wrong #2");

    poly.clear();
    poly.append(p(0.0, 0.0));
    poly.append_bezier_segment(p(1.0, 1.0), p(2.0, 2.0), p(3.0, 3.0));

    assert_eq!(poly.point(0), p(0.0, 0.0), "#2 first polygon point wrong");
    assert_eq!(
        poly.prev_control_point(0),
        p(0.0, 0.0),
        "#2 first control point wrong"
    );
    assert_eq!(
        poly.next_control_point(0),
        p(1.0, 1.0),
        "#2 second control point wrong"
    );
    assert_eq!(
        poly.prev_control_point(1),
        p(2.0, 2.0),
        "#2 third control point wrong"
    );
    assert_eq!(
        poly.next_control_point(1),
        p(3.0, 3.0),
        "#2 fourth control point wrong"
    );
    assert_eq!(poly.point(1), p(3.0, 3.0), "#2 second polygon point wrong");
}

// ---------------------------------------------------------------------------------------------
// b2dpolygontools (basegfx2d.cxx:907-977)

fn closed(points: &[(f64, f64)], close: bool) -> Polygon {
    let mut poly = Polygon::new();
    for &(x, y) in points {
        poly.append(Point::new(x, y));
    }
    poly.set_closed(close);
    poly
}

/// `b2dpolygontools.testIsRectangle`
#[test]
fn b2dpolygontools_test_is_rectangle() {
    let rect1 = polygon_from_rect(Rect::new(0.0, 0.0, 1.0, 1.0));
    let rect2 = closed(
        &[(0.0, 0.0), (1.0, 0.0), (1.0, 0.5), (1.0, 1.0), (0.0, 1.0)],
        true,
    );
    let non_rect1 = closed(
        &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.5, 1.0), (0.5, 0.0)],
        true,
    );
    let non_rect2 = closed(&[(0.0, 0.0), (1.0, 1.0), (1.0, 0.0), (0.0, 1.0)], true);
    let non_rect3 = closed(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)], true);
    let non_rect4 = closed(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], false);
    let mut non_rect5 = closed(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], false);
    non_rect5.set_control_points(1, Point::new(1.0, 0.0), Point::new(-11.0, 0.0));
    non_rect5.set_closed(true);

    assert!(is_rectangle(&rect1), "checking rectangle-ness of rectangle 1");
    assert!(is_rectangle(&rect2), "checking rectangle-ness of rectangle 2");
    assert!(
        !is_rectangle(&non_rect1),
        "checking non-rectangle-ness of polygon 1"
    );
    assert!(
        !is_rectangle(&non_rect2),
        "checking non-rectangle-ness of polygon 2"
    );
    assert!(
        !is_rectangle(&non_rect3),
        "checking non-rectangle-ness of polygon 3"
    );
    assert!(
        !is_rectangle(&non_rect4),
        "checking non-rectangle-ness of polygon 4"
    );
    assert!(
        !is_rectangle(&non_rect5),
        "checking non-rectangle-ness of polygon 5"
    );
}

// ---------------------------------------------------------------------------------------------
// bcolor (basegfx2d.cxx:1050-1153)

const WHITE: Color = Color::new(1.0, 1.0, 1.0);
const BLACK: Color = Color::new(0.0, 0.0, 0.0);
const RED: Color = Color::new(1.0, 0.0, 0.0);
const GREEN: Color = Color::new(0.0, 1.0, 0.0);
const BLUE: Color = Color::new(0.0, 0.0, 1.0);
const YELLOW: Color = Color::new(1.0, 1.0, 0.0);
const MAGENTA: Color = Color::new(1.0, 0.0, 1.0);
const CYAN: Color = Color::new(0.0, 1.0, 1.0);

const NAMED: [(&str, Color, f64); 8] = [
    ("white", WHITE, 0.0),
    ("black", BLACK, 0.0),
    ("red", RED, 0.0),
    ("green", GREEN, 120.0),
    ("blue", BLUE, 240.0),
    ("yellow", YELLOW, 60.0),
    ("magenta", MAGENTA, 300.0),
    ("cyan", CYAN, 180.0),
];

/// `bcolor.hslTest`
#[test]
fn bcolor_hsl_test() {
    let c = Color::new;
    assert_eq!(rgb_to_hsl(WHITE), c(0.0, 0.0, 1.0), "white");
    assert_eq!(rgb_to_hsl(BLACK), c(0.0, 0.0, 0.0), "black");
    for (name, color, hue) in &NAMED[2..] {
        assert_eq!(rgb_to_hsl(*color), c(*hue, 1.0, 0.5), "{name}");
    }
    assert_eq!(rgb_to_hsl(c(0.0, 0.5, 1.0)), c(210.0, 1.0, 0.5), "third hue case");
    for (name, color, _) in NAMED {
        assert_eq!(hsl_to_rgb(rgb_to_hsl(color)), color, "roundtrip {name}");
    }
    assert_eq!(rgb_to_hsl(WHITE * 0.1), c(0.0, 0.0, 0.1), "grey10");
    assert_eq!(rgb_to_hsl(WHITE * 0.9), c(0.0, 0.0, 0.9), "grey90");
    for (name, color, hue) in &NAMED[2..] {
        assert_eq!(rgb_to_hsl(*color * 0.5), c(*hue, 1.0, 0.25), "{name}/2");
    }
    assert_eq!(rgb_to_hsl(c(0.75, 0.25, 0.25)), c(0.0, 0.5, 0.5), "pastel");
}

/// `bcolor.hsvTest`
#[test]
fn bcolor_hsv_test() {
    let c = Color::new;
    assert_eq!(rgb_to_hsv(WHITE), c(0.0, 0.0, 1.0), "white");
    assert_eq!(rgb_to_hsv(BLACK), c(0.0, 0.0, 0.0), "black");
    for (name, color, hue) in &NAMED[2..] {
        assert_eq!(rgb_to_hsv(*color), c(*hue, 1.0, 1.0), "{name}");
    }
    for (name, color, _) in NAMED {
        assert_eq!(hsv_to_rgb(rgb_to_hsv(color)), color, "roundtrip {name}");
    }
    assert_eq!(rgb_to_hsv(WHITE * 0.1), c(0.0, 0.0, 0.1), "grey10");
    assert_eq!(rgb_to_hsv(WHITE * 0.9), c(0.0, 0.0, 0.9), "grey90");
    for (name, color, hue) in &NAMED[2..] {
        assert_eq!(rgb_to_hsv(*color * 0.5), c(*hue, 1.0, 0.5), "{name}/2");
    }
    assert_eq!(rgb_to_hsv(c(0.5, 0.25, 0.25)), c(0.0, 0.5, 0.5), "pastel");
}

/// `bcolor.ciexyzTest`. The AOO test only checks that the conversion runs.
#[test]
fn bcolor_ciexyz_test() {
    for (_, color, _) in NAMED {
        let _ = rgb_to_ciexyz(color);
    }
}
