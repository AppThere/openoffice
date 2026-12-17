//! Polygon helpers from `main/basegfx/source/polygon/b2dpolygontools.cxx`.

use crate::{CubicBezier, Polygon};
use kurbo::{Point, Rect};
use oo_base::numeric::equal_zero;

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

/// `tools::getSignedArea`, doubled as AOO leaves it: positive when the polygon turns towards
/// positive orientation. Curves are flattened first, as AOO's default adaptive subdivision does
/// (without its straightening of trivial curves, which cannot change the sign).
pub fn signed_area(poly: &Polygon) -> f64 {
    let points: Vec<Point> = if poly.are_control_points_used() {
        let n = poly.count();
        let edges = if poly.is_closed() { n } else { n.saturating_sub(1) };
        let mut flat = Polygon::new();
        if n > 0 {
            flat.append(poly.point(0));
        }
        for i in 0..edges {
            let j = (i + 1) % n;
            CubicBezier::new(
                poly.point(i),
                poly.next_control_point(i),
                poly.prev_control_point(j),
                poly.point(j),
            )
            .adaptive_subdivide_by_angle(&mut flat, ANGLE_BOUND_START_VALUE, true);
        }
        (0..flat.count()).map(|i| flat.point(i)).collect()
    } else {
        (0..poly.count()).map(|i| poly.point(i)).collect()
    };
    let n = points.len();
    if n <= 2 {
        return 0.0;
    }
    let mut area = 0.0;
    for i in 0..n {
        let prev = points[if i == 0 { n - 1 } else { i - 1 }];
        let curr = points[i];
        area += prev.x * curr.y;
        area -= prev.y * curr.x;
    }
    // Precision is near quadratic, so test the square too.
    if equal_zero(area) || equal_zero(area * area) {
        0.0
    } else {
        area
    }
}

/// `tools::getOrientation`.
pub fn orientation(poly: &Polygon) -> Orientation {
    if poly.count() <= 2 && !poly.are_control_points_used() {
        return Orientation::Neutral;
    }
    let area = signed_area(poly);
    if area > 0.0 {
        Orientation::Positive
    } else if area < 0.0 {
        Orientation::Negative
    } else {
        Orientation::Neutral
    }
}

/// `ANGLE_BOUND_START_VALUE`: the default angle, in degrees, for flattening curves.
const ANGLE_BOUND_START_VALUE: f64 = 2.25;

/// `tools::removeNeutralPoints`.
pub fn remove_neutral_points(_poly: &Polygon) -> Polygon {
    todo!("port removeNeutralPoints")
}
