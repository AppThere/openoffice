//! `B2DPolygon`, ported from `main/basegfx/source/polygon/b2dpolygon.cxx`.
//!
//! Points and vectors are kurbo types. [`Polygon::to_bez_path`] hands the result to kurbo for
//! everything kurbo already does (bounds, flattening, hit testing).

use crate::CubicBezier;
use crate::range::Range2D;
use kurbo::{BezPath, Point, Rect, Vec2};
use rso_base::numeric::{equal, equal_zero};

/// How smoothly a curve passes through a point (`B2VectorContinuity`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continuity {
    None,
    /// Control vectors are parallel and opposite.
    C1,
    /// Control vectors are opposite and the same length.
    C2,
}

/// A polygon whose points may each carry a control vector before and after them, making the
/// edges cubic Bézier curves.
///
/// Two polygons are equal as AOO's `B2DPolygon::operator==` has it: the same closed flag, and
/// points and control vectors equal within `fTools::equal`.
#[derive(Clone, Debug, Default)]
pub struct Polygon {
    points: Vec<Point>,
    /// `(prev, next)` control vectors, relative to the point; one entry per point.
    controls: Vec<(Vec2, Vec2)>,
    closed: bool,
}

/// `B2DTuple::equalZero`: both components within [`rso_base::numeric::SMALL_VALUE`] of zero.
pub(crate) fn vec_is_zero(v: Vec2) -> bool {
    equal_zero(v.x) && equal_zero(v.y)
}

impl PartialEq for Polygon {
    fn eq(&self, other: &Self) -> bool {
        let same = |a: Vec2, b: Vec2| equal(a.x, b.x) && equal(a.y, b.y);
        self.closed == other.closed
            && self.points.len() == other.points.len()
            && self
                .points
                .iter()
                .zip(&other.points)
                .all(|(a, b)| same(a.to_vec2(), b.to_vec2()))
            && self
                .controls
                .iter()
                .zip(&other.controls)
                .all(|(a, b)| same(a.0, b.0) && same(a.1, b.1))
    }
}

impl Polygon {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> usize {
        self.points.len()
    }

    pub fn clear(&mut self) {
        self.points.clear();
        self.controls.clear();
        self.closed = false;
    }

    pub fn append(&mut self, p: Point) {
        self.points.push(p);
        self.controls.push((Vec2::ZERO, Vec2::ZERO));
    }

    pub fn point(&self, index: usize) -> Point {
        self.points[index]
    }

    pub fn is_closed(&self) -> bool {
        self.closed
    }

    pub fn set_closed(&mut self, closed: bool) {
        self.closed = closed;
    }

    /// `appendBezierSegment(next control, prev control, point)`: a curve from the last point to
    /// `p`. If both control points sit on their end points, this is a plain [`Polygon::append`].
    pub fn append_bezier_segment(&mut self, next_control: Point, prev_control: Point, p: Point) {
        let next = self.points.last().map_or(Vec2::ZERO, |&last| next_control - last);
        let prev = prev_control - p;
        if vec_is_zero(next) && vec_is_zero(prev) {
            self.append(p);
            return;
        }
        if let Some(last) = self.controls.last_mut() {
            last.1 = next;
        }
        self.points.push(p);
        self.controls.push((prev, Vec2::ZERO));
    }

    pub fn prev_control_point(&self, index: usize) -> Point {
        if self.are_control_points_used() {
            self.points[index] + self.controls[index].0
        } else {
            self.points[index]
        }
    }

    pub fn next_control_point(&self, index: usize) -> Point {
        if self.are_control_points_used() {
            self.points[index] + self.controls[index].1
        } else {
            self.points[index]
        }
    }

    pub fn set_prev_control_point(&mut self, index: usize, p: Point) {
        self.controls[index].0 = p - self.points[index];
    }

    pub fn set_next_control_point(&mut self, index: usize, p: Point) {
        self.controls[index].1 = p - self.points[index];
    }

    pub fn set_control_points(&mut self, index: usize, prev: Point, next: Point) {
        let point = self.points[index];
        self.controls[index] = (prev - point, next - point);
    }

    pub fn reset_control_points(&mut self) {
        self.controls.fill((Vec2::ZERO, Vec2::ZERO));
    }

    pub fn is_prev_control_point_used(&self, index: usize) -> bool {
        !vec_is_zero(self.controls[index].0)
    }

    pub fn is_next_control_point_used(&self, index: usize) -> bool {
        !vec_is_zero(self.controls[index].1)
    }

    /// Whether any point has a control vector, so some edge is a curve.
    pub fn are_control_points_used(&self) -> bool {
        self.controls
            .iter()
            .any(|&(prev, next)| !vec_is_zero(prev) || !vec_is_zero(next))
    }

    pub fn continuity_in_point(&self, index: usize) -> Continuity {
        let (prev, next) = self.controls[index];
        continuity(prev, next)
    }

    /// `setB2DPoint`.
    pub fn set_point(&mut self, index: usize, p: Point) {
        self.points[index] = p;
    }

    /// `remove(index, 1)`: drops a point and its control vectors.
    pub fn remove(&mut self, index: usize) {
        self.points.remove(index);
        self.controls.remove(index);
    }

    /// `flip`: reverses the direction. A closed polygon keeps its first point first.
    pub fn flip(&mut self) {
        let n = self.points.len();
        if n <= 1 {
            return;
        }
        let from = usize::from(self.closed);
        self.points[from..].reverse();
        self.controls[from..].reverse();
        for (prev, next) in &mut self.controls {
            std::mem::swap(prev, next);
        }
    }

