//! `B2DClipState`, ported from `main/basegfx/source/tools/b2dclipstate.cxx`.
//!
//! A clip region built up from a series of set operations with rectangles and polygons.
//! Operations of the same kind are collected and applied together when the region is asked
//! for, or when an operation of another kind arrives: rectangles go through the box clipper,
//! polygons through the polygon cutter.
//!
//! A cleared state (the default) clips nothing away; a null state clips everything away.

use crate::cutter::{
    prepare_for_polygon_operation, solve_crossovers, solve_polygon_operation_and,
    solve_polygon_operation_diff, solve_polygon_operation_or, solve_polygon_operation_xor,
    strip_dispensable_polygons, strip_neutral_polygons,
};
use crate::tools::{Orientation, correct_orientations, polygon_from_rect};
use crate::{PolyPolygon, PolyRange, Polygon};
use kurbo::Rect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Operation {
    #[default]
    Union,
    Intersect,
    Xor,
    Subtract,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipState {
    pending_polygons: PolyPolygon,
    pending_ranges: PolyRange,
    clip_poly: PolyPolygon,
    pending_op: Operation,
}

/// The rectangle AOO stands in for "everything" when a cleared state is xor-ed or subtracted.
fn everything() -> PolyPolygon {
    PolyPolygon::from(polygon_from_rect(Rect::new(-1e20, -1e20, 1e20, 1e20)))
}

impl ClipState {
    /// A cleared state: nothing is clipped away.
    pub fn new() -> Self {
        Self::default()
    }

    /// A state clipping to the rectangle.
    pub fn from_range(range: Rect) -> Self {
        Self::from_poly_polygon(PolyPolygon::from(polygon_from_rect(range)))
    }

    /// A state clipping to the polygon.
    pub fn from_polygon(poly: Polygon) -> Self {
        Self::from_poly_polygon(PolyPolygon::from(poly))
    }

    /// A state clipping to the poly-polygon.
    pub fn from_poly_polygon(poly: PolyPolygon) -> Self {
        Self {
            clip_poly: poly,
            ..Self::default()
        }
    }

    /// `isCleared`: whether nothing is clipped away.
    pub fn is_cleared(&self) -> bool {
        self.clip_poly.count() == 0 && self.pending_polygons.count() == 0 && self.pending_ranges.count() == 0
    }

    /// `makeClear`: clip nothing away.
    pub fn make_clear(&mut self) {
        *self = Self::default();
    }

    fn is_null_clip_poly(&self) -> bool {
        self.clip_poly.count() == 1 && self.clip_poly.polygon(0).count() == 0
    }

    /// `isNull`: whether everything is clipped away.
    pub fn is_null(&self) -> bool {
        self.pending_polygons.count() == 0 && self.pending_ranges.count() == 0 && self.is_null_clip_poly()
    }

    /// `makeNull`: clip everything away.
    pub fn make_null(&mut self) {
        *self = Self::default();
        self.clip_poly.append(Polygon::new());
    }

    fn add_range(&mut self, range: Rect, op: Operation) {
        self.commit_pending_polygons();
        if self.pending_op != op {
            self.commit_pending_ranges();
        }
        self.pending_op = op;
        self.pending_ranges.append_element(range, Orientation::Positive);
    }

    fn add_poly_polygon(&mut self, poly: &PolyPolygon, op: Operation) {
        self.commit_pending_ranges();
        if self.pending_op != op {
            self.commit_pending_polygons();
        }
        self.pending_op = op;
        self.pending_polygons.append_all(poly);
    }

    fn add_polygon(&mut self, poly: &Polygon, op: Operation) {
        self.add_poly_polygon(&PolyPolygon::from(poly.clone()), op);
    }

    /// `addClipState`. As in AOO, merging another state's pending rectangles keeps this
    /// state's pending operation, and otherwise this state's pending polygons are replaced.
    fn add_clip_state(&mut self, other: &ClipState, op: Operation) {
        if other.pending_op == self.pending_op
            && other.clip_poly.count() == 0
            && other.pending_polygons.count() == 0
        {
            self.pending_ranges.append_poly_range(&other.pending_ranges);
        } else {
            self.commit_pending_ranges();
            self.commit_pending_polygons();
            let mut other = other.clone();
            other.commit_pending_ranges();
            other.commit_pending_polygons();
            self.pending_polygons = other.clip_poly;
            self.pending_op = op;
        }
    }

    pub fn union_range(&mut self, range: Rect) {
        if !self.is_cleared() {
            self.add_range(range, Operation::Union);
        }
    }

    pub fn union_polygon(&mut self, poly: &Polygon) {
        if !self.is_cleared() {
            self.add_polygon(poly, Operation::Union);
        }
    }

    pub fn union_poly_polygon(&mut self, poly: &PolyPolygon) {
        if !self.is_cleared() {
            self.add_poly_polygon(poly, Operation::Union);
        }
    }

    pub fn union_clip_state(&mut self, other: &ClipState) {
        if !self.is_cleared() {
            self.add_clip_state(other, Operation::Union);
        }
    }

    pub fn intersect_range(&mut self, range: Rect) {
        if !self.is_null() {
            self.add_range(range, Operation::Intersect);
        }
    }

    pub fn intersect_polygon(&mut self, poly: &Polygon) {
        if !self.is_null() {
            self.add_polygon(poly, Operation::Intersect);
        }
    }

    pub fn intersect_poly_polygon(&mut self, poly: &PolyPolygon) {
        if !self.is_null() {
            self.add_poly_polygon(poly, Operation::Intersect);
        }
    }

    pub fn intersect_clip_state(&mut self, other: &ClipState) {
        if !self.is_null() {
            self.add_clip_state(other, Operation::Intersect);
        }
    }

    pub fn subtract_range(&mut self, range: Rect) {
        if !self.is_null() {
            self.add_range(range, Operation::Subtract);
        }
    }

    pub fn subtract_polygon(&mut self, poly: &Polygon) {
        if !self.is_null() {
            self.add_polygon(poly, Operation::Subtract);
        }
    }

    pub fn subtract_poly_polygon(&mut self, poly: &PolyPolygon) {
        if !self.is_null() {
            self.add_poly_polygon(poly, Operation::Subtract);
        }
    }

    pub fn subtract_clip_state(&mut self, other: &ClipState) {
        if !self.is_null() {
            self.add_clip_state(other, Operation::Subtract);
        }
    }

    pub fn xor_range(&mut self, range: Rect) {
        self.add_range(range, Operation::Xor);
    }

    pub fn xor_polygon(&mut self, poly: &Polygon) {
        self.add_polygon(poly, Operation::Xor);
    }

    pub fn xor_poly_polygon(&mut self, poly: &PolyPolygon) {
        self.add_poly_polygon(poly, Operation::Xor);
    }

    pub fn xor_clip_state(&mut self, other: &ClipState) {
        self.add_clip_state(other, Operation::Xor);
    }

    /// `getClipPoly`: the clip region, with every pending operation applied.
    pub fn clip_poly(&mut self) -> PolyPolygon {
        self.commit_pending_ranges();
        self.commit_pending_polygons();
        self.clip_poly.clone()
    }

    /// Applies the pending operation with `pending` to the clip region.
    fn apply(&mut self, pending: PolyPolygon) {
        let is_empty = self.is_null_clip_poly();
        let is_cleared = self.clip_poly.count() == 0;
        self.clip_poly = match self.pending_op {
            Operation::Union if is_empty => pending,
            Operation::Union => solve_polygon_operation_or(&self.clip_poly, &pending),
            Operation::Intersect if is_cleared => pending,
            Operation::Intersect => solve_polygon_operation_and(&self.clip_poly, &pending),
            Operation::Xor if is_empty => pending,
            Operation::Xor if is_cleared => solve_polygon_operation_xor(&everything(), &pending),
            Operation::Xor => solve_polygon_operation_xor(&self.clip_poly, &pending),
            Operation::Subtract if is_cleared => solve_polygon_operation_diff(&everything(), &pending),
            Operation::Subtract => solve_polygon_operation_diff(&self.clip_poly, &pending),
        };
        self.pending_op = Operation::Union;
    }

    /// `commitPendingPolygons`.
    fn commit_pending_polygons(&mut self) {
        if self.pending_polygons.count() == 0 {
            return;
        }
        let mut pending = prepare_for_polygon_operation(&std::mem::take(&mut self.pending_polygons));
        if self.pending_op == Operation::Subtract {
            pending = solve_crossovers(&pending);
            pending = strip_neutral_polygons(&pending);
            pending = strip_dispensable_polygons(&pending, false);
        }
        self.apply(pending);
    }

    /// `commitPendingRanges`.
    fn commit_pending_ranges(&mut self) {
        if self.pending_ranges.count() == 0 {
            return;
        }
        let ranges = std::mem::take(&mut self.pending_ranges);
        let collected = strip_neutral_polygons(&ranges.solve_crossovers());
        let collected = match self.pending_op {
            Operation::Union | Operation::Subtract => strip_dispensable_polygons(&collected, false),
            Operation::Intersect if ranges.count() > 1 => strip_dispensable_polygons(&collected, true),
            Operation::Intersect => collected,
            Operation::Xor => correct_orientations(&collected),
        };
        self.apply(collected);
    }
}
