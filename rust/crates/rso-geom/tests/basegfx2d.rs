//! Ported from `main/basegfx/test/basegfx2d.cxx` (AOO gtest suite `basegfx2d`).
//!
//! Each test names the AOO fixture and test it replaces, so `cargo xtask ledger` can match them.
//! Assertions keep AOO's comparisons: matrices with `fTools::equal`, points and colours exactly.

use std::f64::consts::PI;

use rso_geom::color::{hsl_to_rgb, hsv_to_rgb, rgb_to_ciexyz, rgb_to_hsl, rgb_to_hsv};
use rso_geom::svg::{export_svg_d, import_svg_d};
use rso_geom::tools::{is_rectangle, orientation, polygon_from_rect};
use rso_geom::{
    Color, Continuity, CubicBezier, HomMatrix, Orientation, Point, PolyPolygon, PolyRange, Polygon, Rect,
    Vec2,
};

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

// ---------------------------------------------------------------------------------------------
// b2dsvgdimpex (basegfx2d.cxx:57-260)

/// A simple rectangle.
const PATH0: &str = "M 10 10-10 10-10-10 10-10Z";

/// A simple bezier polygon.
const PATH1: &str = concat!(
    "m11430 0c-8890 3810 5715 6985 5715 6985 ",
    "0 0-17145-1905-17145-1905 0 0 22860-10160 ",
    "16510 6350-6350 16510-3810-11430-3810-11430z"
);

/// '@' as a bezier polygon.
const PATH2: &str = concat!(
    "m1917 1114c-89-189-233-284-430-284-167 ",
    "0-306 91-419 273-113 182-170 370-170 564 ",
    "0 145 33 259 98 342 65 84 150 126 257 126 ",
    "77 0 154-19 231-57 77-38 147-97 210-176 63",
    "-79 99-143 109-190 38-199 76-398 114-598z",
    "m840 1646c-133 73-312 139-537 197-225 57",
    "-440 86-644 87-483-1-866-132-1150-392-284",
    "-261-426-619-426-1076 0-292 67-560 200-803 ",
    "133-243 321-433 562-569 241-136 514-204 821",
    "-204 405 0 739 125 1003 374 264 250 396 550 ",
    "396 899 0 313-88 576-265 787-177 212-386 318",
    "-627 318-191 0-308-94-352-281-133 187-315 281",
    "-546 281-172 0-315-67-428-200-113-133-170-301",
    "-170-505 0-277 90-527 271-751 181-223 394",
    "-335 640-335 196 0 353 83 470 250 13-68 26",
    "-136 41-204 96 0 192 0 288 0-74 376-148 752",
    "-224 1128-21 101-31 183-31 245 0 39 9 70 26 ",
    "93 17 24 39 36 67 36 145 0 279-80 400-240 121",
    "-160 182-365 182-615 0-288-107-533-322-734",
    "-215-201-487-301-816-301-395 0-715 124-960 ",
    "373-245 249-368 569-368 958 0 385 119 685 ",
    "357 900 237 216 557 324 958 325 189-1 389-27 ",
    "600-77 211-52 378-110 503-174 27 70 54 140 81 210z"
);

