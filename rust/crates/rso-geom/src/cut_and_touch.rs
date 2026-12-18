//! `b2dpolygoncutandtouch`, ported from
//! `main/basegfx/source/polygon/b2dpolygoncutandtouch.cxx`.
//!
//! Adds a point wherever an edge crosses another edge, or another polygon's point touches it,
//! so the polygon cutter only ever meets polygons at shared points. Curves are tested by
//! flattening them to 50 segments, and the cuts found are mapped back onto the curve.
//!
//! So far the two functions the cutter uses; AOO's variants against a mask and its
//! `addPointsAtCuts` come when something needs them.

use crate::bezier::{are_parallel, interpolate, point_equal};
use crate::range::Range2D;
use crate::tools::close_with_geometry_change;
use crate::{CubicBezier, PolyPolygon, Polygon};
use kurbo::Point;
use rso_base::numeric::{equal, equal_zero, less, more, more_or_equal};

/// `SUBDIVIDE_FOR_CUT_TEST_COUNT`: the segments a curve is flattened to for the tests.
const SUBDIVIDE_FOR_CUT_TEST_COUNT: u32 = 50;

/// `temporaryPoint`: a point to insert after edge `index`, at parameter `cut` along it.
#[derive(Clone, Copy, Debug)]
struct TemporaryPoint {
    point: Point,
    index: usize,
    cut: f64,
}

impl TemporaryPoint {
    fn new(point: Point, index: usize, cut: f64) -> Self {
        Self { point, index, cut }
    }

    /// `temporaryPoint::operator<`: by edge, then along it.
    fn less(&self, other: &Self) -> bool {
        if self.index == other.index {
            self.cut < other.cut
        } else {
            self.index < other.index
        }
    }
}

/// Sorts with a "less than" that need not be a total order, as `std::sort` accepts: a stable
/// merge sort, so it never panics on an inconsistent comparison.
pub(crate) fn sort_by_less<T: Clone>(items: &mut [T], less: impl Fn(&T, &T) -> bool + Copy) {
    let n = items.len();
    if n <= 1 {
        return;
    }
    let mid = n / 2;
    sort_by_less(&mut items[..mid], less);
    sort_by_less(&mut items[mid..], less);
    let mut merged = Vec::with_capacity(n);
    let (mut i, mut j) = (0, mid);
    while i < mid && j < n {
        if less(&items[j], &items[i]) {
            merged.push(items[j].clone());
            j += 1;
        } else {
            merged.push(items[i].clone());
            i += 1;
        }
    }
    merged.extend_from_slice(&items[i..mid]);
    merged.extend_from_slice(&items[j..n]);
    items.clone_from_slice(&merged);
}

/// `mergeTemporaryPointsAndPolygon`: the polygon with the found points inserted, curves split
/// where a point lands on them.
///
/// Like AOO, this walks every point as the start of an edge, so an open polygon gets its last
/// point appended a second time (its "edge" is that point collapsed onto itself).
fn merge_temporary_points(candidate: &Polygon, temp_points: &mut [TemporaryPoint]) -> Polygon {
    if temp_points.is_empty() {
        return candidate.clone();
    }
    let mut out = Polygon::new();
    let n = candidate.count();
    if n > 0 {
        sort_by_less(temp_points, TemporaryPoint::less);
        let mut new_index = 0;
        out.append(candidate.point(0));
        for a in 0..n {
            let mut edge = candidate.bezier_segment(a);
            if edge.is_bezier() {
                let mut left_start = 0.0;
                while new_index < temp_points.len() && temp_points[new_index].index == a {
                    let temp = temp_points[new_index];
                    new_index += 1;
                    let relative_split = (temp.cut - left_start) / (1.0 - left_start);
                    let (left, right) = edge.split(relative_split);
                    edge = right;
                    left_start = temp.cut;
                    out.append_bezier_segment(left.control_a, left.control_b, temp.point);
                }
                out.append_bezier_segment(edge.control_a, edge.control_b, edge.end);
            } else {
                while new_index < temp_points.len() && temp_points[new_index].index == a {
                    let temp = temp_points[new_index];
                    new_index += 1;
                    if !point_equal(out.point(out.count() - 1), temp.point) {
                        out.append(temp.point);
                    }
                }
                out.append(edge.end);
            }
        }
    }
    if candidate.is_closed() {
        close_with_geometry_change(&mut out);
    }
    out
}

