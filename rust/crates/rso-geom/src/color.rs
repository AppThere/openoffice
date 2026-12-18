//! `BColor` and its colour-model conversions, ported from
//! `main/basegfx/source/color/bcolortools.cxx`.

use std::ops::Mul;

use rso_base::numeric::{equal, equal_zero};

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
    fn mul(self, t: f64) -> Color {
        Color::new(self.r * t, self.g * t, self.b * t)
    }
}

/// The hue, in degrees, shared by the HSL and HSV conversions.
fn hue(r: f64, g: f64, b: f64, max: f64, delta: f64) -> f64 {
    let h = if r == max {
        (g - b) / delta
    } else if g == max {
        2.0 + (b - r) / delta
    } else {
        4.0 + (r - g) / delta
    } * 60.0;
    if h < 0.0 { h + 360.0 } else { h }
}

/// `tools::rgb2hsl`: hue in degrees, saturation and lightness in `0..=1`.
pub fn rgb_to_hsl(c: Color) -> Color {
    let (r, g, b) = (c.r, c.g, c.b);
    let min = r.min(g).min(b);
    let max = r.max(g).max(b);
    let d = max - min;
    let l = (max + min) / 2.0;
    if equal_zero(d) {
        return Color::new(0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    Color::new(hue(r, g, b, max, d), s, l)
}

fn hsl_to_rgb_helper(v1: f64, v2: f64, hue: f64) -> f64 {
    let mut hue = hue % 360.0;
    if hue < 0.0 {
        hue += 360.0;
    }
    if hue < 60.0 {
        v1 + (v2 - v1) * hue / 60.0
    } else if hue < 180.0 {
        v2
    } else if hue < 240.0 {
        v1 + (v2 - v1) * (240.0 - hue) / 60.0
    } else {
        v1
    }
}

/// `tools::hsl2rgb`.
pub fn hsl_to_rgb(c: Color) -> Color {
    let (h, s, l) = (c.r, c.g, c.b);
    if equal_zero(s) {
        return Color::new(l, l, l);
    }
    let v1 = if l <= 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let v2 = 2.0 * l - v1;
    Color::new(
        hsl_to_rgb_helper(v2, v1, h + 120.0),
        hsl_to_rgb_helper(v2, v1, h),
        hsl_to_rgb_helper(v2, v1, h - 120.0),
    )
}

/// `tools::rgb2hsv`: hue in degrees, saturation and value in `0..=1`.
pub fn rgb_to_hsv(c: Color) -> Color {
    let (r, g, b) = (c.r, c.g, c.b);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let v = max;
    let s = if equal_zero(v) { 0.0 } else { delta / v };
    let h = if equal_zero(s) {
        0.0
    } else {
        hue(r, g, b, max, delta)
    };
    Color::new(h, s, v)
}

/// `tools::hsv2rgb`.
pub fn hsv_to_rgb(c: Color) -> Color {
    let (mut h, s, v) = (c.r, c.g, c.b);
    if equal_zero(s) {
        return Color::new(v, v, v);
    }
    if equal(h, 360.0) {
        h = 0.0;
    }
    h /= 60.0;
    // C++ casts to sal_Int32, truncating toward zero.
    let sector = h as i32;
    let f = h - f64::from(sector);
    let p = v * (1.0 - s);
    let q = v * (1.0 - s * f);
    let t = v * (1.0 - s * (1.0 - f));
    match sector {
        0 => Color::new(v, t, p),
        1 => Color::new(q, v, p),
        2 => Color::new(p, v, t),
        3 => Color::new(p, q, v),
        4 => Color::new(t, p, v),
        5 => Color::new(v, p, q),
        _ => Color::default(),
    }
}

/// `tools::rgb2ciexyz` (SMPTE RP 177-1993 coefficients, as AOO).
pub fn rgb_to_ciexyz(c: Color) -> Color {
    let (r, g, b) = (c.r, c.g, c.b);
    Color::new(
        0.412453 * r + 0.35758 * g + 0.180423 * b,
        0.212671 * r + 0.71516 * g + 0.072169 * b,
        0.019334 * r + 0.119193 * g + 0.950227 * b,
    )
}

/// `tools::ciexyz2rgb`.
pub fn ciexyz_to_rgb(c: Color) -> Color {
    let (x, y, z) = (c.r, c.g, c.b);
    Color::new(
        3.240479 * x - 1.53715 * y - 0.498535 * z,
        -0.969256 * x + 1.875991 * y + 0.041556 * z,
        0.055648 * x - 0.204043 * y + 1.057311 * z,
    )
}
