//! `B2DCubicBezier`, ported from `main/basegfx/source/curve/b2dcubicbezier.cxx`.
//!
//! Only what the suite uses so far: evaluation, splitting, extrema and the two adaptive
//! subdivisions that turn a curve into line segments. Those keep AOO's recursion exactly, so a
//! curve breaks into the same points AOO draws.

use std::f64::consts::PI;

use crate::Polygon;
use crate::range::Range2D;
use kurbo::{Point, Vec2};
use rso_base::numeric::{equal, equal_zero, less_or_equal, more_or_equal};

/// `#i37443#`: how much the angle criterion loosens with each level of recursion.
const FACTOR_FOR_UNSHARPEN: f64 = 1.6;

/// One cubic Bézier segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    pub start: Point,
    pub control_a: Point,
    pub control_b: Point,
    pub end: Point,
}

/// `B2DTuple::operator==`: both coordinates exactly equal.
fn same(a: Point, b: Point) -> bool {
    a.x == b.x && a.y == b.y
}

/// `B2DTuple::equal`: both coordinates within `fTools::equal`.
pub(crate) fn point_equal(a: Point, b: Point) -> bool {
    equal(a.x, b.x) && equal(a.y, b.y)
}

fn vec_is_zero(v: Vec2) -> bool {
    equal_zero(v.x) && equal_zero(v.y)
}

/// `basegfx::interpolate` for tuples.
pub(crate) fn interpolate(a: Point, b: Point, t: f64) -> Point {
    if same(a, b) || t <= 0.0 {
        a
    } else if t >= 1.0 {
        b
    } else {
        Point::new((b.x - a.x) * t + a.x, (b.y - a.y) * t + a.y)
    }
}

/// `basegfx::average` for two tuples.
fn average(a: Point, b: Point) -> Point {
    let mid = |p: f64, q: f64| if p == q { p } else { (p + q) * 0.5 };
    Point::new(mid(a.x, b.x), mid(a.y, b.y))
}

/// `B2DVector::angle`: the signed angle from `a` to `b`.
fn angle(a: Vec2, b: Vec2) -> f64 {
    (a.x * b.y - a.y * b.x).atan2(a.x * b.x + a.y * b.y)
}

/// `B2DVector::getLength`.
pub(crate) fn vector_length(v: Vec2) -> f64 {
    if equal_zero(v.x) {
        v.y.abs()
    } else if equal_zero(v.y) {
        v.x.abs()
    } else {
        v.x.hypot(v.y)
    }
}

/// `basegfx::areParallel`.
pub(crate) fn are_parallel(a: Vec2, b: Vec2) -> bool {
    equal(a.x * b.y, a.y * b.x)
}

/// De Casteljau halving: the left curve's control points, the split point, the right curve's.
fn halve(pa: Point, ea: Point, eb: Point, pb: Point) -> [Point; 5] {
    let s1l = average(pa, ea);
    let s1c = average(ea, eb);
    let s1r = average(eb, pb);
    let s2l = average(s1l, s1c);
    let s2r = average(s1c, s1r);
    let s3c = average(s2l, s2r);
    [s1l, s2l, s3c, s2r, s1r]
}

impl CubicBezier {
    pub fn new(start: Point, control_a: Point, control_b: Point, end: Point) -> Self {
        Self {
            start,
            control_a,
            control_b,
            end,
        }
    }

    /// `equal`: all four points within `fTools::equal`.
    pub fn equal(&self, other: &CubicBezier) -> bool {
        point_equal(self.start, other.start)
            && point_equal(self.end, other.end)
            && point_equal(self.control_a, other.control_a)
            && point_equal(self.control_b, other.control_b)
    }

    /// `testAndSolveTrivialBezier`: a curve whose control points lie on the chord, between its
    /// ends, is a straight line; put the control points back on the end points.
    pub fn test_and_solve_trivial(&mut self) {
        if same(self.control_a, self.start) && same(self.control_b, self.end) {
            return;
        }
        let edge = self.end - self.start;
        if vec_is_zero(edge) {
            return;
        }
        let vec_a = self.control_a - self.start;
        let vec_b = self.control_b - self.end;
        let mut a_trivial = vec_is_zero(vec_a);
        let mut b_trivial = vec_is_zero(vec_b);
        let inverse_edge_length = if a_trivial && b_trivial {
            1.0
        } else {
            1.0 / vector_length(edge)
        };
        if !a_trivial && equal_zero(vec_a.cross(edge) * inverse_edge_length) {
            let scale = factor_along(vec_a, edge);
            if more_or_equal(scale, 0.0) && less_or_equal(scale, 1.0) {
                a_trivial = true;
            }
        }
        if a_trivial && !b_trivial && equal_zero(vec_b.cross(edge) * inverse_edge_length) {
            let scale = factor_along(vec_b, edge);
            if less_or_equal(scale, 0.0) && more_or_equal(scale, -1.0) {
                b_trivial = true;
            }
        }
        if a_trivial && b_trivial {
            self.control_a = self.start;
            self.control_b = self.end;
        }
    }