/// `adaptAndTransferCutsWithBezierSegment`: cuts found on a flattened curve, mapped from the
/// flattened polygon's edges back to parameters along the curve, as edge `index`.
fn transfer_cuts_from_flattened(
    point_vector: &[TemporaryPoint],
    flattened: &Polygon,
    index: usize,
    temp_points: &mut Vec<TemporaryPoint>,
) {
    let edge_count = flattened.count().saturating_sub(1);
    if point_vector.is_empty() || edge_count == 0 {
        return;
    }
    for temp in point_vector {
        let cut_in_polygon = temp.index as f64 + temp.cut;
        temp_points.push(TemporaryPoint::new(
            temp.point,
            index,
            cut_in_polygon / edge_count as f64,
        ));
    }
}

/// A curve flattened for the cut tests: its start point and 50 more.
fn flatten_for_cut_test(cubic: &CubicBezier) -> Polygon {
    let mut poly = Polygon::new();
    poly.append(cubic.start);
    cubic.adaptive_subdivide_by_count(&mut poly, SUBDIVIDE_FOR_CUT_TEST_COUNT);
    poly
}

/// The parameter along `vec_b`, from `curr_b`, of the point `cut_a` along `vec_a` from `curr_a`,
/// measured on `vec_b`'s longer axis.
fn cut_on_b(curr_a: Point, vec_a: kurbo::Vec2, cut_a: f64, curr_b: Point, vec_b: kurbo::Vec2) -> f64 {
    if vec_b.x.abs() > vec_b.y.abs() {
        (curr_a.x + cut_a * vec_a.x - curr_b.x) / vec_b.x
    } else {
        (curr_a.y + cut_a * vec_a.y - curr_b.y) / vec_b.y
    }
}

/// `findEdgeCutsTwoEdges`: where two straight edges cross strictly inside both. Edges that share
/// an end point are left alone; touches are found separately.
#[allow(clippy::too_many_arguments)]
fn find_edge_cuts_two_edges(
    curr_a: Point,
    next_a: Point,
    curr_b: Point,
    next_b: Point,
    ind_a: usize,
    ind_b: usize,
    temp_a: &mut Vec<TemporaryPoint>,
    temp_b: &mut Vec<TemporaryPoint>,
) {
    if point_equal(curr_a, next_a) || point_equal(curr_b, next_b) {
        return;
    }
    if point_equal(curr_b, curr_a)
        || point_equal(curr_b, next_a)
        || point_equal(next_b, curr_a)
        || point_equal(next_b, next_a)
    {
        return;
    }
    let vec_a = next_a - curr_a;
    let vec_b = next_b - curr_b;
    let cross = vec_a.cross(vec_b);
    if equal_zero(cross) {
        return;
    }
    let cut = (vec_b.y * (curr_b.x - curr_a.x) + vec_b.x * (curr_a.y - curr_b.y)) / cross;
    if more(cut, 0.0) && less(cut, 1.0) {
        let cut2 = cut_on_b(curr_a, vec_a, cut, curr_b, vec_b);
        if more(cut2, 0.0) && less(cut2, 1.0) {
            let cut_point = interpolate(curr_a, next_a, cut);
            temp_a.push(TemporaryPoint::new(cut_point, ind_a, cut));
            temp_b.push(TemporaryPoint::new(cut_point, ind_b, cut2));
        }
    }
}

