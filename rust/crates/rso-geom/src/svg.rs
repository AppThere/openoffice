//! SVG path data (`svg:d`), ported from `main/basegfx/source/polygon/b2dsvgpolypolygon.cxx`.
//!
//! Import reads every command but arcs, which AOO turns into ellipse segments; those come with the
//! ellipse helpers they need, and until then a path with an arc is refused rather than misread.
//! Export writes numbers in Rust's shortest form, which matches AOO's for every value its tests
//! use; AOO's `rtl::math` switches to exponents for very large or very small values and Rust does
//! not.

use crate::{Continuity, PolyPolygon, Polygon};
use kurbo::Point;
use rso_base::numeric::equal;

/// `B2DTuple::equal`: both coordinates within `fTools::equal`.
fn same(a: Point, b: Point) -> bool {
    equal(a.x, b.x) && equal(a.y, b.y)
}

/// Why path data could not be read.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum SvgDError {
    #[error("expected a number at byte {0}")]
    Number(usize),
    #[error("the arc command at byte {0} is not ported yet")]
    Arc(usize),
}

/// A cursor over the path text, following AOO's `lcl_*` helpers in `stringconversiontools.cxx`.
struct Cursor<'a> {
    text: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    /// The byte at `pos`, or NUL past the end as `OUString::operator[]` gives.
    fn at(&self, pos: usize) -> u8 {
        self.text.get(pos).copied().unwrap_or(0)
    }

    fn more(&self) -> bool {
        self.pos < self.text.len()
    }

    fn skip_spaces(&mut self) {
        while self.more() && self.at(self.pos) == b' ' {
            self.pos += 1;
        }
    }

    fn skip_spaces_and_commas(&mut self) {
        while self.more() && matches!(self.at(self.pos), b' ' | b',') {
            self.pos += 1;
        }
    }

    /// `lcl_isOnNumberChar` with sign and dot allowed.
    fn on_number(&self) -> bool {
        self.more() && matches!(self.at(self.pos), b'0'..=b'9' | b'+' | b'-' | b'.')
    }

    /// `lcl_importDoubleAndSpaces`.
    fn number(&mut self) -> Result<f64, SvgDError> {
        let begin = self.pos;
        let digits = |c: &mut Self| {
            while c.at(c.pos).is_ascii_digit() {
                c.pos += 1;
            }
        };
        if matches!(self.at(self.pos), b'+' | b'-') {
            self.pos += 1;
        }
        digits(self);
        if self.at(self.pos) == b'.' {
            self.pos += 1;
        }
        digits(self);
        if matches!(self.at(self.pos), b'e' | b'E') {
            self.pos += 1;
            if matches!(self.at(self.pos), b'+' | b'-') {
                self.pos += 1;
            }
            digits(self);
        }
        let value = std::str::from_utf8(&self.text[begin..self.pos])
            .ok()
            .and_then(|s| s.parse::<f64>().ok())
            .ok_or(SvgDError::Number(begin))?;
        self.skip_spaces_and_commas();
        Ok(value)
    }

    fn pair(&mut self) -> Result<Point, SvgDError> {
        Ok(Point::new(self.number()?, self.number()?))
    }
}

/// The previous control point of the last point mirrored through it, or `last` itself when there
/// is none (SVG's rule for `S` and `T`).
fn mirrored_control(poly: &Polygon, last: Point) -> Point {
    let index = poly.count() - 1;
    if poly.are_control_points_used() && poly.is_prev_control_point_used(index) {
        let point = poly.point(index);
        let control = poly.prev_control_point(index);
        Point::new(2.0 * point.x - control.x, 2.0 * point.y - control.y)
    } else {
        last
    }
}

