//! `b2dpolypolygoncutter`, ported from `main/basegfx/source/polygon/b2dpolypolygoncutter.cxx`.
//!
//! The polygon set operations. Every operation first puts a point wherever the polygons cross
//! or touch, then reconnects the edges at those points so no polygon crosses another or itself
//! (the "solver"), drops the polygons that enclose no area, and keeps the polygons whose winding
//! depth the operation wants.

use crate::bezier::point_equal;
use crate::cut_and_touch::{
    add_points_at_cuts_and_touches, add_points_at_cuts_and_touches_all, sort_by_less,
};
use crate::polygon::vec_is_zero;
use crate::range::Range2D;
use crate::tools::{
    Orientation, correct_orientations, is_polygon_inside, orientation, simplify_curve_segments,
};
use crate::{CubicBezier, PolyPolygon, Polygon};
use kurbo::{Point, Vec2};
use rso_base::numeric::{equal, less, less_or_equal, more_or_equal};

/// `PN`: a point, its own index, and the indices of the points before and after it.
#[derive(Clone, Copy, Debug)]
struct PointNode {
    point: Point,
    index: usize,
    prev: usize,
    next: usize,
}

/// `VN`: a point's control vectors, kept only when curves are involved.
#[derive(Clone, Copy, Debug)]
struct VectorNode {
    prev: Vec2,
    next: Vec2,
    original_next: Vec2,
}

/// `solver`: the polygons with their edges reconnected at every shared point.
struct Solver {
    original: PolyPolygon,
    points: Vec<PointNode>,
    vectors: Vec<VectorNode>,
    /// `maSNV`: the indices of `points`, sorted by position.
    sorted: Vec<usize>,
    /// Points that were nearly but not exactly equal, and the middle they were moved to.
    corrections: Vec<(Point, Point)>,
    is_curve: bool,
    changed: bool,
}

/// `impLeftOfEdges`: whether `test` points into the corner from `a` to `b`.
fn left_of_edges(a: Vec2, b: Vec2, test: Vec2) -> bool {
    if a.cross(b) > 0.0 {
        more_or_equal(a.cross(test), 0.0) && less_or_equal(b.cross(test), 0.0)
    } else {
        let bool_a = less_or_equal(a.cross(test), 0.0);
        let bool_b = more_or_equal(b.cross(test), 0.0);
        !(bool_a && bool_b)
    }
}

/// The vector from a curve's start to its middle.
fn to_middle(cubic: &CubicBezier) -> Vec2 {
    cubic.interpolate_point(0.5) - cubic.start
}

impl Solver {
    fn empty(original: PolyPolygon) -> Self {
        Self {
            original,
            points: Vec::new(),
            vectors: Vec::new(),
            sorted: Vec::new(),
            corrections: Vec::new(),
            is_curve: false,
            changed: false,
        }
    }

    /// `solver(const B2DPolygon&)`.
    fn for_polygon(original: &Polygon) -> Self {
        let mut solver = Self::empty(PolyPolygon::from(original.clone()));
        if original.count() > 0 {
            let mut geometry = add_points_at_cuts_and_touches(original);
            geometry.remove_double_points();
            let geometry = simplify_curve_segments(&geometry);
            solver.is_curve = geometry.are_control_points_used();
            let n = geometry.count();
            if n > 3 || (n > 1 && solver.is_curve) {
                solver.add_polygon(0, &geometry);
                solver.solve();
            }
        }
        solver
    }

    /// `solver(const B2DPolyPolygon&)`.
    fn for_poly_polygon(original: &PolyPolygon) -> Self {
        let mut solver = Self::empty(original.clone());
        if original.count() > 0 {
            let mut geometry = add_points_at_cuts_and_touches_all(original, true);
            geometry.remove_double_points();
            let mut simplified = PolyPolygon::new();
            for polygon in geometry.iter() {
                simplified.append(simplify_curve_segments(polygon));
            }
            solver.is_curve = simplified.are_control_points_used();
            let total: usize = simplified.iter().map(Polygon::count).sum();
            if total > 0 {
                let mut insert_index = 0;
                for polygon in simplified.iter() {
                    if polygon.count() > 0 {
                        solver.add_polygon(insert_index, polygon);
                        insert_index += polygon.count();
                    }
                }
                solver.solve();
            }
        }
        solver
    }