    /// `getRange`: the box around all four points.
    pub(crate) fn range(&self) -> Range2D {
        let mut r = Range2D::from_points(self.start, self.end);
        r.expand(self.control_a);
        r.expand(self.control_b);
        r
    }

    /// `adaptiveSubdivideByCount`: appends `count` evenly spaced points, then the end point (not
    /// the start point).
    pub fn adaptive_subdivide_by_count(&self, target: &mut Polygon, count: u32) {
        let len_fact = 1.0 / f64::from(count + 1);
        for a in 1..=count {
            target.append(self.interpolate_point(f64::from(a) * len_fact));
        }
        target.append(self.end);
    }

    /// Whether either control point is off its end point, so this is a curve.
    pub fn is_bezier(&self) -> bool {
        !same(self.control_a, self.start) || !same(self.control_b, self.end)
    }

    /// The point at parameter `t` in `[0, 1]`.
    pub fn interpolate_point(&self, t: f64) -> Point {
        if !self.is_bezier() {
            return interpolate(self.start, self.end, t);
        }
        let s1l = interpolate(self.start, self.control_a, t);
        let s1c = interpolate(self.control_a, self.control_b, t);
        let s1r = interpolate(self.control_b, self.end, t);
        let s2l = interpolate(s1l, s1c, t);
        let s2r = interpolate(s1c, s1r, t);
        interpolate(s2l, s2r, t)
    }

    /// The two halves either side of `t`.
    pub fn split(&self, t: f64) -> (CubicBezier, CubicBezier) {
        if !self.is_bezier() {
            let at = interpolate(self.start, self.end, t);
            return (
                Self::new(self.start, self.start, at, at),
                Self::new(at, at, self.end, self.end),
            );
        }
        let s1l = interpolate(self.start, self.control_a, t);
        let s1c = interpolate(self.control_a, self.control_b, t);
        let s1r = interpolate(self.control_b, self.end, t);
        let s2l = interpolate(s1l, s1c, t);
        let s2r = interpolate(s1c, s1r, t);
        let s3c = interpolate(s2l, s2r, t);
        (
            Self::new(self.start, s1l, s2l, s3c),
            Self::new(s3c, s2r, s1r, self.end),
        )
    }

    /// `getAllExtremumPositions`: where the x or the y derivative is zero, strictly inside
    /// `(0, 1)`.
    pub fn all_extremum_positions(&self) -> Vec<f64> {
        let mut results = Vec::with_capacity(4);
        let diff = self.control_a - self.control_b;
        let start = self.start.to_vec2();
        let control_a = self.control_a.to_vec2();
        let end = self.end.to_vec2();
        for (c_a, d, s, e) in [
            (control_a.x, diff.x, start.x, end.x),
            (control_a.y, diff.y, start.y, end.y),
        ] {
            // dBezier/dt = t*t*a - 2*t*b + c
            let mut c = c_a - s;
            let b = c + d;
            let a = 3.0 * d + (e - s);
            if equal_zero(c) {
                c = 0.0;
            }
            if !equal_zero(a) {
                let discriminant = b * b - a * c;
                if discriminant >= 0.0 {
                    let root = discriminant.sqrt();
                    // Both roots, avoiding a numerically unstable subtraction.
                    let q = b + if b >= 0.0 { root } else { -root };
                    push_extremum(q / a, &mut results);
                    if !equal_zero(root) {
                        push_extremum(c / q, &mut results);
                    }
                }
            } else if !equal_zero(b) {
                push_extremum(c / (2.0 * b), &mut results);
            }
        }
        results
    }

    /// `getMinimumExtremumPosition`: the first extremum along the curve, if any.
    pub fn minimum_extremum_position(&self) -> Option<f64> {
        self.all_extremum_positions().into_iter().reduce(f64::min)
    }

    /// `adaptiveSubdivideByDistance`: appends points (not the start point) until each piece is
    /// within `bound` of its chord.
    pub fn adaptive_subdivide_by_distance(&self, target: &mut Polygon, bound: f64) {
        if self.is_bezier() {
            subdivide_distance(
                [self.start, self.control_a, self.control_b, self.end],
                target,
                bound * bound,
                f64::MAX,
                30,
            );
        } else {
            target.append(self.end);
        }
    }

    /// `adaptiveSubdivideByAngle`: appends points (not the start point) until neighbouring pieces
    /// turn by less than `bound_degrees`. With `allow_unsharpen` the bound loosens with depth.
    pub fn adaptive_subdivide_by_angle(
        &self,
        target: &mut Polygon,
        bound_degrees: f64,
        allow_unsharpen: bool,
    ) {
        if self.is_bezier() {
            subdivide_angle_start(
                [self.start, self.control_a, self.control_b, self.end],
                target,
                bound_degrees * PI / 180.0,
                allow_unsharpen,
            );
        } else {
            target.append(self.end);
        }
    }
}

/// `impCheckExtremumResult`: keep candidates clearly inside `(0, 1)`.
fn push_extremum(candidate: f64, results: &mut Vec<f64>) {
    if candidate > 0.0 && !equal_zero(candidate) && candidate < 1.0 && !equal_zero(candidate - 1.0) {
        results.push(candidate);
    }
}

