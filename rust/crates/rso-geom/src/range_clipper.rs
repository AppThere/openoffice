//! `b2drangeclipper`, ported from `main/basegfx/source/range/b2drangeclipper.cxx`.
//!
//! The outline of a union of axis-parallel rectangles, found with a sweep line that moves
//! along x. A rectangle's left and right sides are the sweep's events; its top and bottom
//! sides become active edges while the sweep is between them. Where the sweep meets an active
//! edge, the polygon the sweep is building gets a corner.
//!
//! AOO names rectangles and edges by pointer; here a rectangle is its index in the input, an
//! active edge its index in an arena that never shrinks (AOO's edges live in a `std::list`,
//! whose nodes keep their address), and the list itself is a vector of arena indices.

use crate::tools::Orientation;
use crate::{PolyPolygon, Polygon};
use kurbo::{Point, Rect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EdgeDirection {
    ProceedLeft,
    ProceedRight,
}

/// `ActiveEdge`: a rectangle's top or bottom side while the sweep is between its left and
/// right sides.
#[derive(Clone, Copy, Debug)]
struct ActiveEdge {
    invariant_coord: f64,
    rect: usize,
    /// The polygon this edge feeds, or -1.
    polygon: isize,
    direction: EdgeDirection,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum EventType {
    StartingEdge,
    FinishingEdge,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SweepDirection {
    ProceedUp,
    ProceedDown,
}

/// `SweepLineEvent`: a rectangle's left or right side.
#[derive(Clone, Copy, Debug)]
struct SweepLineEvent {
    pos: f64,
    rect: usize,
    edge_type: EventType,
    direction: SweepDirection,
}

/// `ImplPolygon`: a polygon being built.
#[derive(Clone, Debug, Default)]
struct ImplPolygon {
    /// The active edge at the front of the point list, or none.
    leading_right_edge: Option<usize>,
    idx: isize,
    points: Vec<Point>,
}

impl ImplPolygon {
    /// Appends unless the point equals the last one exactly.
    fn append(&mut self, p: Point) {
        if self.points.last() != Some(&p) {
            self.points.push(p);
        }
    }
}

/// `o3tl::vector_pool`: slots that freed polygons leave behind, reused newest first.
#[derive(Default)]
struct PolygonPool {
    slots: Vec<(ImplPolygon, isize)>,
    first_free: isize,
}

impl PolygonPool {
    fn new() -> Self {
        Self {
            slots: Vec::new(),
            first_free: -1,
        }
    }

    fn alloc(&mut self) -> isize {
        if self.first_free != -1 {
            let idx = self.first_free;
            let slot = &mut self.slots[idx as usize];
            self.first_free = slot.1;
            *slot = (ImplPolygon::default(), -1);
            idx
        } else {
            self.slots.push((ImplPolygon::default(), -1));
            self.slots.len() as isize - 1
        }
    }

    fn free(&mut self, idx: isize) {
        self.slots[idx as usize].1 = self.first_free;
        self.first_free = idx;
    }

    fn get(&mut self, idx: isize) -> &mut ImplPolygon {
        &mut self.slots[idx as usize].0
    }
}

/// The sweep's state: rectangles, active edges, polygons and the result.
struct Sweep<'a> {
    rects: &'a [Rect],
    edges: Vec<ActiveEdge>,
    /// The active edge list, top to bottom, as indices into `edges`.
    active: Vec<usize>,
    pool: PolygonPool,
    result: PolyPolygon,
}

impl Sweep<'_> {
    /// `ImplPolygon::finish`: the polygon goes to the result.
    fn finish(&mut self, poly: isize) {
        let p = self.pool.get(poly);
        p.leading_right_edge = None;
        let mut out = Polygon::new();
        for &point in &p.points {
            out.append(point);
        }
        out.set_closed(true);
        self.result.append(out);
    }

    /// `ImplPolygon::intersect`: polygon `poly` meets active edge `edge` at event `event`.
    /// Returns the polygon to go on with.
    fn intersect(&mut self, poly: isize, event: &SweepLineEvent, edge: usize, is_finishing: bool) -> isize {
        let point = Point::new(event.pos, self.edges[edge].invariant_coord);
        self.pool.get(poly).append(point);
        let entering = event.edge_type == EventType::StartingEdge;
        if is_finishing {
            if entering {
                // handleFinalOwnRightEdge
                let idx = self.pool.get(poly).idx;
                self.edges[edge].polygon = idx;
                self.pool.get(poly).leading_right_edge = Some(edge);
            } else {
                self.handle_final_own_left_edge(poly, edge);
            }
            -1
        } else if event.rect == self.edges[edge].rect {
            // handleInitialOwnEdge only checks assertions.
            self.pool.get(poly).idx
        } else if self.edges[edge].direction == EdgeDirection::ProceedLeft {
            self.handle_complex_left_edge(poly, edge, point)
        } else {
            self.handle_complex_right_edge(poly, edge, point)
        }
    }

    /// Moves the points of polygon `from` to the end of polygon `to`'s.
    fn take_points(&mut self, to: isize, from: isize) {
        let moved = self.pool.get(from).points.clone();
        self.pool.get(to).points.extend(moved);
    }

    fn handle_final_own_left_edge(&mut self, poly: isize, edge: usize) {
        let idx = self.pool.get(poly).idx;
        let target = self.edges[edge].polygon;
        if target == idx {
            self.finish(poly);
        } else {
            self.take_points(poly, target);
            let far = self.pool.get(target).leading_right_edge;
            self.pool.get(poly).leading_right_edge = far;
            if let Some(far) = far {
                self.edges[far].polygon = idx;
            }
            self.pool.free(target);
        }
    }

    fn handle_complex_left_edge(&mut self, poly: isize, edge: usize, point: Point) -> isize {
        let idx = self.pool.get(poly).idx;
        let target = self.edges[edge].polygon;
        if target == idx {
            self.finish(poly);
            let new_idx = self.pool.alloc();
            let new_poly = self.pool.get(new_idx);
            new_poly.idx = new_idx;
            new_poly.append(point);
            self.edges[edge].polygon = new_idx;
            new_idx
        } else {
            self.take_points(poly, target);
            let tmp = self.pool.get(target);
            tmp.points.clear();
            tmp.append(point);
            let far = tmp.leading_right_edge.take();
            self.edges[edge].polygon = target;
            self.pool.get(poly).leading_right_edge = far;
            if let Some(far) = far {
                self.edges[far].polygon = idx;
            }
            target
        }
    }

    fn handle_complex_right_edge(&mut self, poly: isize, edge: usize, point: Point) -> isize {
        let idx = self.pool.get(poly).idx;
        let target = self.edges[edge].polygon;
        let tmp = self.pool.get(target);
        tmp.append(point);
        tmp.leading_right_edge = None;
        self.edges[edge].polygon = idx;
        self.pool.get(poly).leading_right_edge = Some(edge);
        target
    }

    /// `createActiveEdgesFromStartEvent`: the rectangle's top and bottom sides, put into the
    /// active edge list so it stays sorted.
    fn create_active_edges(&mut self, event: &SweepLineEvent) {
        let rect = self.rects[event.rect];
        let goes_down = event.direction == SweepDirection::ProceedDown;
        let poly = self.pool.alloc();
        self.pool.get(poly).idx = poly;
        let upper = self.edges.len();
        self.edges.push(ActiveEdge {
            invariant_coord: rect.y0,
            rect: event.rect,
            polygon: if goes_down { poly } else { -1 },
            direction: if goes_down {
                EdgeDirection::ProceedLeft
            } else {
                EdgeDirection::ProceedRight
            },
        });
        let lower = self.edges.len();
        self.edges.push(ActiveEdge {
            invariant_coord: rect.y1,
            rect: event.rect,
            polygon: if goes_down { -1 } else { poly },
            direction: if goes_down {
                EdgeDirection::ProceedRight
            } else {
                EdgeDirection::ProceedLeft
            },
        });
        let mut new_edges = vec![upper, lower];
        let (min_y, max_y) = (rect.y0, rect.y1);
        let mut i = 0;
        while i < self.active.len() {
            let curr_y = self.edges[self.active[i]].invariant_coord;
            if curr_y >= min_y && new_edges.len() == 2 {
                self.active.insert(i, new_edges.remove(0));
                i += 1;
            }
            if curr_y > max_y {
                self.active.insert(i, new_edges.remove(0));
                return;
            }
            i += 1;
        }
        self.active.extend(new_edges);
    }

    /// `processActiveEdges`: walks the active edges from the event's own rectangle's first
    /// edge to its second, top down or bottom up, intersecting each.
    fn process_active_edges(&mut self, event: &SweepLineEvent, top_down: bool, erase: bool) {
        let len = self.active.len();
        let found = if top_down {
            (0..len).find(|&i| self.edges[self.active[i]].rect == event.rect)
        } else {
            (0..len)
                .rev()
                .find(|&i| self.edges[self.active[i]].rect == event.rect)
        };
        let Some(mut pos) = found else {
            return;
        };
        let mut count = 0;
        let mut curr_poly: isize = -1;
        loop {
            let edge = self.active[pos];
            if curr_poly == -1 {
                curr_poly = self.edges[edge].polygon;
            }
            let exit = count > 0 && self.edges[edge].rect == event.rect;
            curr_poly = self.intersect(curr_poly, event, edge, exit);
            let removed = erase && (exit || count == 0);
            if removed {
                self.active.remove(pos);
            }
            if exit {
                return;
            }
            // Step to the next element in the walking direction.
            if top_down {
                if !removed {
                    pos += 1;
                }
                if pos >= self.active.len() {
                    return;
                }
            } else {
                if pos == 0 {
                    return;
                }
                pos -= 1;
            }
            count += 1;
        }
    }

    fn handle_event(&mut self, event: &SweepLineEvent) {
        let top_down = event.direction == SweepDirection::ProceedDown;
        if event.edge_type == EventType::StartingEdge {
            self.create_active_edges(event);
            self.process_active_edges(event, top_down, false);
        } else {
            self.process_active_edges(event, top_down, true);
        }
    }
}

/// `tools::solveCrossovers` for rectangles: the outline of their union, as polygons. Each
/// rectangle's orientation says which way the sweep walks its edges.
pub(crate) fn solve_crossovers(ranges: &[(Rect, Orientation)]) -> PolyPolygon {
    let rects: Vec<Rect> = ranges.iter().map(|&(r, _)| r).collect();
    // setupSweepLineEventListFromRanges: starts in order, finishes in reverse order, then a
    // stable sort by position.
    let mut events = Vec::with_capacity(2 * ranges.len());
    for (i, &(rect, orientation)) in ranges.iter().enumerate() {
        events.push(SweepLineEvent {
            pos: rect.x0,
            rect: i,
            edge_type: EventType::StartingEdge,
            direction: if orientation == Orientation::Positive {
                SweepDirection::ProceedUp
            } else {
                SweepDirection::ProceedDown
            },
        });
    }
    for (i, &(rect, orientation)) in ranges.iter().enumerate().rev() {
        events.push(SweepLineEvent {
            pos: rect.x1,
            rect: i,
            edge_type: EventType::FinishingEdge,
            direction: if orientation == Orientation::Positive {
                SweepDirection::ProceedDown
            } else {
                SweepDirection::ProceedUp
            },
        });
    }
    crate::cut_and_touch::sort_by_less(&mut events, |a, b| a.pos < b.pos);
    let mut sweep = Sweep {
        rects: &rects,
        edges: Vec::new(),
        active: Vec::new(),
        pool: PolygonPool::new(),
        result: PolyPolygon::new(),
    };
    for event in &events {
        sweep.handle_event(event);
    }
    sweep.result
}
