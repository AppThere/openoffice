//! `B2DPolyRange`, ported from `main/basegfx/source/range/b2dpolyrange.cxx`.
//!
//! The rectangles' union comes from the sweep in `range_clipper`.

use crate::tools::Orientation;
use kurbo::Rect;

/// A list of rectangles, each with an orientation that says whether it adds or cuts out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PolyRange {
    elements: Vec<(Rect, Orientation)>,
}

impl PolyRange {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> usize {
        self.elements.len()
    }

    /// `getElement`: the rectangle and its orientation.
    pub fn element(&self, index: usize) -> (Rect, Orientation) {
        self.elements[index]
    }

    pub fn append_element(&mut self, rect: Rect, orientation: Orientation) {
        self.elements.push((rect.abs(), orientation));
    }

    /// `appendPolyRange`: every element of `other`, after this one's.
    pub fn append_poly_range(&mut self, other: &PolyRange) {
        self.elements.extend_from_slice(&other.elements);
    }

    pub fn clear(&mut self) {
        self.elements.clear();
    }

    /// `solveCrossovers`: the outline of the rectangles' union, as polygons.
    pub fn solve_crossovers(&self) -> crate::PolyPolygon {
        crate::range_clipper::solve_crossovers(&self.elements)
    }

    /// `getBounds`: the rectangle around every element.
    pub fn bounds(&self) -> Option<Rect> {
        self.elements.iter().map(|&(r, _)| r).reduce(|a, b| a.union(b))
    }
}