    /// `impAddPolygon`.
    fn add_polygon(&mut self, pos: usize, geometry: &Polygon) {
        let n = geometry.count();
        for a in 0..n {
            let point = geometry.point(a);
            self.points.push(PointNode {
                point,
                index: pos + a,
                prev: pos + if a != 0 { a - 1 } else { n - 1 },
                next: pos + if a + 1 == n { 0 } else { a + 1 },
            });
            if self.is_curve {
                let next = geometry.next_control_point(a) - point;
                self.vectors.push(VectorNode {
                    prev: geometry.prev_control_point(a) - point,
                    next,
                    original_next: next,
                });
            }
            self.sorted.push(self.points.len() - 1);
        }
    }

    /// `SN::operator<`: by x, then y, both nearly-equal-aware, then by index.
    fn sort_less(points: &[PointNode], a: usize, b: usize) -> bool {
        let (pa, pb) = (&points[a], &points[b]);
        if equal(pa.point.x, pb.point.x) {
            if equal(pa.point.y, pb.point.y) {
                pa.index < pb.index
            } else {
                less(pa.point.y, pb.point.y)
            }
        } else {
            less(pa.point.x, pb.point.x)
        }
    }

    /// `impSwitchNext`.
    fn switch_next(&mut self, a: usize, b: usize) {
        let next_a = self.points[a].next;
        self.points[a].next = self.points[b].next;
        self.points[b].next = next_a;
        if self.is_curve {
            let (ia, ib) = (self.points[a].index, self.points[b].index);
            let next_a = self.vectors[ia].next;
            self.vectors[ia].next = self.vectors[ib].next;
            self.vectors[ib].next = next_a;
        }
        self.changed = true;
    }

    /// `createSegment`: the curve from point `node` to its next (or previous) point.
    fn segment(&self, node: usize, prev: bool) -> CubicBezier {
        let pn = &self.points[node];
        let start = pn.point;
        let end = self.points[if prev { pn.prev } else { pn.next }].point;
        let vn = &self.vectors[pn.index];
        let control_a = if prev { vn.prev } else { vn.next };
        let control_b = if prev {
            self.vectors[self.points[pn.prev].index].original_next
        } else {
            self.vectors[self.points[pn.next].index].prev
        };
        CubicBezier::new(start, start + control_a, end + control_b, end)
    }

    /// `impHandleCommon`: two points at the same place; reconnects them if the polygons cross
    /// there rather than touch.
    fn handle_common(&mut self, a: usize, b: usize) {
        if self.is_curve {
            self.handle_common_curve(a, b);
        } else {
            self.handle_common_straight(a, b);
        }
    }

    fn handle_common_curve(&mut self, a: usize, b: usize) {
        let next_a = self.segment(a, false);
        let prev_a = self.segment(a, true);
        if next_a.equal(&prev_a) {
            return;
        }
        let next_b = self.segment(b, false);
        let prev_b = self.segment(b, true);
        if next_b.equal(&prev_b) {
            return;
        }
        if prev_a.equal(&prev_b) {
            // Common edge entering, or both edges common: nothing to do either way.
        } else if prev_a.equal(&next_b) {
            if !next_a.equal(&prev_b) {
                self.switch_next(a, b);
            }
        } else if next_a.equal(&next_b) {
            let mut a2 = self.points[a].next;
            let mut b2 = self.points[b].next;
            let mut on_edge = true;
            // AOO's loop ends when it gets back to `a` (it tests that twice).
            loop {
                let next_a2 = self.segment(a2, false);
                let next_b2 = self.segment(b2, false);
                if next_a2.equal(&next_b2) {
                    a2 = self.points[a2].next;
                    b2 = self.points[b2].next;
                } else {
                    on_edge = false;
                }
                if !(on_edge && a2 != a) {
                    break;
                }
            }
            if !on_edge {
                let enter = left_of_edges(to_middle(&prev_a), to_middle(&next_a), to_middle(&prev_b));
                let next_a2 = self.segment(a2, false);
                let prev_a2 = self.segment(a2, true);
                let next_b2 = self.segment(b2, false);
                let leave = left_of_edges(to_middle(&prev_a2), to_middle(&next_a2), to_middle(&next_b2));
                if enter != leave {
                    self.switch_next(a, b);
                }
            }
        } else if next_a.equal(&prev_b) {
            self.switch_next(a, b);
        } else {
            let (pa, na) = (to_middle(&prev_a), to_middle(&next_a));
            let enter = left_of_edges(pa, na, to_middle(&prev_b));
            let leave = left_of_edges(pa, na, to_middle(&next_b));
            if enter != leave {
                self.switch_next(a, b);
            }
        }
    }

