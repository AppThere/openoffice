//! Polygon helpers from `main/basegfx/source/polygon/b2dpolygontools.cxx`.

use crate::bezier::{are_parallel, point_equal};
use crate::{CubicBezier, PolyPolygon, Polygon};
use kurbo::{Point, Rect, Vec2};
use rso_base::numeric::{equal_zero, less, more};

/// `tools::createPolygonFromRect`: a closed four-point polygon, clockwise in screen coordinates.
pub fn polygon_from_rect(rect: Rect) -> Polygon {
    // B2DRange keeps min and max apart, as kurbo's `abs` does.
    let r = rect.abs();
    let mut poly = Polygon::new();
    poly.append(Point::new(r.x0, r.y0));
    poly.append(Point::new(r.x1, r.y0));
    poly.append(Point::new(r.x1, r.y1));
    poly.append(Point::new(r.x0, r.y1));
    poly.set_closed(true);
    poly
}

/// The sign of a coordinate difference: -1, 0 or 1 (`lcl_sgn`).
fn sign(n: f64) -> i32 {
    if n == 0.0 {
        0
    } else if n.is_sign_negative() {
        -1
    } else {
        1
    }
}

/// `tools::isRectangle`: closed, straight edges only, axis-parallel, at most four turns in one
/// direction.
pub fn is_rectangle(poly: &Polygon) -> bool {
    if !poly.is_closed() || poly.count() < 4 || poly.are_control_points_used() {
        return false;
    }
    let mut turns = 0;
    let (mut vertical, mut horizontal) = (0, 0);
    let mut null_vertex = true;
    let mut clockwise = None;
    let n = poly.count();
    for i in 0..n {
        let (p0, p1) = (poly.point(i), poly.point((i + 1) % n));
        let curr_vertical = sign(p1.y - p0.y);
        let curr_horizontal = sign(p1.x - p0.x);
        if curr_vertical != 0 && curr_horizontal != 0 {
            return false; // oblique edge
        }
        if curr_vertical == 0 && curr_horizontal == 0 {
            continue; // duplicate point
        }
        if !null_vertex {
            let cross = horizontal * curr_vertical - vertical * curr_horizontal;
            if cross == 0 {
                continue; // same direction, or straight back
            }
            match clockwise {
                None => clockwise = Some(cross == 1),
                Some(cw) if cw != (cross == 1) => return false,
                Some(_) => {}
            }
            turns += 1;
            if turns > 4 {
                return false;
            }
        }
        vertical = curr_vertical;
        horizontal = curr_horizontal;
        null_vertex = false;
    }
    true
}

/// `B2VectorOrientation`: which way a polygon turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Positive,
    Negative,
    Neutral,
}

/// `tools::getSignedArea`, doubled as AOO leaves it: positive when the polygon turns towards
/// positive orientation. Curves are flattened first by the polygon's default subdivision.
pub fn signed_area(poly: &Polygon) -> f64 {
    let flat;
    let candidate = if poly.are_control_points_used() {
        flat = poly.default_adaptive_subdivision();
        &flat
    } else {
        poly
    };
    let n = candidate.count();
    if n <= 2 {
        return 0.0;
    }
    let mut area = 0.0;
    for i in 0..n {
        let prev = candidate.point(if i == 0 { n - 1 } else { i - 1 });
        let curr = candidate.point(i);
        area += prev.x * curr.y;
        area -= prev.y * curr.x;
    }
    // Precision is near quadratic, so test the square too.
    if equal_zero(area) || equal_zero(area * area) {
        0.0
    } else {
        area
    }
}

/// `tools::getOrientation`.
pub fn orientation(poly: &Polygon) -> Orientation {
    if poly.count() <= 2 && !poly.are_control_points_used() {
        return Orientation::Neutral;
    }
    let area = signed_area(poly);
    if area > 0.0 {
        Orientation::Positive
    } else if area < 0.0 {
        Orientation::Negative
    } else {
        Orientation::Neutral
    }
}

/// `basegfx::getOrientation` for two vectors: the sign of their cross product.
pub fn vector_orientation(a: Vec2, b: Vec2) -> Orientation {
    let value = a.x * b.y - a.y * b.x;
    if equal_zero(value) {
        Orientation::Neutral
    } else if value > 0.0 {
        Orientation::Positive
    } else {
        Orientation::Negative
    }
}

