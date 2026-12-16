//! `B2DCubicBezier`, ported from `main/basegfx/source/curve/b2dcubicbezier.cxx`.

use crate::Polygon;
use kurbo::Point;

/// One cubic Bézier segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    pub start: Point,
    pub control_a: Point,
    pub control_b: Point,
    pub end: Point,
}

impl CubicBezier {
    pub fn new(start: Point, control_a: Point, control_b: Point, end: Point) -> Self {
        Self {
            start,
            control_a,
            control_b,
            end,
        }
    }

    pub fn interpolate_point(&self, _t: f64) -> Point {
        todo!("port interpolatePoint")
    }

    pub fn split(&self, _t: f64) -> (CubicBezier, CubicBezier) {
        todo!("port split")
    }

    pub fn minimum_extremum_position(&self) -> Option<f64> {
        todo!("port getMinimumExtremumPosition")
    }

    pub fn adaptive_subdivide_by_distance(&self, _target: &mut Polygon, _bound: f64) {
        todo!("port adaptiveSubdivideByDistance")
    }

    pub fn adaptive_subdivide_by_angle(
        &self,
        _target: &mut Polygon,
        _bound_degrees: f64,
        _allow_unsharpen: bool,
    ) {
        todo!("port adaptiveSubdivideByAngle")
    }
}
