//! Sampled railroad polyline and coupler-sphere walking for static trains.

use igix_mission::{ObjectPosition, SplineObjRecord, SplineObjWaypointRecord};

use super::super::raw_position;
use super::super::spline_math::{
    RawVector, SplineFrame, add, from_position, length, scale, subtract,
};
use super::sampling::{append_segment, linear_fraction, sphere_crossing_fraction, waypoint_frame};

/// Raw project units in one metre.
pub(super) const RAW_UNITS_PER_METRE: f64 = 4096.0;

/// Distance below which two consecutive polyline samples are merged.
pub(super) const MIN_POLYLINE_PIECE: f64 = 1.0e-9;

/// Radius-distance tolerance for coupler sphere crossings.
const COUPLER_TOLERANCE: f64 = 1.0e-7;

/// One sampled railroad polyline with cached arc-length intervals.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct RailPath {
    /// Raw-space polyline vertices in waypoint order.
    points: Vec<RawVector>,

    /// Cumulative raw arc length at each polyline vertex.
    cumulative: Vec<f64>,

    /// Total raw polyline length from the first to the last vertex.
    total: f64,

    /// First polyline vertex used for degenerate zero-distance placement.
    start: RawVector,
}

/// One resolved point on a railroad polyline.
#[derive(Debug, Clone, Copy)]
struct Coupler {
    /// Index of the straight polyline piece holding the point.
    piece: usize,

    /// Fraction along the piece in `0..=1`.
    fraction: f64,

    /// Raw-space point on the piece.
    point: RawVector,
}

/// Normalized piece index and fraction along a rail polyline.
#[derive(Debug, Clone, Copy)]
struct PieceCursor {
    /// Index of the straight polyline piece.
    piece: usize,

    /// Fraction along the piece in `0..=1`.
    fraction: f64,
}

impl RailPath {
    /// Builds the sampled polyline for one spline and its ordered waypoints.
    pub(super) fn build(
        spline: &SplineObjRecord,
        waypoints: &[&SplineObjWaypointRecord],
    ) -> Option<Self> {
        if waypoints.len() < 2 {
            return None;
        }

        let frames: Vec<SplineFrame> = waypoints
            .iter()
            .enumerate()
            .map(|(index, waypoint)| waypoint_frame(spline, waypoints, index, waypoint))
            .collect();
        let mut points = vec![point(waypoints[0].position)];
        let mut cumulative = vec![0.0];

        for index in 0..waypoints.len() - 1 {
            append_segment(
                &mut points,
                &mut cumulative,
                spline,
                waypoints[index],
                waypoints[index + 1],
                frames[index],
                frames[index + 1],
            );
        }

        if points.len() < 2 {
            return None;
        }

        let total = cumulative.last().copied().unwrap_or(0.0);

        Some(Self {
            start: points[0],
            points,
            cumulative,
            total,
        })
    }

    /// Wraps one railroad scalar into the polyline's `[0, total)` span.
    fn wrap(&self, distance: f64) -> f64 {
        if self.total <= 0.0 {
            return 0.0;
        }

        let mut wrapped = distance % self.total;

        if wrapped < 0.0 {
            wrapped += self.total;
        }

        if wrapped >= self.total {
            wrapped -= self.total;
        }

        wrapped
    }

    /// Returns the polyline piece count between consecutive vertices.
    fn piece_count(&self) -> usize {
        self.points.len().saturating_sub(1)
    }

    /// Returns one piece's raw length.
    fn piece_length(&self, piece: usize) -> f64 {
        self.cumulative[piece + 1] - self.cumulative[piece]
    }

    /// Samples one point on a piece at a fractional parameter.
    fn piece_point(&self, piece: usize, fraction: f64) -> RawVector {
        let start = self.points[piece];
        let delta = subtract(self.points[piece + 1], start);

        add(start, scale(delta, fraction.clamp(0.0, 1.0)))
    }

    /// Resolves the first coupler at a wrapped arc distance along the polyline.
    fn first_coupler(&self, distance: f64) -> Coupler {
        let last_piece = self.piece_count().saturating_sub(1);
        let mut piece = 0;

        while piece < last_piece && self.cumulative[piece + 1] < distance {
            piece += 1;
        }

        let piece_length = self.piece_length(piece);
        let fraction = if piece_length > MIN_POLYLINE_PIECE {
            ((distance - self.cumulative[piece]) / piece_length).clamp(0.0, 1.0)
        } else {
            0.0
        };

        self.coupler_at(piece, fraction)
    }

