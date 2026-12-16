//! Polygon helpers from `main/basegfx/source/polygon/b2dpolygontools.cxx`.

use crate::Polygon;
use kurbo::{Point, Rect};

/// `tools::createPolygonFromRect`: a closed four-point polygon, clockwise in screen coordinates.
pub fn polygon_from_rect(rect: Rect) -> Polygon {
    // B2DRange keeps min and max apart, as kurbo's `abs` does.
    let r = rect.abs();
    let mut poly = Polygon::new();
    poly.append(Point::new(r.x0, r.y0));
    poly.append(Point::new(r.x1, r.y0));
    poly.append(Point::new(r.x1, r.y1));
    poly.append(Point::new(r.x0, r.y1));
    poly.set_closed(true);
    poly
}

/// The sign of a coordinate difference: -1, 0 or 1 (`lcl_sgn`).
fn sign(n: f64) -> i32 {
    if n == 0.0 {
        0
    } else if n.is_sign_negative() {
        -1
    } else {
        1
    }
}

/// `tools::isRectangle`: closed, straight edges only, axis-parallel, at most four turns in one
/// direction.
pub fn is_rectangle(poly: &Polygon) -> bool {
    if !poly.is_closed() || poly.count() < 4 || poly.are_control_points_used() {
        return false;
    }
    let mut turns = 0;
    let (mut vertical, mut horizontal) = (0, 0);
    let mut null_vertex = true;
    let mut clockwise = None;
    let n = poly.count();
    for i in 0..n {
        let (p0, p1) = (poly.point(i), poly.point((i + 1) % n));
        let curr_vertical = sign(p1.y - p0.y);
        let curr_horizontal = sign(p1.x - p0.x);
        if curr_vertical != 0 && curr_horizontal != 0 {
            return false; // oblique edge
        }
        if curr_vertical == 0 && curr_horizontal == 0 {
            continue; // duplicate point
        }
        if !null_vertex {
            let cross = horizontal * curr_vertical - vertical * curr_horizontal;
            if cross == 0 {
                continue; // same direction, or straight back
            }
            match clockwise {
                None => clockwise = Some(cross == 1),
                Some(cw) if cw != (cross == 1) => return false,
                Some(_) => {}
            }
            turns += 1;
            if turns > 4 {
                return false;
            }
        }
        vertical = curr_vertical;
        horizontal = curr_horizontal;
        null_vertex = false;
    }
    true
}

/// `B2VectorOrientation`: which way a polygon turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Positive,
    Negative,
    Neutral,
}

/// `tools::getOrientation`.
pub fn orientation(_poly: &Polygon) -> Orientation {
    todo!("port getOrientation")
}