/// The first part of 'Hello World' as a line polygon.
const PATH3: &str = concat!(
    "m1598 125h306v2334h-306v-1105h-1293v1105h-305v",
    "-2334h305v973h1293zm2159 1015 78-44 85 235-91 ",
    "47-91 40-90 34-90 29-89 21-88 16-88 10-88 3-102",
    "-4-97-12-91-19-85-26-40-16-39-18-38-20-36-22-34",
    "-24-33-26-32-27-30-30-29-31-27-33-25-33-23-36-21",
    "-36-19-38-18-40-16-40-26-86-18-91-11-97-4-103 3",
    "-98 11-94 17-89 24-84 31-79 37-75 22-35 23-34 24",
    "-33 27-32 28-30 29-28 31-27 31-24 33-22 34-21 35",
    "-18 37-17 38-14 38-13 41-11 41-8 86-12 91-4 82 4 ",
    "78 10 37 9 37 9 36 12 35 14 33 15 33 17 32 19 31 ",
    "21 30 22 30 25 55 54 26 29 24 31 22 32 21 33 19 ",
    "34 18 36 30 74 23 80 17 84 10 89 3 94v78h-1277l6 ",
    "75 10 70 14 66 19 62 23 57 13 26 14 26 15 25 17 ",
    "23 17 22 19 21 19 20 21 18 21 18 23 16 23 14 24 ",
    "14 26 12 26 11 27 10 28 8 59 13 63 7 67 3 80-3 81",
    "-9 79-14 80-21 78-26 79-32zm-1049-808-12 53h963l",
    "-7-51-11-49-14-46-17-43-21-40-24-38-27-36-31-32",
    "-33-29-35-25-37-22-38-17-40-14-41-9-42-6-44-2-48 ",
    "2-46 6-44 9-42 13-40 17-38 21-36 24-34 28-32 32",
    "-29 34-26 38-23 41-20 44-17 47zm1648-1293h288v",
    "2459h-288zm752-2459h288v2459h-288zm1286-1750 86-11 ",
    "91-4 91 4 85 12 42 8 39 11 39 13 38 14 36 17 35 18 ",
    "34 20 33 23 31 24 30 26 29 28 28 30 26 32 25 33 23 ",
    "34 21 35 37 75 31 80 24 84 16 90 11 94 3 100-3 100",
    "-11 95-16 89-24 85-31 80-37 74-21 35-23 35-25 32-26 ",
    "32-28 30-29 28-30 26-31 24-33 22-34 21-35 18-36 17",
    "-38 14-39 13-39 10-42 9-85 12-91 4-91-4-86-12-41-9",
    "-40-10-39-13-37-14-36-17-35-18-34-21-33-22-31-24-30",
    "-26-29-28-28-30-26-32-25-32-23-35-21-35-38-74-30-80",
    "-24-85-17-89-11-95-3-100 3-101 11-95 17-90 24-85 30",
    "-79 38-75 21-35 23-35 25-32 26-32 28-30 29-28 30-26 ",
    "31-24 33-22 34-20 35-18 36-16 37-15 39-12 40-11z"
);

/// `exportToSvgD(poly, true, true, false)`: relative coordinates, quadratic curves detected.
fn export(poly: &PolyPolygon) -> String {
    export_svg_d(poly, true, true, false)
}

fn import(svg: &str) -> PolyPolygon {
    import_svg_d(svg, false).unwrap_or_else(|e| panic!("importing {svg:?}: {e}"))
}