/// `tools::importFromSvgD`. With `relative_next_point_compatible` a subpath after `z` continues
/// from the last point written, as old OOo did, rather than from the closed subpath's start.
pub fn import_svg_d(d: &str, relative_next_point_compatible: bool) -> Result<PolyPolygon, SvgDError> {
    let mut result = PolyPolygon::new();
    let mut c = Cursor {
        text: d.as_bytes(),
        pos: 0,
    };
    let mut last = Point::ZERO;
    let mut current = Polygon::new();
    c.skip_spaces();

    while c.more() {
        let command = c.at(c.pos);
        let relative = command.is_ascii_lowercase();
        if result.count() > 0 && current.count() == 0 && !matches!(command, b'm' | b'M') {
            // A new subpath without a moveto starts at the current point (SVG 1.1, 8.3.3).
            current.append(last);
        }
        let offset = |p: Point, last: Point| if relative { p + last.to_vec2() } else { p };
        match command {
            b'z' | b'Z' => {
                c.pos += 1;
                c.skip_spaces();
                if current.count() > 0 {
                    if !relative_next_point_compatible {
                        // "The next subpath starts at the same initial point as the current one."
                        last = current.point(0);
                    }
                    current.set_closed(true);
                    result.append(std::mem::take(&mut current));
                }
            }
            b'm' | b'M' | b'l' | b'L' => {
                if matches!(command, b'm' | b'M') && current.count() > 0 {
                    result.append(std::mem::take(&mut current));
                }
                c.pos += 1;
                c.skip_spaces();
                while c.on_number() {
                    last = offset(c.pair()?, last);
                    current.append(last);
                }
            }
            b'h' | b'H' => {
                c.pos += 1;
                while c.on_number() {
                    let x = c.number()?;
                    last.x = if relative { x + last.x } else { x };
                    current.append(last);
                }
            }
            b'v' | b'V' => {
                c.pos += 1;
                while c.on_number() {
                    let y = c.number()?;
                    last.y = if relative { y + last.y } else { y };
                    current.append(last);
                }
            }
            b's' | b'S' => {
                c.pos += 1;
                while c.on_number() {
                    let control_b = offset(c.pair()?, last);
                    let end = offset(c.pair()?, last);
                    if current.count() == 0 {
                        current.append(last);
                    }
                    let control_a = mirrored_control(&current, last);
                    current.append_bezier_segment(control_a, control_b, end);
                    last = end;
                }
            }
            b'c' | b'C' => {
                c.pos += 1;
                while c.on_number() {
                    let control_a = offset(c.pair()?, last);
                    let control_b = offset(c.pair()?, last);
                    let end = offset(c.pair()?, last);
                    if current.count() == 0 {
                        current.append(last);
                    }
                    current.append_bezier_segment(control_a, control_b, end);
                    last = end;
                }
            }
            b'q' | b'Q' => {
                // #100617# quadratic curves become cubic ones.
                c.pos += 1;
                while c.on_number() {
                    let quad = offset(c.pair()?, last);
                    let end = offset(c.pair()?, last);
                    let control_a = Point::new((quad.x * 2.0 + last.x) / 3.0, (quad.y * 2.0 + last.y) / 3.0);
                    let control_b = Point::new((quad.x * 2.0 + end.x) / 3.0, (quad.y * 2.0 + end.y) / 3.0);
                    if current.count() == 0 {
                        current.append(last);
                    }
                    current.append_bezier_segment(control_a, control_b, end);
                    last = end;
                }
            }
            b't' | b'T' => {
                c.pos += 1;
                while c.on_number() {
                    let end = offset(c.pair()?, last);
                    if current.count() == 0 {
                        current.append(last);
                    }
                    let prev_point = current.point(current.count() - 1);
                    let control_a = mirrored_control(&current, last);
                    if !same(control_a, prev_point) {
                        // The mirrored control point implies this segment's quadratic control.
                        let quad = Point::new(
                            (3.0 * control_a.x - prev_point.x) / 2.0,
                            (3.0 * control_a.y - prev_point.y) / 2.0,
                        );
                        let control_b =
                            Point::new((quad.x * 2.0 + end.x) / 3.0, (quad.y * 2.0 + end.y) / 3.0);
                        current.append_bezier_segment(control_a, control_b, end);
                    } else {
                        // No previous control point: SVG says a straight line.
                        current.append(end);
                    }
                    last = end;
                }
            }
            b'a' | b'A' => return Err(SvgDError::Arc(c.pos)),
            _ => c.pos += 1, // AOO skips what it does not know
        }
    }
    if current.count() > 0 {
        result.append(current);
    }
    Ok(result)
}

/// The command letter: lower case for relative coordinates.
fn command(upper: u8, relative: bool) -> u8 {
    if relative {
        upper.to_ascii_lowercase()
    } else {
        upper
    }
}

/// `lcl_putNumberChar`: `OUStringBuffer::append(double)`. Negative zero prints as `0`.
fn put_number(out: &mut String, value: f64) {
    use std::fmt::Write;
    let value = if value == 0.0 { 0.0 } else { value };
    let _ = write!(out, "{value}");
}