/// `findCutsAndTouchesAndCommonForBezier`: cuts between two flattened, open curves, start points
/// of their edges included (except the very first, which is the curve's own end point).
fn find_cuts_for_flattened(
    a: &Polygon,
    b: &Polygon,
    temp_a: &mut Vec<TemporaryPoint>,
    temp_b: &mut Vec<TemporaryPoint>,
) {
    let (count_a, count_b) = (a.count(), b.count());
    if count_a <= 1 || count_b <= 1 {
        return;
    }
    let mut curr_a = a.point(0);
    for ia in 0..count_a - 1 {
        let next_a = a.point(ia + 1);
        let range_a = Range2D::from_points(curr_a, next_a);
        let mut curr_b = b.point(0);
        for ib in 0..count_b - 1 {
            let next_b = b.point(ib + 1);
            let range_b = Range2D::from_points(curr_b, next_b);
            if range_a.overlaps(&range_b) && !(point_equal(curr_a, next_a) || point_equal(curr_b, next_b)) {
                let vec_a = next_a - curr_a;
                let vec_b = next_b - curr_b;
                let cross = vec_a.cross(vec_b);
                if !equal_zero(cross) {
                    let cut_a = (vec_b.y * (curr_b.x - curr_a.x) + vec_b.x * (curr_a.y - curr_b.y)) / cross;
                    if more_or_equal(cut_a, 0.0) && less(cut_a, 1.0) {
                        let cut_b = cut_on_b(curr_a, vec_a, cut_a, curr_b, vec_b);
                        if more_or_equal(cut_b, 0.0) && less(cut_b, 1.0) {
                            if equal(cut_a, 0.0) {
                                if ia > 0 {
                                    temp_a.push(TemporaryPoint::new(curr_a, ia, 0.0));
                                }
                            } else {
                                let p = interpolate(curr_a, next_a, cut_a);
                                temp_a.push(TemporaryPoint::new(p, ia, cut_a));
                            }
                            if equal(cut_b, 0.0) {
                                if ib > 0 {
                                    temp_b.push(TemporaryPoint::new(curr_b, ib, 0.0));
                                }
                            } else {
                                let p = interpolate(curr_b, next_b, cut_b);
                                temp_b.push(TemporaryPoint::new(p, ib, cut_b));
                            }
                        }
                    }
                }
            }
            curr_b = next_b;
        }
        curr_a = next_a;
    }
}

/// `findEdgeCutsBezierAndEdge`.
#[allow(clippy::too_many_arguments)]
fn find_edge_cuts_bezier_and_edge(
    cubic_a: &CubicBezier,
    curr_b: Point,
    next_b: Point,
    ind_a: usize,
    ind_b: usize,
    temp_a: &mut Vec<TemporaryPoint>,
    temp_b: &mut Vec<TemporaryPoint>,
) {
    let flat_a = flatten_for_cut_test(cubic_a);
    let mut edge = Polygon::new();
    edge.append(curr_b);
    edge.append(next_b);
    let (mut vector_a, mut vector_edge) = (Vec::new(), Vec::new());
    find_cuts_for_flattened(&flat_a, &edge, &mut vector_a, &mut vector_edge);
    transfer_cuts_from_flattened(&vector_a, &flat_a, ind_a, temp_a);
    for temp in vector_edge {
        temp_b.push(TemporaryPoint::new(temp.point, ind_b, temp.cut));
    }
}

/// `findEdgeCutsTwoBeziers`.
fn find_edge_cuts_two_beziers(
    cubic_a: &CubicBezier,
    cubic_b: &CubicBezier,
    ind_a: usize,
    ind_b: usize,
    temp_a: &mut Vec<TemporaryPoint>,
    temp_b: &mut Vec<TemporaryPoint>,
) {
    let flat_a = flatten_for_cut_test(cubic_a);
    let flat_b = flatten_for_cut_test(cubic_b);
    let (mut vector_a, mut vector_b) = (Vec::new(), Vec::new());
    find_cuts_for_flattened(&flat_a, &flat_b, &mut vector_a, &mut vector_b);
    transfer_cuts_from_flattened(&vector_a, &flat_a, ind_a, temp_a);
    transfer_cuts_from_flattened(&vector_b, &flat_b, ind_b, temp_b);
}