/// `b2dsvgdimpex.impex`
#[test]
fn b2dsvgdimpex_impex() {
    let rect_export = "m10 10h-20v-20h20z";
    let poly = import(PATH0);
    assert_eq!(export(&poly), rect_export, "exporting rectangle to SVG-D");
    let poly = import(&export(&poly));
    assert_eq!(
        export(&poly),
        rect_export,
        "exporting rectangle to SVG-D (round-trip)"
    );

    // #i77162#: a segment whose control points are unused comes out as 'l', and the point with C2
    // continuity as 's'.
    let simple_bezier_export = concat!(
        "m11430 0c-8890 3810 5715 6985 5715 6985",
        "l-17145-1905c0 0 22860-10160 16510 6350",
        "s-3810-11430-3810-11430z"
    );
    let poly = import(PATH1);
    let exported = export(&poly);
    assert_eq!(
        exported, simple_bezier_export,
        "exporting bezier polygon to SVG-D"
    );
    assert!(
        import(&exported) == poly,
        "re-imported polygon needs to be identical"
    );

    let at_export = concat!(
        "m1917 1114c-89-189-233-284-430-284-167 0-306 91-419 273s-170 370-17",
        "0 564c0 145 33 259 98 342 65 84 150 126 257 126q115.5 0 231-57s147-97 210-176 99-143 109-190c38-199 76-398 114",
        "-598zm840 1646c-133 73-312 139-537 197-225 57-440 86-644 87-483-1-866-132-1150-392-284-261-426-619-426-1076 0-",
        "292 67-560 200-803s321-433 562-569 514-204 821-204c405 0 739 125 1003 374 264 250 396 550 396 899 0 313-88 576",
        "-265 787q-265.5 318-627 318c-191 0-308-94-352-281-133 187-315 281-546 281-172 0-315-67-428-200s-170-301-170-50",
        "5c0-277 90-527 271-751 181-223 394-335 640-335 196 0 353 83 470 250 13-68 26-136 41-204q144 0 288 0c-74 376-14",
        "8 752-224 1128-21 101-31 183-31 245 0 39 9 70 26 93 17 24 39 36 67 36 145 0 279-80 400-240s182-365 182-615c0-2",
        "88-107-533-322-734s-487-301-816-301c-395 0-715 124-960 373s-368 569-368 958q0 577.5 357 900c237 216 557 324 95",
        "8 325 189-1 389-27 600-77 211-52 378-110 503-174q40.5 105 81 210z"
    );
    let poly = import(PATH2);
    let exported = export(&poly);
    assert!(import(&exported) == poly, "re-imported '@' needs to be identical");
    assert_eq!(exported, at_export, "exporting '@' to SVG-D");
    let poly = import(&exported);
    assert_eq!(export(&poly), at_export, "exporting '@' to SVG-D (round-trip)");

    let complex_export = concat!(
        "m1598 125h306v2334h-306v-1105h-1293v1105h-305v-2334h305v973h1293",
        "zm2159 1015 78-44 85 235-91 47-91 40-90 34-90 29-89 21-88 16-88 10-88 3-102-4-97",
        "-12-91-19-85-26-40-16-39-18-38-20-36-22-34-24-33-26-32-27-30-30-29-31-27-33-25-3",
        "3-23-36-21-36-19-38-18-40-16-40-26-86-18-91-11-97-4-103 3-98 11-94 17-89 24-84 3",
        "1-79 37-75 22-35 23-34 24-33 27-32 28-30 29-28 31-27 31-24 33-22 34-21 35-18 37-",
        "17 38-14 38-13 41-11 41-8 86-12 91-4 82 4 78 10 37 9 37 9 36 12 35 14 33 15 33 1",
        "7 32 19 31 21 30 22 30 25 55 54 26 29 24 31 22 32 21 33 19 34 18 36 30 74 23 80 ",
        "17 84 10 89 3 94v78h-1277l6 75 10 70 14 66 19 62 23 57 13 26 14 26 15 25 17 23 1",
        "7 22 19 21 19 20 21 18 21 18 23 16 23 14 24 14 26 12 26 11 27 10 28 8 59 13 63 7",
        " 67 3 80-3 81-9 79-14 80-21 78-26 79-32zm-1049-808-12 53h963l-7-51-11-49-14-46-1",
        "7-43-21-40-24-38-27-36-31-32-33-29-35-25-37-22-38-17-40-14-41-9-42-6-44-2-48 2-4",
        "6 6-44 9-42 13-40 17-38 21-36 24-34 28-32 32-29 34-26 38-23 41-20 44-17 47zm1648",
        "-1293h288v2459h-288zm752-2459h288v2459h-288zm1286-1750 86-11 91-4 91 4 85 12 42 ",
        "8 39 11 39 13 38 14 36 17 35 18 34 20 33 23 31 24 30 26 29 28 28 30 26 32 25 33 ",
        "23 34 21 35 37 75 31 80 24 84 16 90 11 94 3 100-3 100-11 95-16 89-24 85-31 80-37",
        " 74-21 35-23 35-25 32-26 32-28 30-29 28-30 26-31 24-33 22-34 21-35 18-36 17-38 1",
        "4-39 13-39 10-42 9-85 12-91 4-91-4-86-12-41-9-40-10-39-13-37-14-36-17-35-18-34-2",
        "1-33-22-31-24-30-26-29-28-28-30-26-32-25-32-23-35-21-35-38-74-30-80-24-85-17-89-",
        "11-95-3-100 3-101 11-95 17-90 24-85 30-79 38-75 21-35 23-35 25-32 26-32 28-30 29",
        "-28 30-26 31-24 33-22 34-20 35-18 36-16 37-15 39-12 40-11z"
    );
    let poly = import(PATH3);
    assert_eq!(
        export(&poly),
        complex_export,
        "exporting complex polygon to SVG-D"
    );
    let poly = import(&export(&poly));
    assert_eq!(
        export(&poly),
        complex_export,
        "exporting complex polygon to SVG-D (round-trip)"
    );

    let rect = PolyPolygon::from(polygon_from_rect(Rect::new(0.0, 0.0, 4000.0, 4000.0)));
    assert_eq!(
        export_svg_d(&rect, false, false, false),
        "M0 0H4000V4000H0Z",
        "exporting to rectangle svg-d string"
    );
}

