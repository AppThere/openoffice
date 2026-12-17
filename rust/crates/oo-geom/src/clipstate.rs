//! `B2DClipState`, ported from `main/basegfx/source/tools/b2dclipstate.cxx`.

use crate::PolyPolygon;
use kurbo::Rect;

#[derive(Clone, Debug, Default)]
pub struct ClipState {}

impl ClipState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn make_null(&mut self) {
        todo!("port makeNull")
    }

    pub fn is_cleared(&self) -> bool {
        todo!("port isCleared")
    }

    pub fn union_range(&mut self, _range: Rect) {
        todo!("port unionRange")
    }

    pub fn intersect_range(&mut self, _range: Rect) {
        todo!("port intersectRange")
    }

    pub fn intersect_poly_polygon(&mut self, _poly: &PolyPolygon) {
        todo!("port intersectPolyPolygon")
    }

    pub fn subtract_range(&mut self, _range: Rect) {
        todo!("port subtractRange")
    }

    pub fn xor_range(&mut self, _range: Rect) {
        todo!("port xorRange")
    }

    pub fn clip_poly(&mut self) -> PolyPolygon {
        todo!("port getClipPoly")
    }
}
