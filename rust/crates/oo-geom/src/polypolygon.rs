//! `B2DPolyPolygon`, ported from `main/basegfx/source/polygon/b2dpolypolygon.cxx`.

use crate::Polygon;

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
