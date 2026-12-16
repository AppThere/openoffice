//! `B2DPolygon`, ported from `main/basegfx/source/polygon/b2dpolygon.cxx`.
//!
//! Points and vectors are kurbo types. [`Polygon::to_bez_path`] hands the result to kurbo for
//! everything kurbo already does (bounds, flattening, hit testing).

use kurbo::{BezPath, Point, Vec2};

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
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Polygon {
    points: Vec<Point>,
    /// `(prev, next)` control vectors, relative to the point; one entry per point.
    controls: Vec<(Vec2, Vec2)>,
    closed: bool,
}

impl Polygon {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn count(&self) -> usize {
        todo!()
    }
    pub fn clear(&mut self) {
        todo!()
    }
    pub fn append(&mut self, p: Point) {
        todo!()
    }
    pub fn point(&self, index: usize) -> Point {
        todo!()
    }
    pub fn is_closed(&self) -> bool {
        todo!()
    }
    pub fn set_closed(&mut self, closed: bool) {
        todo!()
    }
    /// `appendBezierSegment(next control, prev control, point)`.
    pub fn append_bezier_segment(&mut self, next_control: Point, prev_control: Point, p: Point) {
        todo!()
    }
    pub fn prev_control_point(&self, index: usize) -> Point {
        todo!()
    }
    pub fn next_control_point(&self, index: usize) -> Point {
        todo!()
    }
    pub fn set_prev_control_point(&mut self, index: usize, p: Point) {
        todo!()
    }
    pub fn set_next_control_point(&mut self, index: usize, p: Point) {
        todo!()
    }
    pub fn set_control_points(&mut self, index: usize, prev: Point, next: Point) {
        todo!()
    }
    pub fn reset_control_points(&mut self) {
        todo!()
    }
    pub fn is_prev_control_point_used(&self, index: usize) -> bool {
        todo!()
    }
    pub fn is_next_control_point_used(&self, index: usize) -> bool {
        todo!()
    }
    pub fn are_control_points_used(&self) -> bool {
        todo!()
    }
    pub fn continuity_in_point(&self, index: usize) -> Continuity {
        todo!()
    }
    /// The same outline as a kurbo path.
    pub fn to_bez_path(&self) -> BezPath {
        todo!()
    }
}

/// `basegfx::getContinuity`.
pub fn continuity(back: Vec2, forward: Vec2) -> Continuity {
    todo!()
}
