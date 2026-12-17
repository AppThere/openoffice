//! `b2dpolypolygoncutter`, ported from `main/basegfx/source/polygon/b2dpolypolygoncutter.cxx`.

use crate::{PolyPolygon, Polygon};

pub fn solve_crossovers(_candidate: &PolyPolygon) -> PolyPolygon {
    todo!("port solveCrossovers")
}

pub fn strip_neutral_polygons(_candidate: &PolyPolygon) -> PolyPolygon {
    todo!("port stripNeutralPolygons")
}

pub fn prepare_polygon_for_polygon_operation(_candidate: &Polygon) -> PolyPolygon {
    todo!("port prepareForPolygonOperation")
}

pub fn solve_polygon_operation_or(_a: &PolyPolygon, _b: &PolyPolygon) -> PolyPolygon {
    todo!("port solvePolygonOperationOr")
}

pub fn solve_polygon_operation_xor(_a: &PolyPolygon, _b: &PolyPolygon) -> PolyPolygon {
    todo!("port solvePolygonOperationXor")
}

pub fn solve_polygon_operation_and(_a: &PolyPolygon, _b: &PolyPolygon) -> PolyPolygon {
    todo!("port solvePolygonOperationAnd")
}

pub fn solve_polygon_operation_diff(_a: &PolyPolygon, _b: &PolyPolygon) -> PolyPolygon {
    todo!("port solvePolygonOperationDiff")
}
