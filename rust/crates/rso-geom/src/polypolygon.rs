//! `B2DPolyPolygon`, ported from `main/basegfx/source/polygon/b2dpolypolygon.cxx`.

use crate::Polygon;
use crate::range::Range2D;

/// A list of polygons drawn as one shape, such as a letter with holes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PolyPolygon {
    polygons: Vec<Polygon>,
}

impl PolyPolygon {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn count(&self) -> usize {
        self.polygons.len()
    }

    pub fn polygon(&self, index: usize) -> &Polygon {
        &self.polygons[index]
    }

    pub fn append(&mut self, polygon: Polygon) {
        self.polygons.push(polygon);
    }

    pub fn clear(&mut self) {
        self.polygons.clear();
    }

    /// `setB2DPolygon`.
    pub fn set_polygon(&mut self, index: usize, polygon: Polygon) {
        self.polygons[index] = polygon;
    }

    /// `append` of a whole poly-polygon.
    pub fn append_all(&mut self, other: &PolyPolygon) {
        self.polygons.extend(other.polygons.iter().cloned());
    }

    /// `flip`: every polygon reversed.
    pub fn flip(&mut self) {
        for polygon in &mut self.polygons {
            polygon.flip();
        }
    }

    /// `removeDoublePoints`, for every polygon.
    pub fn remove_double_points(&mut self) {
        for polygon in &mut self.polygons {
            polygon.remove_double_points();
        }
    }

    /// Whether any polygon has curves.
    pub fn are_control_points_used(&self) -> bool {
        self.polygons.iter().any(Polygon::are_control_points_used)
    }

    /// `getB2DRange`: the box around every polygon.
    pub(crate) fn range(&self) -> Range2D {
        let mut range = Range2D::EMPTY;
        for polygon in &self.polygons {
            range.expand_range(&polygon.range());
        }
        range
    }

    /// `getB2DRange`; `None` with no points.
    pub fn bounds(&self) -> Option<kurbo::Rect> {
        self.range().to_rect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Polygon> {
        self.polygons.iter()
    }
}

impl From<Polygon> for PolyPolygon {
    fn from(polygon: Polygon) -> Self {
        Self {
            polygons: vec![polygon],
        }
    }
}