/// `findEdgeCutsOneBezier`: where a curve crosses itself, which needs an extremum.
fn find_edge_cuts_one_bezier(cubic: &CubicBezier, index: usize, temp_points: &mut Vec<TemporaryPoint>) {
    if cubic.minimum_extremum_position().is_none() {
        return;
    }
    let flat = flatten_for_cut_test(cubic);
    let mut vector = Vec::new();
    find_self_cuts(&flat, &mut vector);
    transfer_cuts_from_flattened(&vector, &flat, index, temp_points);
}

/// Neighbouring edges share a point, so they only count when their boxes overlap by more than
/// a border; other pairs on any overlap (AOO's `overlapsMore`/`overlaps` choice, which tests the
/// edge indices `b > a + 1` even between two polygons).
fn edges_overlap(a: usize, b: usize, range_a: &Range2D, range_b: &Range2D) -> bool {
    if b > a + 1 {
        range_a.overlaps(range_b)
    } else {
        range_a.overlaps_more(range_b)
    }
}

/// One edge pair, dispatched on which of the two are curves.
fn find_edge_cuts(
    cubic_a: &CubicBezier,
    cubic_b: &CubicBezier,
    a: usize,
    b: usize,
    temp_a: &mut Vec<TemporaryPoint>,
    temp_b: &mut Vec<TemporaryPoint>,
) {
    match (cubic_a.is_bezier(), cubic_b.is_bezier()) {
        (true, true) => find_edge_cuts_two_beziers(cubic_a, cubic_b, a, b, temp_a, temp_b),
        (true, false) => {
            find_edge_cuts_bezier_and_edge(cubic_a, cubic_b.start, cubic_b.end, a, b, temp_a, temp_b)
        }
        (false, true) => {
            find_edge_cuts_bezier_and_edge(cubic_b, cubic_a.start, cubic_a.end, b, a, temp_b, temp_a)
        }
        (false, false) => find_edge_cuts_two_edges(
            cubic_a.start,
            cubic_a.end,
            cubic_b.start,
            cubic_b.end,
            a,
            b,
            temp_a,
            temp_b,
        ),
    }
}

/// `findCuts` for one polygon: where it crosses itself.
fn find_self_cuts(candidate: &Polygon, temp_points: &mut Vec<TemporaryPoint>) {
    let n = candidate.count();
    if n == 0 {
        return;
    }
    let edge_count = if candidate.is_closed() { n } else { n - 1 };
    if edge_count == 0 {
        return;
    }
    if candidate.are_control_points_used() {
        for a in 0..edge_count - 1 {
            let mut cubic_a = candidate.bezier_segment(a);
            cubic_a.test_and_solve_trivial();
            let range_a = cubic_a.range();
            if cubic_a.is_bezier() {
                find_edge_cuts_one_bezier(&cubic_a, a, temp_points);
            }
            for b in a + 1..edge_count {
                let mut cubic_b = candidate.bezier_segment(b);
                cubic_b.test_and_solve_trivial();
                let range_b = cubic_b.range();
                if edges_overlap(a, b, &range_a, &range_b) {
                    // AOO passes one list as both outputs. Collect each side apart, then append
                    // them in the order AOO pushes them: the curve's side first.
                    let (mut found_a, mut found_b) = (Vec::new(), Vec::new());
                    find_edge_cuts(&cubic_a, &cubic_b, a, b, &mut found_a, &mut found_b);
                    if !cubic_a.is_bezier() && cubic_b.is_bezier() {
                        temp_points.extend(found_b);
                        temp_points.extend(found_a);
                    } else {
                        temp_points.extend(found_a);
                        temp_points.extend(found_b);
                    }
                }
            }
        }
    } else {
        let mut curr_a = candidate.point(0);
        for a in 0..edge_count - 1 {
            let next_a = candidate.point(if a + 1 == n { 0 } else { a + 1 });
            let range_a = Range2D::from_points(curr_a, next_a);
            let mut curr_b = candidate.point(a + 1);
            for b in a + 1..edge_count {
                let next_b = candidate.point(if b + 1 == n { 0 } else { b + 1 });
                let range_b = Range2D::from_points(curr_b, next_b);
                if edges_overlap(a, b, &range_a, &range_b) {
                    let mut found_b = Vec::new();
                    find_edge_cuts_two_edges(curr_a, next_a, curr_b, next_b, a, b, temp_points, &mut found_b);
                    // A pushes one point and B one after it, as with AOO's shared list.
                    temp_points.extend(found_b);
                }
                curr_b = next_b;
            }
            curr_a = next_a;
        }
    }
}