// ---------------------------------------------------------------------------------------------
// b2dpolyrange (basegfx2d.cxx:262-276)

/// `b2dpolyrange.check`
#[test]
fn b2dpolyrange_check() {
    let mut range = PolyRange::new();
    range.append_element(Rect::new(0.0, 0.0, 1.0, 1.0), Orientation::Positive);
    range.append_element(Rect::new(2.0, 2.0, 3.0, 3.0), Orientation::Positive);

    assert_eq!(range.count(), 2, "simple poly range - count");
    assert_eq!(
        range.element(0).0,
        Rect::new(0.0, 0.0, 1.0, 1.0),
        "simple poly range - first element"
    );
    assert_eq!(
        range.element(1).0,
        Rect::new(2.0, 2.0, 3.0, 3.0),
        "simple poly range - second element"
    );

    // B2DPolyRange relies on correctly orientated rects.
    let rect = Rect::new(0.0, 0.0, 1.0, 1.0);
    assert_eq!(
        orientation(&polygon_from_rect(rect)),
        Orientation::Positive,
        "createPolygonFromRect - correct orientation"
    );
}

// ---------------------------------------------------------------------------------------------
// b2dbeziertools (basegfx2d.cxx:279-500)
//
// AOO's two tests only plot the results to gnuplot files and assert `true`. The ports check what
// the plots were for: every point lies on the curve, the last one is the end point, the
// distance-bounded result stays within its bound and the angle-bounded one leaves straight lines
// whole.

