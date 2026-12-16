//! `B2DHomMatrix`: a 3x3 homogeneous matrix, ported from
//! `main/basegfx/source/matrix/b2dhommatrix.cxx` and `main/basegfx/source/inc/hommatrixtemplate.hxx`.

use kurbo::{Affine, Vec2};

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
        panic!("not yet ported: B2DHomMatrix::identity")
    }
    pub fn get(&self, row: usize, col: usize) -> f64 {
        todo!("port B2DHomMatrix::get")
    }
    pub fn set(&mut self, row: usize, col: usize, value: f64) {
        todo!("port B2DHomMatrix::set")
    }
    pub fn is_identity(&self) -> bool {
        todo!("port B2DHomMatrix::isIdentity")
    }
    /// The last row is `0 0 1`, so the matrix is affine.
    pub fn is_last_line_default(&self) -> bool {
        todo!("port isLastLineDefault")
    }
    /// `operator*=(const B2DHomMatrix&)`: `self = rhs * self`.
    pub fn multiply(&mut self, rhs: &HomMatrix) {
        todo!("port operator*=")
    }
    pub fn scale(&mut self, x: f64, y: f64) {
        todo!("port B2DHomMatrix::scale")
    }
    pub fn translate(&mut self, x: f64, y: f64) {
        todo!("port B2DHomMatrix::translate")
    }
    pub fn shear_x(&mut self, sx: f64) {
        todo!("port B2DHomMatrix::shearX")
    }
    pub fn shear_y(&mut self, sy: f64) {
        todo!("port B2DHomMatrix::shearY")
    }
    /// Radians.
    pub fn rotate(&mut self, radians: f64) {
        todo!("port B2DHomMatrix::rotate")
    }
    /// `B2DHomMatrix::decompose`. `None` where AOO returns `false`: a perspective matrix, or one
    /// whose axes are zero-length or parallel.
    pub fn decompose(&self) -> Option<Decomposition> {
        todo!("port B2DHomMatrix::decompose")
    }
    /// The same matrix as a kurbo [`Affine`], if it has no perspective part.
    pub fn to_affine(&self) -> Option<Affine> {
        todo!("convert to kurbo::Affine")
    }
}

/// `operator==`: element-wise `fTools::equal`, over the last row only when either matrix uses it.
impl PartialEq for HomMatrix {
    fn eq(&self, other: &Self) -> bool {
        todo!("port isEqual")
    }
}

/// `basegfx::tools::createSinCosOrthogonal`: exact values for multiples of a right angle.
pub fn sin_cos_orthogonal(radians: f64) -> (f64, f64) {
    todo!("port createSinCosOrthogonal")
}