/// `lcl_putNumberCharWithSpace`: a space only where the previous number would run into this one.
fn put_number_with_space(out: &mut String, value: f64, old: f64, relative: bool) {
    let value = if relative { value - old } else { value };
    if matches!(out.as_bytes().last(), Some(b'0'..=b'9' | b'.')) && value >= 0.0 {
        out.push(' ');
    }
    put_number(out, value);
}

/// Writes the command letter unless it repeats the last one.
fn put_command(out: &mut String, last: &mut u8, command: u8) {
    if *last != command {
        out.push(char::from(command));
        *last = command;
    }
}

/// `tools::exportToSvgD`.
pub fn export_svg_d(
    poly: &PolyPolygon,
    use_relative_coordinates: bool,
    detect_quadratic_beziers: bool,
    relative_next_point_compatible: bool,
) -> String {
    let rel = use_relative_coordinates;
    let mut out = String::new();
    let mut position = Point::ZERO; // SVG's initial current point
    let put = |out: &mut String, p: Point, position: Point| {
        put_number_with_space(out, p.x, position.x, rel);
        put_number_with_space(out, p.y, position.y, rel);
    };

    for polygon in poly.iter() {
        let n = polygon.count();
        if n == 0 {
            continue;
        }
        let uses_controls = polygon.are_control_points_used();
        let edges = if polygon.is_closed() { n } else { n - 1 };
        let mut edge_start = polygon.point(0);
        let first_relative = rel && !relative_next_point_compatible;

        out.push(char::from(command(b'M', first_relative)));
        put_number_with_space(&mut out, edge_start.x, position.x, first_relative);
        put_number_with_space(&mut out, edge_start.y, position.y, first_relative);
        let mut last_command = command(b'L', first_relative);
        position = edge_start;

        for index in 0..edges {
            let next = (index + 1) % n;
            let edge_end = polygon.point(next);
            let is_bezier = uses_controls
                && (polygon.is_next_control_point_used(index) || polygon.is_prev_control_point_used(next));
            if is_bezier {
                let control_start = polygon.next_control_point(index);
                let control_end = polygon.prev_control_point(next);
                let symmetric = index != 0 && polygon.continuity_in_point(index) == Continuity::C2;
                let mut quadratic = None;
                if detect_quadratic_beziers {
                    let left = Point::new(
                        (3.0 * control_start.x - edge_start.x) / 2.0,
                        (3.0 * control_start.y - edge_start.y) / 2.0,
                    );
                    let right = Point::new(
                        (3.0 * control_end.x - edge_end.x) / 2.0,
                        (3.0 * control_end.y - edge_end.y) / 2.0,
                    );
                    if same(left, right) {
                        quadratic = Some(left);
                    }
                }
                match (quadratic, symmetric) {
                    (Some(_), true) => {
                        put_command(&mut out, &mut last_command, command(b'T', rel));
                        put(&mut out, edge_end, position);
                    }
                    (Some(left), false) => {
                        put_command(&mut out, &mut last_command, command(b'Q', rel));
                        put(&mut out, left, position);
                        put(&mut out, edge_end, position);
                    }
                    (None, true) => {
                        put_command(&mut out, &mut last_command, command(b'S', rel));
                        put(&mut out, control_end, position);
                        put(&mut out, edge_end, position);
                    }
                    (None, false) => {
                        put_command(&mut out, &mut last_command, command(b'C', rel));
                        put(&mut out, control_start, position);
                        put(&mut out, control_end, position);
                        put(&mut out, edge_end, position);
                    }
                }
                position = edge_end;
            } else if next != 0 {
                // A straight closing edge is implied by 'z'.
                let same_x = edge_start.x == edge_end.x;
                let same_y = edge_start.y == edge_end.y;
                if same_x && same_y {
                    // A duplicate point needs nothing.
                } else if same_x {
                    put_command(&mut out, &mut last_command, command(b'V', rel));
                    put_number_with_space(&mut out, edge_end.y, position.y, rel);
                    position = edge_end;
                } else if same_y {
                    put_command(&mut out, &mut last_command, command(b'H', rel));
                    put_number_with_space(&mut out, edge_end.x, position.x, rel);
                    position = edge_end;
                } else {
                    put_command(&mut out, &mut last_command, command(b'L', rel));
                    put(&mut out, edge_end, position);
                    position = edge_end;
                }
            }
            edge_start = edge_end;
        }
        if polygon.is_closed() {
            out.push(char::from(command(b'Z', rel)));
        }
        if !relative_next_point_compatible {
            position = polygon.point(0);
        }
    }
    out
}
