//! `BColor` and its colour-model conversions, ported from
//! `main/basegfx/source/color/bcolortools.cxx`.

use std::ops::Mul;

/// An RGB colour with components in `0.0..=1.0`, or the three components of another colour model
/// (hue in degrees, then saturation and lightness or value). Compared exactly, as AOO's `B3DTuple`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

impl Color {
    pub const fn new(r: f64, g: f64, b: f64) -> Self {
        Self { r, g, b }
    }
}

impl Mul<f64> for Color {
    type Output = Color;
    fn mul(self, rhs: f64) -> Color {
        todo!("port B3DTuple operator*(double)")
    }
}

pub fn rgb_to_hsl(c: Color) -> Color {
    todo!("port rgb2hsl")
}
pub fn hsl_to_rgb(c: Color) -> Color {
    todo!("port hsl2rgb")
}
pub fn rgb_to_hsv(c: Color) -> Color {
    todo!("port rgb2hsv")
}
pub fn hsv_to_rgb(c: Color) -> Color {
    todo!("port hsv2rgb")
}
pub fn rgb_to_ciexyz(c: Color) -> Color {
    todo!("port rgb2ciexyz")
}
pub fn ciexyz_to_rgb(c: Color) -> Color {
    todo!("port ciexyz2rgb")
}
