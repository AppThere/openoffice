//! 2D geometry for the suite, ported from `main/basegfx`.
//!
//! Points, vectors and rectangles are [`kurbo`]'s types, reused rather than ported. What is ported
//! is what kurbo does not have or does differently: AOO's 3x3 homogeneous matrix (kurbo's
//! [`kurbo::Affine`] has no perspective row), polygons that keep a control vector on each side of
//! every point, colour model conversions and gradient key stops. Each keeps AOO's numeric rules
//! (see [`rso_base::numeric`]) so documents lay out the same way.

pub mod bezier;
pub mod clipstate;
pub mod color;
pub mod cut_and_touch;
pub mod cutter;
pub mod keystops;
pub mod matrix;
pub mod polygon;
pub mod polypolygon;
pub mod polyrange;
mod range;
mod range_clipper;
pub mod svg;
pub mod tools;

pub use bezier::CubicBezier;
pub use color::Color;
pub use keystops::KeyStopLerp;
pub use kurbo::{Point, Rect, Vec2};
pub use matrix::{Decomposition, HomMatrix};
pub use polygon::{Continuity, Polygon};
pub use polypolygon::PolyPolygon;
pub use polyrange::PolyRange;
pub use tools::Orientation;
