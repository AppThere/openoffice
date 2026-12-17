//! `B2DPolyRange`, ported from `main/basegfx/source/range/b2dpolyrange.cxx`.
//!
//! So far only the list itself; the set operations AOO builds on it come with the clipper tests.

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

    pub fn clear(&mut self) {
        self.elements.clear();
    }

    /// `solveCrossovers`: the outline of the rectangles' union, as polygons.
    pub fn solve_crossovers(&self) -> crate::PolyPolygon {
        todo!("port the range clipper")
    }

    /// `getBounds`: the rectangle around every element.
    pub fn bounds(&self) -> Option<Rect> {
        self.elements.iter().map(|&(r, _)| r).reduce(|a, b| a.union(b))
    }
}