    /// `hasDoublePoints`: two neighbours at exactly the same place with no curve between them.
    pub fn has_double_points(&self) -> bool {
        let n = self.points.len();
        if n <= 1 {
            return false;
        }
        let straight =
            |a: usize, b: usize| vec_is_zero(self.controls[a].1) && vec_is_zero(self.controls[b].0);
        if self.closed && self.points[0] == self.points[n - 1] && straight(n - 1, 0) {
            return true;
        }
        (0..n - 1).any(|a| self.points[a] == self.points[a + 1] && straight(a, a + 1))
    }

    /// `removeDoublePoints`: drops the points [`Polygon::has_double_points`] finds, keeping
    /// the curve into a dropped point on the point that stays.
    pub fn remove_double_points(&mut self) {
        if !self.has_double_points() {
            return;
        }
        if self.closed {
            while self.points.len() > 1 {
                let last = self.points.len() - 1;
                if !(self.points[0] == self.points[last]
                    && vec_is_zero(self.controls[last].1)
                    && vec_is_zero(self.controls[0].0))
                {
                    break;
                }
                if !vec_is_zero(self.controls[last].0) {
                    self.controls[0].0 = self.controls[last].0;
                }
                self.remove(last);
            }
        }
        let mut index = 0;
        while self.points.len() > 1 && index + 2 <= self.points.len() {
            let remove = self.points[index] == self.points[index + 1]
                && vec_is_zero(self.controls[index].1)
                && vec_is_zero(self.controls[index + 1].0);
            if remove {
                if !vec_is_zero(self.controls[index].0) {
                    self.controls[index + 1].0 = self.controls[index].0;
                }
                self.remove(index);
            } else {
                index += 1;
            }
        }
    }

    /// `getBezierSegment`: the edge from `index` to the next point. For the last point of an
    /// open polygon, which starts no edge, a curve collapsed onto that point.
    pub fn bezier_segment(&self, index: usize) -> CubicBezier {
        let n = self.points.len();
        if index + 1 < n || self.closed {
            let next = if index + 1 < n { index + 1 } else { 0 };
            let (start, end) = (self.points[index], self.points[next]);
            if self.are_control_points_used() {
                CubicBezier::new(
                    start,
                    start + self.controls[index].1,
                    end + self.controls[next].0,
                    end,
                )
            } else {
                CubicBezier::new(start, start, end, end)
            }
        } else {
            let p = self.points[index];
            CubicBezier::new(p, p, p, p)
        }
    }

    /// `getB2DRange`: the box around the points and, for curves, their extrema.
    pub(crate) fn range(&self) -> Range2D {
        let mut range = Range2D::EMPTY;
        let n = self.points.len();
        for &p in &self.points {
            range.expand(p);
        }
        if n > 0 && self.are_control_points_used() {
            let edges = if self.closed { n } else { n - 1 };
            for b in 0..edges {
                let next = (b + 1) % n;
                let edge = CubicBezier::new(
                    self.points[b],
                    self.next_control_point(b),
                    self.prev_control_point(next),
                    self.points[next],
                );
                if edge.is_bezier() && !range.is_inside_range(&edge.range()) {
                    for t in edge.all_extremum_positions() {
                        range.expand(edge.interpolate_point(t));
                    }
                }
            }
        }
        range
    }

    /// `getB2DRange`: the bounds, curve extrema included; `None` with no points.
    pub fn bounds(&self) -> Option<Rect> {
        self.range().to_rect()
    }

    /// `getDefaultAdaptiveSubdivision`: curves flattened to nine points per edge.
    pub fn default_adaptive_subdivision(&self) -> Polygon {
        crate::tools::adaptive_subdivide_by_count(self, 9)
    }

    /// The same outline as a kurbo path.
    pub fn to_bez_path(&self) -> BezPath {
        let mut path = BezPath::new();
        let Some(&first) = self.points.first() else {
            return path;
        };
        path.move_to(first);
        let n = self.points.len();
        let edges = if self.closed { n } else { n.saturating_sub(1) };
        for i in 0..edges {
            let j = (i + 1) % n;
            if self.is_next_control_point_used(i) || self.is_prev_control_point_used(j) {
                path.curve_to(
                    self.points[i] + self.controls[i].1,
                    self.points[j] + self.controls[j].0,
                    self.points[j],
                );
            } else if j != 0 {
                path.line_to(self.points[j]);
            }
        }
        if self.closed {
            path.close_path();
        }
        path
    }
}

/// `basegfx::getContinuity`.
pub fn continuity(back: Vec2, forward: Vec2) -> Continuity {
    if vec_is_zero(back) || vec_is_zero(forward) {
        return Continuity::None;
    }
    if equal(back.x, -forward.x) && equal(back.y, -forward.y) {
        return Continuity::C2;
    }
    let parallel = equal(back.x * forward.y, back.y * forward.x);
    if parallel && back.dot(forward) < 0.0 {
        Continuity::C1
    } else {
        Continuity::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // New: the kurbo conversion has no AOO counterpart.
    #[test]
    fn converts_to_a_kurbo_path() {
        let mut poly = Polygon::new();
        poly.append(Point::new(0.0, 0.0));
        poly.append_bezier_segment(Point::new(1.0, 0.0), Point::new(2.0, 1.0), Point::new(2.0, 2.0));
        poly.append(Point::new(0.0, 2.0));
        poly.set_closed(true);
        let svg = poly.to_bez_path().to_svg();
        assert_eq!(svg, "M0,0 C1,0 2,1 2,2 L0,2 Z");
    }
}