    fn handle_common_straight(&mut self, a: usize, b: usize) {
        let p = &self.points;
        let next_a = p[p[a].next].point;
        let prev_a = p[p[a].prev].point;
        if point_equal(next_a, prev_a) {
            return;
        }
        let next_b = p[p[b].next].point;
        let prev_b = p[p[b].prev].point;
        if point_equal(next_b, prev_b) {
            return;
        }
        if point_equal(prev_a, prev_b) {
            // Common edge entering, or both edges common: nothing to do either way.
        } else if point_equal(prev_a, next_b) {
            if !point_equal(next_a, prev_b) {
                self.switch_next(a, b);
            }
        } else if point_equal(next_a, next_b) {
            let mut a2 = p[a].next;
            let mut b2 = p[b].next;
            let mut on_edge = true;
            loop {
                let next_a2 = p[p[a2].next].point;
                let next_b2 = p[p[b2].next].point;
                if point_equal(next_a2, next_b2) {
                    a2 = p[a2].next;
                    b2 = p[b2].next;
                } else {
                    on_edge = false;
                }
                if !(on_edge && a2 != a) {
                    break;
                }
            }
            if !on_edge {
                let point_e = p[a].point;
                let enter = left_of_edges(prev_a - point_e, next_a - point_e, prev_b - point_e);
                let point_l = p[a2].point;
                let leave = left_of_edges(
                    p[p[a2].prev].point - point_l,
                    p[p[a2].next].point - point_l,
                    p[p[b2].next].point - point_l,
                );
                if enter != leave {
                    self.switch_next(a, b);
                }
            }
        } else if point_equal(next_a, prev_b) {
            self.switch_next(a, b);
        } else {
            let point = p[a].point;
            let (pa, na) = (prev_a - point, next_a - point);
            let enter = left_of_edges(pa, na, prev_b - point);
            let leave = left_of_edges(pa, na, next_b - point);
            if enter != leave {
                self.switch_next(a, b);
            }
        }
    }

    /// `impSolve`.
    fn solve(&mut self) {
        {
            let points = &self.points;
            sort_by_less(&mut self.sorted, |&a, &b| Self::sort_less(points, a, b));
        }
        let n = self.sorted.len();
        if n == 0 {
            return;
        }
        // Points that are nearly but not exactly equal all move to their middle, so the
        // comparisons below treat them as one point.
        let mut last = self.sorted[0];
        for a in 1..n {
            let current = self.sorted[a];
            let (pl, pc) = (self.points[last].point, self.points[current].point);
            if point_equal(pl, pc) && (pl.x != pc.x || pl.y != pc.y) {
                let middle = Point::new((pl.x + pc.x) * 0.5, (pl.y + pc.y) * 0.5);
                if pl.x != middle.x || pl.y != middle.y {
                    self.corrections.push((pl, middle));
                    self.points[last].point = middle;
                }
                if pc.x != middle.x || pc.y != middle.y {
                    self.corrections.push((pc, middle));
                    self.points[current].point = middle;
                }
            }
            last = current;
        }
        for a in 0..n - 1 {
            let node_a = self.sorted[a];
            let mut b = a + 1;
            while b < n && point_equal(self.points[node_a].point, self.points[self.sorted[b]].point) {
                self.handle_common(node_a, self.sorted[b]);
                b += 1;
            }
        }
    }

    /// `getB2DPolyPolygon`.
    fn into_poly_polygon(mut self) -> PolyPolygon {
        if self.changed {
            let mut out = PolyPolygon::new();
            let n = self.points.len();
            let mut countdown = n;
            let mut a = 0;
            while countdown > 0 && a < n {
                if self.points[a].index != usize::MAX {
                    let mut part = Polygon::new();
                    let mut curr = a;
                    loop {
                        let point = self.points[curr].point;
                        part.append(point);
                        if self.is_curve {
                            let vn = self.vectors[self.points[curr].index];
                            let last = part.count() - 1;
                            if !vec_is_zero(vn.prev) {
                                part.set_prev_control_point(last, point + vn.prev);
                            }
                            if !vec_is_zero(vn.next) {
                                part.set_next_control_point(last, point + vn.next);
                            }
                        }
                        self.points[curr].index = usize::MAX;
                        countdown -= 1;
                        curr = self.points[curr].next;
                        if curr == a || self.points[curr].index == usize::MAX {
                            break;
                        }
                    }
                    part.set_closed(true);
                    out.append(part);
                }
                a += 1;
            }
            out
        } else {
            if self.corrections.is_empty() {
                return self.original;
            }
            let mut out = self.original.clone();
            for a in 0..out.count() {
                let mut temp = out.polygon(a).clone();
                let mut changed = false;
                for b in 0..temp.count() {
                    let candidate = temp.point(b);
                    for &(from, to) in &self.corrections {
                        if from.x == candidate.x && from.y == candidate.y {
                            temp.set_point(b, to);
                            changed = true;
                        }
                    }
                }
                if changed {
                    out.set_polygon(a, temp);
                }
            }
            out
        }
    }
}