/// `tools::getOrientationForIndex`: which way the polygon turns at a point.
pub fn orientation_for_index(poly: &Polygon, index: usize) -> Orientation {
    let n = poly.count();
    let prev = if index > 0 { index - 1 } else { n - 1 };
    let next = if index + 1 < n { index + 1 } else { 0 };
    let curr = poly.point(index);
    vector_orientation(poly.point(next) - curr, poly.point(prev) - curr)
}

/// `tools::closeWithGeometryChange`: closes an open polygon, merging a last point that repeats
/// the first one into it.
pub fn close_with_geometry_change(poly: &mut Polygon) {
    if poly.is_closed() {
        return;
    }
    while poly.count() > 1 && poly.point(0) == poly.point(poly.count() - 1) {
        let last = poly.count() - 1;
        if poly.are_control_points_used() && poly.is_prev_control_point_used(last) {
            poly.set_prev_control_point(0, poly.prev_control_point(last));
        }
        poly.remove(last);
    }
    poly.set_closed(true);
}

/// The edges of a polygon as curves, each made straight where its control points lie on its
/// chord, collected into a new polygon by `append_edge`. Shared by `simplifyCurveSegments` and
/// `adaptiveSubdivideByCount`, which loop the same way.
fn rebuild_edges(poly: &Polygon, mut append_edge: impl FnMut(&mut Polygon, &CubicBezier)) -> Polygon {
    let n = poly.count();
    let mut out = Polygon::new();
    if n == 0 {
        return out;
    }
    let edges = if poly.is_closed() { n } else { n - 1 };
    let mut start = poly.point(0);
    out.append(start);
    for a in 0..edges {
        let next = (a + 1) % n;
        let mut bezier = CubicBezier::new(
            start,
            poly.next_control_point(a),
            poly.prev_control_point(next),
            poly.point(next),
        );
        bezier.test_and_solve_trivial();
        append_edge(&mut out, &bezier);
        start = bezier.end;
    }
    if poly.is_closed() {
        close_with_geometry_change(&mut out);
    }
    out
}

/// `tools::simplifyCurveSegments`: curves whose control points lie on their chords become
/// straight edges.
pub fn simplify_curve_segments(poly: &Polygon) -> Polygon {
    if poly.count() == 0 || !poly.are_control_points_used() {
        return poly.clone();
    }
    rebuild_edges(poly, |out, bezier| {
        if bezier.is_bezier() {
            out.append_bezier_segment(bezier.control_a, bezier.control_b, bezier.end);
        } else {
            out.append(bezier.end);
        }
    })
}

/// `COUNT_SUBDIVIDE_DEFAULT`: the points per edge when a count of zero is asked for.
const COUNT_SUBDIVIDE_DEFAULT: u32 = 4;

/// `tools::adaptiveSubdivideByCount`: every curve replaced by `count` evenly spaced points.
pub fn adaptive_subdivide_by_count(poly: &Polygon, count: u32) -> Polygon {
    if !poly.are_control_points_used() {
        return poly.clone();
    }
    let count = if count == 0 {
        COUNT_SUBDIVIDE_DEFAULT
    } else {
        count
    };
    rebuild_edges(poly, |out, bezier| {
        if bezier.is_bezier() {
            bezier.adaptive_subdivide_by_count(out, count);
        } else {
            out.append(bezier.end);
        }
    })
}

/// The polygon itself, or its default subdivision when it has curves, as AOO's hit tests use.
fn flattened(poly: &Polygon) -> std::borrow::Cow<'_, Polygon> {
    if poly.are_control_points_used() {
        std::borrow::Cow::Owned(poly.default_adaptive_subdivision())
    } else {
        std::borrow::Cow::Borrowed(poly)
    }
}

/// `tools::isPointOnLine`: whether `candidate` lies on the segment; its end points count only
/// `with_points`.
pub fn is_point_on_line(start: Point, end: Point, candidate: Point, with_points: bool) -> bool {
    if point_equal(candidate, start) || point_equal(candidate, end) {
        return with_points;
    }
    if point_equal(start, end) {
        return false;
    }
    let edge = end - start;
    let test = candidate - start;
    if are_parallel(edge, test) {
        let t = if edge.x.abs() > edge.y.abs() {
            test.x / edge.x
        } else {
            test.y / edge.y
        };
        if more(t, 0.0) && less(t, 1.0) {
            return true;
        }
    }
    false
}

