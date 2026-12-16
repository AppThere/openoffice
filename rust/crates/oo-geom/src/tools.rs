//! Polygon helpers from `main/basegfx/source/polygon/b2dpolygontools.cxx`.

use crate::Polygon;
use kurbo::Rect;

/// `tools::createPolygonFromRect`: a closed four-point polygon, clockwise in screen coordinates.
pub fn polygon_from_rect(rect: Rect) -> Polygon {
    todo!("port createPolygonFromRect")
}

/// `tools::isRectangle`: closed, straight edges only, axis-parallel, at most four turns in one
/// direction.
pub fn is_rectangle(poly: &Polygon) -> bool {
    todo!("port isRectangle")
}