/// `findTouchesOnEdge`: points of `point_polygon` lying strictly inside a straight edge.
fn find_touches_on_edge(
    curr: Point,
    next: Point,
    point_polygon: &Polygon,
    index: usize,
    temp_points: &mut Vec<TemporaryPoint>,
) {
    let n = point_polygon.count();
    if n == 0 {
        return;
    }
    let range = Range2D::from_points(curr, next);
    let edge = next - curr;
    let normalized = normalize(edge);
    let test_using_x = edge.x.abs() > edge.y.abs();
    for a in 0..n {
        let test_point = point_polygon.point(a);
        if range.is_inside(test_point) && !point_equal(test_point, curr) && !point_equal(test_point, next) {
            let test = test_point - curr;
            if are_parallel(normalized, test) {
                let cut = if test_using_x {
                    test.x / edge.x
                } else {
                    test.y / edge.y
                };
                if more(cut, 0.0) && less(cut, 1.0) {
                    temp_points.push(TemporaryPoint::new(test_point, index, cut));
                }
            }
        }
    }
}

/// `B2DVector::normalize`.
fn normalize(v: kurbo::Vec2) -> kurbo::Vec2 {
    let len2 = v.x * v.x + v.y * v.y;
    if equal_zero(len2) {
        return kurbo::Vec2::ZERO;
    }
    if equal(1.0, len2) {
        return v;
    }
    let len = len2.sqrt();
    if equal_zero(len) { v } else { v / len }
}

/// `findTouchesOnCurve`.
fn find_touches_on_curve(
    cubic: &CubicBezier,
    point_polygon: &Polygon,
    index: usize,
    temp_points: &mut Vec<TemporaryPoint>,
) {
    let flat = flatten_for_cut_test(cubic);
    let mut vector = Vec::new();
    find_touches(&flat, point_polygon, &mut vector);
    transfer_cuts_from_flattened(&vector, &flat, index, temp_points);
}

/// `findTouches`: points of `point_polygon` lying on the edges of `edge_polygon`.
fn find_touches(edge_polygon: &Polygon, point_polygon: &Polygon, temp_points: &mut Vec<TemporaryPoint>) {
    let point_count = point_polygon.count();
    let edge_point_count = edge_polygon.count();
    if point_count == 0 || edge_point_count == 0 {
        return;
    }
    let edge_count = if edge_polygon.is_closed() {
        edge_point_count
    } else {
        edge_point_count - 1
    };
    let mut curr = edge_polygon.point(0);
    for a in 0..edge_count {
        let next_index = (a + 1) % edge_point_count;
        let next = edge_polygon.point(next_index);
        if !point_equal(curr, next) {
            let mut simple_edge = true;
            if edge_polygon.are_control_points_used() {
                let next_control = edge_polygon.next_control_point(a);
                let prev_control = edge_polygon.prev_control_point(next_index);
                if !point_equal(next_control, curr) || !point_equal(prev_control, next) {
                    simple_edge = false;
                    let cubic = CubicBezier::new(curr, next_control, prev_control, next);
                    find_touches_on_curve(&cubic, point_polygon, a, temp_points);
                }
            }
            if simple_edge {
                find_touches_on_edge(curr, next, point_polygon, a, temp_points);
            }
        }
        curr = next;
    }
}

