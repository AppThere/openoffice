//! `B2DHomMatrix`: a 3x3 homogeneous matrix, ported from
//! `main/basegfx/source/matrix/b2dhommatrix.cxx` and `main/basegfx/source/inc/hommatrixtemplate.hxx`.

use std::f64::consts::{FRAC_PI_2, TAU};

use kurbo::{Affine, Vec2};
use rso_base::numeric::{equal, equal_zero};

/// A 3x3 homogeneous matrix. Starts as the identity.
///
/// Every operation that combines matrices multiplies the new matrix **on the left**, as AOO's
/// `doMulMatrix` does: `m.scale(..)` makes `m = S * m`.
#[derive(Clone, Copy, Debug)]
pub struct HomMatrix {
    m: [[f64; 3]; 3],
}

/// The result of [`HomMatrix::decompose`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Decomposition {
    pub scale: Vec2,
    pub translate: Vec2,
    /// Radians.
    pub rotate: f64,
    pub shear_x: f64,
}

impl Default for HomMatrix {
    fn default() -> Self {
        Self::identity()
    }
}

impl HomMatrix {
    pub const fn identity() -> Self {
        Self {
            m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        }
    }

    pub fn get(&self, row: usize, col: usize) -> f64 {
        self.m[row][col]
    }

    pub fn set(&mut self, row: usize, col: usize, value: f64) {
        self.m[row][col] = value;
    }

    pub fn is_identity(&self) -> bool {
        *self == Self::identity()
    }

    /// The last row is `0 0 1`, so the matrix is affine.
    pub fn is_last_line_default(&self) -> bool {
        // `ImplHomMatrixTemplate::isLastLineDefault` compares with `fTools::equal`.
        equal(0.0, self.m[2][0]) && equal(0.0, self.m[2][1]) && equal(1.0, self.m[2][2])
    }

    /// `operator*=(const B2DHomMatrix&)`: `self = rhs * self`.
    pub fn multiply(&mut self, rhs: &HomMatrix) {
        if !rhs.is_identity() {
            self.multiply_raw(*rhs);
        }
    }

    /// `doMulMatrix`, which `scale`, `translate` and the rest call without `operator*=`'s identity
    /// short cut. Sums in the C++ order so results match to the last bit.
    fn multiply_raw(&mut self, rhs: HomMatrix) {
        let copy = self.m;
        self.m = std::array::from_fn(|a| {
            std::array::from_fn(|b| (0..3).fold(0.0, |sum, c| sum + copy[c][b] * rhs.m[a][c]))
        });
    }

    pub fn scale(&mut self, x: f64, y: f64) {
        if !equal(1.0, x) || !equal(1.0, y) {
            let mut s = Self::identity();
            s.m[0][0] = x;
            s.m[1][1] = y;
            self.multiply_raw(s);
        }
    }

    pub fn translate(&mut self, x: f64, y: f64) {
        if !equal_zero(x) || !equal_zero(y) {
            let mut t = Self::identity();
            t.m[0][2] = x;
            t.m[1][2] = y;
            self.multiply_raw(t);
        }
    }

    pub fn shear_x(&mut self, sx: f64) {
        if !equal_zero(sx) {
            let mut s = Self::identity();
            s.m[0][1] = sx;
            self.multiply_raw(s);
        }
    }

    pub fn shear_y(&mut self, sy: f64) {
        if !equal_zero(sy) {
            let mut s = Self::identity();
            s.m[1][0] = sy;
            self.multiply_raw(s);
        }
    }

    /// Radians.
    pub fn rotate(&mut self, radians: f64) {
        if !equal_zero(radians) {
            let (sin, cos) = sin_cos_orthogonal(radians);
            let mut r = Self::identity();
            r.m[0][0] = cos;
            r.m[1][1] = cos;
            r.m[1][0] = sin;
            r.m[0][1] = -sin;
            self.multiply_raw(r);
        }
    }

