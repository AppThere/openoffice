//! `B2DRange`, ported from `main/basegfx/inc/basegfx/range/{b2drange,basicrange}.hxx`.
//!
//! Unlike `kurbo::Rect` this can be empty, and its comparisons are AOO's, which the polygon
//! cutter's results depend on. It stays inside the crate; the public API hands out `Rect`s.

use kurbo::{Point, Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range2D {
    min: Point,
    max: Point,
    empty: bool,
}

impl Default for Range2D {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl Range2D {
    pub(crate) const EMPTY: Range2D = Range2D {
        min: Point::ZERO,
        max: Point::ZERO,
        empty: true,
    };

    /// `B2DRange(a, b)`: the range spanned by two points.
    pub(crate) fn from_points(a: Point, b: Point) -> Self {
        let mut r = Self::EMPTY;
        r.expand(a);
        r.expand(b);
        r
    }

    pub(crate) fn to_rect(self) -> Option<Rect> {
        (!self.empty).then(|| Rect::new(self.min.x, self.min.y, self.max.x, self.max.y))
    }

    pub(crate) fn expand(&mut self, p: Point) {
        if self.empty {
            self.min = p;
            self.max = p;
            self.empty = false;
        } else {
            if p.x < self.min.x {
                self.min.x = p.x;
            }
            if p.x > self.max.x {
                self.max.x = p.x;
            }
            if p.y < self.min.y {
                self.min.y = p.y;
            }
            if p.y > self.max.y {
                self.max.y = p.y;
            }
        }
    }

    pub(crate) fn expand_range(&mut self, other: &Range2D) {
        if !other.empty {
            self.expand(other.min);
            self.expand(other.max);
        }
    }

    pub(crate) fn is_inside(&self, p: Point) -> bool {
        !self.empty && p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    pub(crate) fn is_inside_range(&self, other: &Range2D) -> bool {
        !self.empty
            && !other.empty
            && other.min.x >= self.min.x
            && other.max.x <= self.max.x
            && other.min.y >= self.min.y
            && other.max.y <= self.max.y
    }

    pub(crate) fn overlaps(&self, other: &Range2D) -> bool {
        !self.empty
            && !other.empty
            && !(other.max.x < self.min.x || other.min.x > self.max.x)
            && !(other.max.y < self.min.y || other.min.y > self.max.y)
    }

    /// Overlap with more than a shared border.
    pub(crate) fn overlaps_more(&self, other: &Range2D) -> bool {
        !self.empty
            && !other.empty
            && other.max.x > self.min.x
            && other.min.x < self.max.x
            && other.max.y > self.min.y
            && other.min.y < self.max.y
    }
}
