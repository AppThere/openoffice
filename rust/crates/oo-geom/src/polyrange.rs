//! `B2DPolyRange`, ported from `main/basegfx/source/range/b2dpolyrange.cxx`.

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
        todo!("port B2DPolyRange::count")
    }

    pub fn element(&self, _index: usize) -> (Rect, Orientation) {
        todo!("port B2DPolyRange::getElement")
    }

    pub fn append_element(&mut self, _rect: Rect, _orientation: Orientation) {
        todo!("port B2DPolyRange::appendElement")
    }
}