/// `ImpSubDivDistance`.
fn subdivide_distance(
    [pa, ea, eb, pb]: [Point; 4],
    target: &mut Polygon,
    bound2: f64,
    mut last_error2: f64,
    mut depth: u16,
) {
    if depth > 0 {
        // Schaback's flatness bound: the distance between the curve and the line through its end
        // points is at most max_j ||b_j - b_0 - j/n (b_n - b_0)||.
        let j1x = ea.x - pa.x - 1.0 / 3.0 * (pb.x - pa.x);
        let j1y = ea.y - pa.y - 1.0 / 3.0 * (pb.y - pa.y);
        let j2x = eb.x - pa.x - 2.0 / 3.0 * (pb.x - pa.x);
        let j2y = eb.y - pa.y - 2.0 / 3.0 * (pb.y - pa.y);
        let error2 = (j1x * j1x + j1y * j1y).max(j2x * j2x + j2y * j2y);
        // Stop once the error no longer improves (a guard against rounding) or is within bound.
        if last_error2 > error2 && error2 >= bound2 {
            last_error2 = error2;
        } else {
            depth = 0;
        }
    }
    if depth > 0 {
        let [s1l, s2l, s3c, s2r, s1r] = halve(pa, ea, eb, pb);
        subdivide_distance([pa, s1l, s2l, s3c], target, bound2, last_error2, depth - 1);
        subdivide_distance([s3c, s2r, s1r, pb], target, bound2, last_error2, depth - 1);
    } else {
        target.append(pb);
    }
}

/// `ImpSubDivAngle`.
fn subdivide_angle(
    [pa, ea, eb, pb]: [Point; 4],
    target: &mut Polygon,
    mut bound: f64,
    allow_unsharpen: bool,
    mut depth: u16,
) {
    if depth > 0 {
        let mut left = ea - pa;
        let mut right = eb - pb;
        // #i72104#
        if vec_is_zero(left) {
            left = eb - pa;
        }
        if vec_is_zero(right) {
            right = ea - pb;
        }
        if angle(left, right).abs() > PI - bound {
            depth = 0;
        } else if allow_unsharpen {
            bound *= FACTOR_FOR_UNSHARPEN;
        }
    }
    if depth > 0 {
        let [s1l, s2l, s3c, s2r, s1r] = halve(pa, ea, eb, pb);
        subdivide_angle([pa, s1l, s2l, s3c], target, bound, allow_unsharpen, depth - 1);
        subdivide_angle([s3c, s2r, s1r, pb], target, bound, allow_unsharpen, depth - 1);
    } else {
        target.append(pb);
    }
}

/// The share of `base` that `v` covers, measured along `base`'s longer axis.
fn factor_along(v: Vec2, base: Vec2) -> f64 {
    if base.x.abs() > base.y.abs() {
        v.x / base.x
    } else {
        v.y / base.y
    }
}

/// `ImpSubDivAngleStart`: the first level, which also recognises straight lines whose control
/// points sit on the chord.
fn subdivide_angle_start(
    [pa, ea, eb, pb]: [Point; 4],
    target: &mut Polygon,
    bound: f64,
    allow_unsharpen: bool,
) {
    let mut depth: u16 = 8;
    let left = ea - pa;
    let right = eb - pb;
    let mut left_zero = vec_is_zero(left);
    let mut right_zero = vec_is_zero(right);
    let mut all_parallel = false;

    if left_zero && right_zero {
        depth = 0;
    } else {
        let base = pb - pa;
        if !vec_is_zero(base) {
            let left_parallel = left_zero || are_parallel(left, base);
            let right_parallel = right_zero || are_parallel(right, base);
            if left_parallel && right_parallel {
                all_parallel = true;
                if !left_zero && (0.0..=1.0).contains(&factor_along(left, base)) {
                    left_zero = true;
                }
                if !right_zero && (0.0..=1.0).contains(&factor_along(right, -base)) {
                    right_zero = true;
                }
                if left_zero && right_zero {
                    depth = 0;
                }
            }
        }
    }

    if depth > 0 {
        let [s1l, s2l, s3c, s2r, s1r] = halve(pa, ea, eb, pb);
        let smaller_left = (all_parallel && left_zero) || {
            let outer = if left_zero { s2l - s1l } else { s1l - pa };
            angle(outer, s2l - s3c).abs() > PI - bound
        };
        let smaller_right = (all_parallel && right_zero) || {
            let outer = if right_zero { s2r - s1r } else { s1r - pb };
            angle(s2r - s3c, outer).abs() > PI - bound
        };
        if smaller_left && smaller_right {
            depth = 0;
        } else {
            if smaller_left {
                target.append(s3c);
            } else {
                subdivide_angle([pa, s1l, s2l, s3c], target, bound, allow_unsharpen, depth);
            }
            if smaller_right {
                target.append(pb);
            } else {
                subdivide_angle([s3c, s2r, s1r, pb], target, bound, allow_unsharpen, depth);
            }
        }
    }
    if depth == 0 {
        target.append(pb);
    }
}
