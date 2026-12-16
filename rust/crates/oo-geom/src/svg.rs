//! SVG path data (`svg:d`), ported from `main/basegfx/source/polygon/b2dsvgpolypolygon.cxx`.

use crate::PolyPolygon;

/// Why path data could not be read.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum SvgDError {
    #[error("expected a number at byte {0}")]
    Number(usize),
}

/// `tools::importFromSvgD`.
pub fn import_svg_d(_d: &str, _relative_next_point_compatible: bool) -> Result<PolyPolygon, SvgDError> {
    todo!("port importFromSvgD")
}

/// `tools::exportToSvgD`.
pub fn export_svg_d(
    _poly: &PolyPolygon,
    _use_relative_coordinates: bool,
    _detect_quadratic_beziers: bool,
    _relative_next_point_compatible: bool,
) -> String {
    todo!("port exportToSvgD")
}