/// `findCuts` for two polygons: where an edge of one crosses an edge of the other.
fn find_cuts(a: &Polygon, b: &Polygon, temp_a: &mut Vec<TemporaryPoint>, temp_b: &mut Vec<TemporaryPoint>) {
    let (count_a, count_b) = (a.count(), b.count());
    if count_a == 0 || count_b == 0 {
        return;
    }
    let edges_a = if a.is_closed() { count_a } else { count_a - 1 };
    let edges_b = if b.is_closed() { count_b } else { count_b - 1 };
    if edges_a == 0 || edges_b == 0 {
        return;
    }
    if a.are_control_points_used() || b.are_control_points_used() {
        for ia in 0..edges_a {
            let mut cubic_a = a.bezier_segment(ia);
            cubic_a.test_and_solve_trivial();
            let range_a = cubic_a.range();
            for ib in 0..edges_b {
                let mut cubic_b = b.bezier_segment(ib);
                cubic_b.test_and_solve_trivial();
                let range_b = cubic_b.range();
                if edges_overlap(ia, ib, &range_a, &range_b) {
                    find_edge_cuts(&cubic_a, &cubic_b, ia, ib, temp_a, temp_b);
                }
            }
        }
    } else {
        let mut curr_a = a.point(0);
        for ia in 0..edges_a {
            let next_a = a.point(if ia + 1 == count_a { 0 } else { ia + 1 });
            let range_a = Range2D::from_points(curr_a, next_a);
            let mut curr_b = b.point(0);
            for ib in 0..edges_b {
                let next_b = b.point(if ib + 1 == count_b { 0 } else { ib + 1 });
                let range_b = Range2D::from_points(curr_b, next_b);
                if edges_overlap(ia, ib, &range_a, &range_b) {
                    find_edge_cuts_two_edges(curr_a, next_a, curr_b, next_b, ia, ib, temp_a, temp_b);
                }
                curr_b = next_b;
            }
            curr_a = next_a;
        }
    }
}

/// `tools::addPointsAtCutsAndTouches` for one polygon: a point wherever it crosses or touches
/// itself.
pub fn add_points_at_cuts_and_touches(candidate: &Polygon) -> Polygon {
    if candidate.count() == 0 {
        return candidate.clone();
    }
    let mut temp_points = Vec::new();
    find_touches(candidate, candidate, &mut temp_points);
    find_self_cuts(candidate, &mut temp_points);
    merge_temporary_points(candidate, &mut temp_points)
}

/// `tools::addPointsAtCutsAndTouches` for a poly-polygon: a point wherever two of its polygons
/// cross or touch, and with `self_intersections` wherever one crosses or touches itself.
pub fn add_points_at_cuts_and_touches_all(candidate: &PolyPolygon, self_intersections: bool) -> PolyPolygon {
    let n = candidate.count();
    if n == 0 {
        return candidate.clone();
    }
    if n == 1 {
        if self_intersections {
            return PolyPolygon::from(add_points_at_cuts_and_touches(candidate.polygon(0)));
        }
        return candidate.clone();
    }
    let polygons: Vec<Polygon> = candidate
        .iter()
        .map(|p| {
            if self_intersections {
                add_points_at_cuts_and_touches(p)
            } else {
                p.clone()
            }
        })
        .collect();
    let ranges: Vec<Range2D> = polygons.iter().map(Polygon::range).collect();
    let mut temp: Vec<Vec<TemporaryPoint>> = vec![Vec::new(); n];
    for a in 0..n {
        for b in 0..n {
            if a != b && ranges[a].overlaps(&ranges[b]) {
                find_touches(&polygons[a], &polygons[b], &mut temp[a]);
            }
            if a < b && ranges[a].overlaps(&ranges[b]) {
                let (head, tail) = temp.split_at_mut(b);
                find_cuts(&polygons[a], &polygons[b], &mut head[a], &mut tail[0]);
            }
        }
    }
    let mut out = PolyPolygon::new();
    for (polygon, mut points) in polygons.iter().zip(temp) {
        out.append(merge_temporary_points(polygon, &mut points));
    }
    out
}