    /// Walks every car's couplers from the lead's scalar railroad position.
    pub(super) fn walk_couplers(
        &self,
        track_position: f32,
        steps: &[f64],
    ) -> Option<Vec<RawVector>> {
        let wrapped = self.wrap(f64::from(track_position));

        if self.total <= 0.0 || wrapped == 0.0 {
            return Some(vec![self.start; steps.len() + 1]);
        }

        if wrapped <= 0.0 {
            return None;
        }

        let mut cursor = self.first_coupler(wrapped);
        let mut points = Vec::with_capacity(steps.len() + 1);

        points.push(cursor.point);

        for &step in steps {
            cursor = self.walk_step(cursor, step);
            points.push(cursor.point);
        }

        Some(points)
    }

    /// Advances one coupler by its signed coupling length along the polyline.
    fn walk_step(&self, cursor: Coupler, step: f64) -> Coupler {
        if step == 0.0 {
            return cursor;
        }

        let forward = step > 0.0;
        let distance = step.abs();
        let pieces = self.piece_count();

        if pieces == 0 {
            return self.start_coupler();
        }

        let mut piece = cursor.piece;
        let mut fraction = cursor.fraction;
        let from = cursor.point;

        loop {
            let next = self.step_cursor(piece, fraction, forward, pieces);

            let Some(next) = next else {
                return self.edge_coupler(forward);
            };

            piece = next.piece;
            fraction = next.fraction;

            let (edge, minimum, maximum) = if forward {
                (self.points[piece + 1], fraction, 1.0)
            } else {
                (self.points[piece], 0.0, fraction)
            };
            let edge_distance = length(subtract(edge, from));

            if edge_distance + COUPLER_TOLERANCE >= distance {
                let crossing =
                    self.crossing_fraction(from, piece, distance, minimum, maximum, forward);

                return self.coupler_at(piece, crossing);
            }

            let Some(next) = self.after_piece(piece, forward, pieces) else {
                return self.edge_coupler(forward);
            };

            piece = next.piece;
            fraction = next.fraction;
        }
    }

    /// Normalizes one cursor to a non-boundary, non-empty piece.
    fn step_cursor(
        &self,
        mut piece: usize,
        mut fraction: f64,
        forward: bool,
        pieces: usize,
    ) -> Option<PieceCursor> {
        loop {
            if forward && fraction >= 1.0 {
                if piece + 1 >= pieces {
                    return None;
                }

                piece += 1;
                fraction = 0.0;
            } else if !forward && fraction <= 0.0 {
                if piece == 0 {
                    return None;
                }

                piece -= 1;
                fraction = 1.0;
            }

            if self.piece_length(piece) > MIN_POLYLINE_PIECE {
                return Some(PieceCursor { piece, fraction });
            }

            let next = self.after_piece(piece, forward, pieces)?;

            piece = next.piece;
            fraction = next.fraction;
        }
    }

    /// Returns the adjacent piece in the walking direction.
    fn after_piece(&self, piece: usize, forward: bool, pieces: usize) -> Option<PieceCursor> {
        if forward {
            (piece + 1 < pieces).then_some(PieceCursor {
                piece: piece + 1,
                fraction: 0.0,
            })
        } else {
            (piece > 0).then_some(PieceCursor {
                piece: piece - 1,
                fraction: 1.0,
            })
        }
    }

    /// Computes the first sphere crossing on one straight piece.
    fn crossing_fraction(
        &self,
        from: RawVector,
        piece: usize,
        distance: f64,
        minimum: f64,
        maximum: f64,
        forward: bool,
    ) -> f64 {
        let start = self.points[piece];
        let delta = subtract(self.points[piece + 1], start);

        sphere_crossing_fraction(from, start, delta, distance, minimum, maximum, forward)
            .unwrap_or_else(|| {
                let edge = if forward {
                    self.points[piece + 1]
                } else {
                    self.points[piece]
                };
                let edge_distance = length(subtract(edge, from));

                linear_fraction(edge_distance, distance, minimum, maximum, forward)
            })
    }

    /// Builds one coupler cursor at a piece parameter.
    fn coupler_at(&self, piece: usize, fraction: f64) -> Coupler {
        Coupler {
            piece,
            fraction,
            point: self.piece_point(piece, fraction),
        }
    }

    /// Returns a cursor at the polyline's first vertex.
    fn start_coupler(&self) -> Coupler {
        Coupler {
            piece: 0,
            fraction: 0.0,
            point: self.start,
        }
    }

    /// Returns a cursor at the polyline's last vertex.
    fn end_coupler(&self) -> Coupler {
        Coupler {
            piece: self.piece_count().saturating_sub(1),
            fraction: 1.0,
            point: *self.points.last().unwrap_or(&self.start),
        }
    }

    /// Returns the clamped start or end cursor for one walking direction.
    fn edge_coupler(&self, forward: bool) -> Coupler {
        if forward {
            self.end_coupler()
        } else {
            self.start_coupler()
        }
    }
}

/// Converts one mission object position into raw f64 coordinates.
fn point(position: ObjectPosition) -> RawVector {
    from_position(raw_position(position))
}