/// `tools::solveCrossovers` for a poly-polygon: its polygons reconnected wherever they cross,
/// so none crosses another or itself.
pub fn solve_crossovers(candidate: &PolyPolygon) -> PolyPolygon {
    if candidate.count() > 1 {
        Solver::for_poly_polygon(candidate).into_poly_polygon()
    } else {
        candidate.clone()
    }
}

/// `tools::solveCrossovers` for one polygon: split into polygons wherever it crosses itself.
pub fn solve_crossovers_polygon(candidate: &Polygon) -> PolyPolygon {
    Solver::for_polygon(candidate).into_poly_polygon()
}

/// `tools::stripNeutralPolygons`: the polygons that enclose some area.
pub fn strip_neutral_polygons(candidate: &PolyPolygon) -> PolyPolygon {
    let mut out = PolyPolygon::new();
    for polygon in candidate.iter() {
        if orientation(polygon) != Orientation::Neutral {
            out.append(polygon.clone());
        }
    }
    out
}

/// `StripHelper`.
struct StripHelper {
    range: Range2D,
    depth: i64,
    orientation: Orientation,
}

fn strip_helpers(candidate: &PolyPolygon, depth_positive: i64) -> Vec<StripHelper> {
    candidate
        .iter()
        .map(|polygon| {
            let orientation = orientation(polygon);
            StripHelper {
                range: polygon.range(),
                depth: if orientation == Orientation::Negative {
                    -1
                } else {
                    depth_positive
                },
                orientation,
            }
        })
        .collect()
}

/// Whether polygon `inner` (with range `inner_range`) lies inside polygon `outer`.
fn contained(outer: &Polygon, outer_range: &Range2D, inner: &Polygon, inner_range: &Range2D) -> bool {
    outer_range.is_inside_range(inner_range) && is_polygon_inside(outer, inner, true)
}

fn orientation_step(orientation: Orientation) -> i64 {
    if orientation == Orientation::Negative {
        -1
    } else {
        1
    }
}

/// `tools::createNonzeroConform`: the polygons that make up the area a nonzero fill would cover.
pub fn create_nonzero_conform(candidate: &PolyPolygon) -> PolyPolygon {
    let solved = if candidate.count() == 1 {
        solve_crossovers_polygon(candidate.polygon(0))
    } else {
        solve_crossovers(candidate)
    };
    let solved = strip_neutral_polygons(&solved);
    let n = solved.count();
    if n <= 1 {
        return solved;
    }
    let mut helpers = strip_helpers(&solved, 1);
    for a in 0..n - 1 {
        let cand_a = solved.polygon(a);
        for b in a + 1..n {
            let cand_b = solved.polygon(b);
            if contained(cand_b, &helpers[b].range, cand_a, &helpers[a].range) {
                helpers[a].depth += orientation_step(helpers[b].orientation);
            }
            if contained(cand_a, &helpers[a].range, cand_b, &helpers[b].range) {
                helpers[b].depth += orientation_step(helpers[a].orientation);
            }
        }
    }
    let mut out = PolyPolygon::new();
    for (polygon, helper) in solved.iter().zip(&helpers) {
        if (-1..=1).contains(&helper.depth) {
            out.append(polygon.clone());
        }
    }
    out
}

/// `tools::stripDispensablePolygons`: the polygons at winding depth zero, or with
/// `keep_above_zero` at depth one or more.
pub fn strip_dispensable_polygons(candidate: &PolyPolygon, keep_above_zero: bool) -> PolyPolygon {
    let n = candidate.count();
    let mut out = PolyPolygon::new();
    if n == 0 {
        return out;
    }
    if n == 1 {
        if !keep_above_zero && orientation(candidate.polygon(0)) == Orientation::Positive {
            out = candidate.clone();
        }
        return out;
    }
    let mut helpers = strip_helpers(candidate, 0);
    for a in 0..n - 1 {
        let cand_a = candidate.polygon(a);
        for b in a + 1..n {
            let cand_b = candidate.polygon(b);
            let a_in_b = contained(cand_b, &helpers[b].range, cand_a, &helpers[a].range);
            let b_in_a = contained(cand_a, &helpers[a].range, cand_b, &helpers[b].range);
            if a_in_b && b_in_a {
                if helpers[a].orientation == helpers[b].orientation {
                    helpers[a].depth += 1;
                } else {
                    helpers[a].depth = -(n as i64);
                    helpers[b].depth = -(n as i64);
                }
            } else if a_in_b {
                helpers[a].depth += orientation_step(helpers[b].orientation);
            } else if b_in_a {
                helpers[b].depth += orientation_step(helpers[a].orientation);
            }
        }
    }
    for (polygon, helper) in candidate.iter().zip(&helpers) {
        let accept = if keep_above_zero {
            helper.depth >= 1
        } else {
            helper.depth == 0
        };
        if accept {
            out.append(polygon.clone());
        }
    }
    out
}