/// `tools::isPointOnPolygon`.
pub fn is_point_on_polygon(poly: &Polygon, point: Point, with_points: bool) -> bool {
    let candidate = flattened(poly);
    let n = candidate.count();
    if n > 1 {
        let edges = if candidate.is_closed() { n } else { n - 1 };
        let mut current = candidate.point(0);
        for a in 0..edges {
            let next = candidate.point((a + 1) % n);
            if is_point_on_line(current, next, point, with_points) {
                return true;
            }
            current = next;
        }
    } else if n == 1 && with_points {
        return point_equal(point, candidate.point(0));
    }
    false
}

/// `tools::isInside` for a point: the even-odd rule, the border counting `with_border`.
pub fn is_inside(poly: &Polygon, point: Point, with_border: bool) -> bool {
    let candidate = flattened(poly);
    if with_border && is_point_on_polygon(&candidate, point, true) {
        return true;
    }
    let mut inside = false;
    let n = candidate.count();
    if n == 0 {
        return false;
    }
    let mut current = candidate.point(n - 1);
    for a in 0..n {
        let previous = current;
        current = candidate.point(a);
        let comp_ya = more(previous.y, point.y);
        let comp_yb = more(current.y, point.y);
        if comp_ya != comp_yb {
            let comp_xa = more(previous.x, point.x);
            let comp_xb = more(current.x, point.x);
            if comp_xa == comp_xb {
                if comp_xa {
                    inside = !inside;
                }
            } else {
                let compare =
                    current.x - (current.y - point.y) * (previous.x - current.x) / (previous.y - current.y);
                if more(compare, point.x) {
                    inside = !inside;
                }
            }
        }
    }
    inside
}

/// `tools::isInside` for a polygon: every point of `inner` inside `outer`.
pub fn is_polygon_inside(outer: &Polygon, inner: &Polygon, with_border: bool) -> bool {
    let outer = flattened(outer);
    let inner = flattened(inner);
    (0..inner.count()).all(|a| is_inside(&outer, inner.point(a), with_border))
}

/// Whether the polygon turns neither way at `curr`, between `prev` and `next`.
fn is_neutral_at(prev: Point, curr: Point, next: Point) -> bool {
    vector_orientation(next - curr, prev - curr) == Orientation::Neutral
}

/// `tools::hasNeutralPoints`: points where the outline runs straight on (or straight back).
pub fn has_neutral_points(poly: &Polygon) -> bool {
    let n = poly.count();
    if n <= 2 {
        return false;
    }
    let mut prev = poly.point(n - 1);
    let mut curr = poly.point(0);
    for a in 0..n {
        let next = poly.point((a + 1) % n);
        if is_neutral_at(prev, curr, next) {
            return true;
        }
        prev = curr;
        curr = next;
    }
    false
}

/// `tools::removeNeutralPoints`: drops the points [`has_neutral_points`] finds.
pub fn remove_neutral_points(poly: &Polygon) -> Polygon {
    if !has_neutral_points(poly) {
        return poly.clone();
    }
    let n = poly.count();
    let mut out = Polygon::new();
    let mut prev = poly.point(n - 1);
    let mut curr = poly.point(0);
    for a in 0..n {
        let next = poly.point((a + 1) % n);
        if !is_neutral_at(prev, curr, next) {
            out.append(curr);
            prev = curr;
        }
        curr = next;
    }
    while out.count() > 0 && orientation_for_index(&out, 0) == Orientation::Neutral {
        out.remove(0);
    }
    out.set_closed(poly.is_closed());
    out
}

/// `tools::correctOrientations`: outer polygons positive, holes negative, by how many others
/// each lies inside.
pub fn correct_orientations(poly: &PolyPolygon) -> PolyPolygon {
    let mut out = poly.clone();
    for (a, candidate) in poly.iter().enumerate() {
        let orient = orientation(candidate);
        let depth = poly
            .iter()
            .enumerate()
            .filter(|&(b, compare)| b != a && is_polygon_inside(compare, candidate, true))
            .count();
        let shall_be_hole = depth % 2 == 1;
        let is_hole = orient == Orientation::Negative;
        if shall_be_hole != is_hole && orient != Orientation::Neutral {
            let mut flipped = candidate.clone();
            flipped.flip();
            out.set_polygon(a, flipped);
        }
    }
    out
}