    /// `B2DHomMatrix::decompose`. `None` where AOO returns `false`: a perspective matrix, or one
    /// whose axes are zero-length or parallel.
    pub fn decompose(&self) -> Option<Decomposition> {
        if !self.is_last_line_default() {
            return None;
        }
        let mut d = Decomposition {
            translate: Vec2::new(self.get(0, 2), self.get(1, 2)),
            ..Decomposition::default()
        };

        if equal_zero(self.get(0, 1)) && equal_zero(self.get(1, 0)) {
            d.scale = Vec2::new(self.get(0, 0), self.get(1, 1));
            return Some(d);
        }

        let mut unit_x = Vec2::new(self.get(0, 0), self.get(1, 0));
        let mut unit_y = Vec2::new(self.get(0, 1), self.get(1, 1));
        let scalar_xy = unit_x.dot(unit_y);

        if equal_zero(scalar_xy) {
            d.scale = Vec2::new(length(unit_x), length(unit_y));
            if equal_zero(d.scale.x) || equal_zero(d.scale.y) {
                // AOO still fills in what it can, then reports failure.
                return None;
            }
            d.rotate = unit_x.y.atan2(unit_x.x);
            if unit_x.cross(unit_y) < 0.0 {
                d.scale.y = -d.scale.y;
            }
            return Some(d);
        }

        let mut cross_xy = unit_x.cross(unit_y);
        d.rotate = unit_x.y.atan2(unit_x.x);
        d.scale.x = length(unit_x);
        if equal_zero(cross_xy) {
            return None;
        }
        d.shear_x = scalar_xy / cross_xy;
        if !equal_zero(d.rotate) {
            unit_x = Vec2::new(d.scale.x, 0.0);
            let neg = -d.rotate;
            let (sin, cos) = (neg.sin(), neg.cos());
            unit_y = Vec2::new(unit_y.x * cos - unit_y.y * sin, unit_y.x * sin + unit_y.y * cos);
        }
        unit_y.x -= unit_y.y * d.shear_x;
        cross_xy = unit_x.cross(unit_y);
        d.scale.y = length(unit_y);
        if cross_xy < 0.0 {
            d.scale.y = -d.scale.y;
        }
        Some(d)
    }

    /// The same matrix as a kurbo [`Affine`], if it has no perspective part.
    pub fn to_affine(&self) -> Option<Affine> {
        self.is_last_line_default().then(|| {
            let m = &self.m;
            Affine::new([m[0][0], m[1][0], m[0][1], m[1][1], m[0][2], m[1][2]])
        })
    }
}

/// `B2DVector::getLength`, which avoids `hypot` when one component is zero.
fn length(v: Vec2) -> f64 {
    if equal_zero(v.x) {
        v.y.abs()
    } else if equal_zero(v.y) {
        v.x.abs()
    } else {
        v.x.hypot(v.y)
    }
}

/// `operator==`: element-wise `fTools::equal`, over the last row only when either matrix uses it.
impl PartialEq for HomMatrix {
    fn eq(&self, other: &Self) -> bool {
        let rows = if self.is_last_line_default() && other.is_last_line_default() {
            2
        } else {
            3
        };
        (0..rows).all(|r| (0..3).all(|c| equal(self.m[r][c], other.m[r][c])))
    }
}

/// `basegfx::tools::createSinCosOrthogonal`: exact values for multiples of a right angle.
pub fn sin_cos_orthogonal(radians: f64) -> (f64, f64) {
    if equal_zero(radians % FRAC_PI_2) {
        let quadrant = (4 + fround(4.0 / TAU * (radians % TAU))).rem_euclid(4);
        match quadrant {
            0 => (0.0, 1.0),
            1 => (1.0, 0.0),
            2 => (0.0, -1.0),
            _ => (-1.0, 0.0),
        }
    } else {
        radians.sin_cos()
    }
}

/// `basegfx::fround`: round half away from zero, as an `i32`.
fn fround(v: f64) -> i32 {
    if v > 0.0 {
        (v + 0.5) as i32
    } else {
        -((-v + 0.5) as i32)
    }
}