struct Curves {
    named: Vec<(&'static str, CubicBezier)>,
}

fn curves() -> Curves {
    let p = Point::new;
    let v = Vec2::new;
    let (a00, a10, a11, a01) = (p(0.0, 0.0), p(1.0, 0.0), p(1.0, 1.0), p(0.0, 1.0));
    let middle = p(0.5, 0.5);
    let quarter_down = p(0.25, 0.25);
    let quarter_up = p(0.75, 0.75);
    let shift = |n: f64| v(n, 0.0);

    // R=1, A=0, B=pi/2: h = 4/3 * R * tan((B-A)/4) (Carl Worth, after Goldapp and Dokken/Daehlen).
    let h = 4.0 / 3.0 * (PI / 8.0).tan();
    let bez = |s: Point, a: Point, b: Point, e: Point| CubicBezier::new(s, a, b, e);
    Curves {
        named: vec![
            ("half circle", bez(a00, a01, a11, a10)),
            (
                "quarter circle",
                bez(
                    a10 + shift(1.0),
                    p(1.0, h) + shift(1.0),
                    p(h, 1.0) + shift(1.0),
                    a01 + shift(1.0),
                ),
            ),
            (
                "cusp",
                bez(
                    a00 + shift(2.0),
                    a11 + shift(2.0),
                    a01 + shift(2.0),
                    a10 + shift(2.0),
                ),
            ),
            (
                "loop",
                bez(
                    a00 + shift(3.0),
                    a01 + shift(3.0),
                    a10 + shift(3.0),
                    a00 + shift(3.0),
                ),
            ),
            (
                "straight line 0",
                bez(
                    a00 + shift(4.0),
                    middle + shift(4.0),
                    middle + shift(4.0),
                    a11 + shift(4.0),
                ),
            ),
            (
                "straight line 1",
                bez(
                    a00 + shift(5.0),
                    quarter_down + shift(5.0),
                    quarter_up + shift(5.0),
                    a11 + shift(5.0),
                ),
            ),
            (
                "straight line 2",
                bez(
                    a00 + shift(6.0),
                    a11 + shift(6.0),
                    a11 + shift(6.0),
                    a00 + shift(6.0),
                ),
            ),
            (
                "straight line 3",
                bez(
                    a00 + shift(7.0),
                    quarter_down + shift(7.0),
                    quarter_up + shift(7.0),
                    a00 + shift(7.0),
                ),
            ),
            (
                "crossing",
                bez(
                    a00 + shift(8.0),
                    p(2.0, 2.0) + shift(8.0),
                    p(-1.0, 2.0) + shift(8.0),
                    a10 + shift(8.0),
                ),
            ),
        ],
    }
}

/// The distance from `q` to the nearest point of `curve`.
fn distance_to_curve(curve: &CubicBezier, q: Point) -> f64 {
    let kurbo_curve = kurbo::CubicBez::new(curve.start, curve.control_a, curve.control_b, curve.end);
    kurbo::ParamCurveNearest::nearest(&kurbo_curve, q, 1e-12)
        .distance_sq
        .sqrt()
}

/// The distance from `q` to the polyline through `points`.
fn distance_to_polyline(points: &[Point], q: Point) -> f64 {
    points
        .windows(2)
        .map(|w| {
            kurbo::ParamCurveNearest::nearest(&kurbo::Line::new(w[0], w[1]), q, 1e-12)
                .distance_sq
                .sqrt()
        })
        .fold(f64::INFINITY, f64::min)
}

fn points_of(poly: &Polygon) -> Vec<Point> {
    (0..poly.count()).map(|i| poly.point(i)).collect()
}

/// The fixture's set-up breaks the crossing curve into simple segments at its extrema.
#[test]
fn b2dbeziertools_set_up_splits_at_extrema() {
    let curves = curves();
    let mut segment = curves
        .named
        .iter()
        .find(|(name, _)| *name == "crossing")
        .unwrap()
        .1;
    let mut splits = 0;
    while let Some(t) = segment.minimum_extremum_position() {
        assert!(t > 0.0 && t < 1.0, "extremum {t} outside the open unit interval");
        let (_, right) = segment.split(t);
        segment = right;
        splits += 1;
        assert!(splits < 10, "the crossing curve should run out of extrema");
    }
    assert!(splits > 0, "the crossing curve has extrema");
    assert_eq!(segment.end, Point::new(9.0, 0.0));
}

/// `b2dbeziertools.adaptiveByDistance`
#[test]
fn b2dbeziertools_adaptive_by_distance() {
    let bound = 0.0001;
    for (name, curve) in curves().named {
        let mut result = Polygon::new();
        curve.adaptive_subdivide_by_distance(&mut result, bound);
        let points = points_of(&result);
        assert!(!points.is_empty(), "{name}: no points");
        assert_eq!(
            *points.last().unwrap(),
            curve.end,
            "{name}: does not end at the end point"
        );
        for &q in &points {
            assert!(
                distance_to_curve(&curve, q) < 1e-9,
                "{name}: {q:?} is not on the curve"
            );
        }
        let mut polyline = vec![curve.start];
        polyline.extend(&points);
        for i in 0..=1000 {
            let q = curve.interpolate_point(f64::from(i) / 1000.0);
            let d = distance_to_polyline(&polyline, q);
            assert!(
                d <= bound * 1.0001,
                "{name}: curve point {q:?} is {d} from the polyline"
            );
        }
    }
}

/// `b2dbeziertools.adaptiveByAngle`
#[test]
fn b2dbeziertools_adaptive_by_angle() {
    let bound = 5.0;
    for (name, curve) in curves().named {
        let mut result = Polygon::new();
        curve.adaptive_subdivide_by_angle(&mut result, bound, true);
        let points = points_of(&result);
        assert!(!points.is_empty(), "{name}: no points");
        assert!(points.len() <= 257, "{name}: deeper than eight halvings");
        assert_eq!(
            *points.last().unwrap(),
            curve.end,
            "{name}: does not end at the end point"
        );
        for &q in &points {
            assert!(
                distance_to_curve(&curve, q) < 1e-9,
                "{name}: {q:?} is not on the curve"
            );
        }
        if name == "straight line 0" || name == "straight line 1" {
            assert_eq!(points.len(), 1, "{name}: a straight line needs no subdivision");
        } else {
            assert!(points.len() > 1, "{name}: a curve needs subdivision");
        }
    }
}