/// `tools::prepareForPolygonOperation` for one polygon: uncrossed, with the empty parts dropped
/// and the holes turned the other way from their outlines.
pub fn prepare_polygon_for_polygon_operation(candidate: &Polygon) -> PolyPolygon {
    let solved = Solver::for_polygon(candidate).into_poly_polygon();
    correct_orientations(&strip_neutral_polygons(&solved))
}

/// `tools::prepareForPolygonOperation` for a poly-polygon.
pub fn prepare_for_polygon_operation(candidate: &PolyPolygon) -> PolyPolygon {
    let solved = Solver::for_poly_polygon(candidate).into_poly_polygon();
    correct_orientations(&strip_neutral_polygons(&solved))
}

/// Both inputs in one poly-polygon, uncrossed, with the empty parts dropped.
fn combined(first: &PolyPolygon, second: &PolyPolygon) -> PolyPolygon {
    let mut all = first.clone();
    all.append_all(second);
    strip_neutral_polygons(&solve_crossovers(&all))
}

/// `tools::solvePolygonOperationOr`: the area covered by either input. Both inputs must have
/// gone through [`prepare_for_polygon_operation`].
pub fn solve_polygon_operation_or(a: &PolyPolygon, b: &PolyPolygon) -> PolyPolygon {
    if a.count() == 0 {
        b.clone()
    } else if b.count() == 0 {
        a.clone()
    } else {
        strip_dispensable_polygons(&combined(a, b), false)
    }
}

/// `tools::solvePolygonOperationXor`: the area covered by exactly one input.
pub fn solve_polygon_operation_xor(a: &PolyPolygon, b: &PolyPolygon) -> PolyPolygon {
    if a.count() == 0 {
        b.clone()
    } else if b.count() == 0 {
        a.clone()
    } else {
        correct_orientations(&combined(a, b))
    }
}

/// `tools::solvePolygonOperationAnd`: the area covered by both inputs.
pub fn solve_polygon_operation_and(a: &PolyPolygon, b: &PolyPolygon) -> PolyPolygon {
    if a.count() == 0 || b.count() == 0 {
        PolyPolygon::new()
    } else {
        strip_dispensable_polygons(&combined(a, b), true)
    }
}

/// `tools::solvePolygonOperationDiff`: the area of `a` that `b` doesn't cover.
pub fn solve_polygon_operation_diff(a: &PolyPolygon, b: &PolyPolygon) -> PolyPolygon {
    if a.count() == 0 {
        PolyPolygon::new()
    } else if b.count() == 0 {
        a.clone()
    } else {
        let mut flipped = b.clone();
        flipped.flip();
        strip_dispensable_polygons(&combined(&flipped, a), false)
    }
}

/// `tools::mergeToSinglePolyPolygon`: the union of all inputs, merged pairwise.
pub fn merge_to_single_poly_polygon(input: &[PolyPolygon]) -> PolyPolygon {
    let mut current: Vec<PolyPolygon> = Vec::new();
    for item in input {
        let candidate = prepare_for_polygon_operation(item);
        let candidate_range = candidate.range();
        // A part that overlaps none of the collected ones joins one without a set operation.
        let mut merged = false;
        for target in current.iter_mut() {
            if !candidate_range.overlaps(&target.range()) {
                target.append_all(&candidate);
                merged = true;
                break;
            }
        }
        if !merged {
            current.push(candidate);
        }
    }
    while current.len() > 1 {
        let mut next = Vec::with_capacity(current.len() / 2 + 1);
        for pair in current.chunks(2) {
            match pair {
                [a, b] => next.push(solve_polygon_operation_or(a, b)),
                [a] => next.push(a.clone()),
                _ => unreachable!(),
            }
        }
        current = next;
    }
    current.pop().unwrap_or_default()
}
