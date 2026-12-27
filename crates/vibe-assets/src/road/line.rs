//! The centre line of a road: a smooth curve through points, measured by its length
//! (REQ-ASSET-037).

use glam::DVec3;

use super::RoadError;

/// The pieces of the table of lengths between two points of the line.
const PIECES: usize = 8;
/// Where the speed along a piece is read to sum its length, as parts of the piece from its
/// middle, and the weight of each (the rule of Gauss and Legendre with five places: exact
/// to sixteen digits for a piece of a curve as tame as this one).
const PLACES: [(f64, f64); 5] = [
    (0.0, 0.568_888_888_888_888_9),
    (-0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (0.538_469_310_105_683_1, 0.478_628_670_499_366_5),
    (-0.906_179_845_938_664, 0.236_926_885_056_189_1),
    (0.906_179_845_938_664, 0.236_926_885_056_189_1),
];
/// The rounds in which a place on the line is made exact. Each doubles the digits.
const ROUNDS: usize = 4;

/// The centre line of a road.
///
/// It goes through its points as a uniform Catmull-Rom curve (Catmull and Rom 1974, "A
/// class of local interpolating splines", in Computer Aided Geometric Design), so its
/// direction never jumps. A station is the length along the line from its first point, in
/// 3D. That length has no formula: it is summed once into a table, and read from there.
///
/// A closed line comes back to its first point, and its stations go around: the station of
/// its length is station zero again.
#[derive(Debug, Clone, PartialEq)]
pub struct CentreLine {
    /// The points. A closed line does not repeat its first point at its end.
    points: Vec<DVec3>,
    /// Whether the line comes back to its first point.
    closed: bool,
    /// The station at which each piece of the table begins, and the length at its end.
    marks: Vec<f64>,
}

impl CentreLine {
    /// The line through the points, in their order. A closed line may give its first
    /// point again as its last one.
    ///
    /// # Errors
    ///
    /// [`RoadError`] for fewer than two points, or three for a closed line, for a point
    /// that is not a number, and for two points in a row at one place.
    pub fn through(points: &[DVec3], closed: bool) -> Result<Self, RoadError> {
        let mut points = points.to_vec();
        if closed && points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        let least = if closed { 3 } else { 2 };
        if points.len() < least {
            return Err(RoadError::TooFewPoints(points.len()));
        }
        if let Some(index) = points.iter().position(|point| !point.is_finite()) {
            return Err(RoadError::NotANumber(index));
        }
        let mut line = Self {
            points,
            closed,
            marks: Vec::new(),
        };
        if let Some(index) = line.first_repeated() {
            return Err(RoadError::RepeatedPoint(index));
        }
        line.measure();
        Ok(line)
    }

    /// The same line, made larger or smaller about its first point so that it has this
    /// length. A designer gives a few points and the length that the road shall have.
    #[must_use]
    pub fn scaled_to(mut self, length: f64) -> Self {
        let factor = length / self.length();
        let first = self.points[0];
        for point in &mut self.points {
            *point = first + (*point - first) * factor;
        }
        self.measure();
        self
    }

    /// The length of the line, in metres.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.marks[self.marks.len() - 1]
    }

    /// Whether the line comes back to its first point.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The station of a point that the line was made through, by its number.
    #[must_use]
    pub fn station_of_point(&self, index: usize) -> f64 {
        self.marks[(index * PIECES).min(self.marks.len() - 1)]
    }

    /// Where the line is at a station, and which way it goes there, as a vector of length
    /// one. A closed line takes any station around; an open one stays at its ends.
    #[must_use]
    pub fn at(&self, station: f64) -> (DVec3, DVec3) {
        let along = self.along(station);
        let forward = self.speed(along);
        (self.place(along), forward / forward.length())
    }

    /// The station of the place on the line that is nearest to a point.
    ///
    /// With `near`, only the line within `reach` metres of that station is looked at: the
    /// answer for a vehicle that was there a step ago costs the same on a long road as on
    /// a short one, and a road that passes over itself gives the right deck.
    #[must_use]
    pub fn nearest(&self, point: DVec3, near: Option<(f64, f64)>) -> f64 {
        let last = self.marks.len() - 1;
        let (from, to) = match near {
            Some((station, reach)) if reach * 2.0 < self.length() => {
                let from = self.piece_at(self.wrapped(station - reach));
                let to = self.piece_at(self.wrapped(station + reach)) + 1;
                (from, if to <= from { to + last } else { to })
            }
            _ => (0, last),
        };
        let mut best = (f64::MAX, 0.0);
        for mark in from..=to {
            // A closed line goes on over its end; an open one was cut at it above.
            let along = (mark % last) as f64 / PIECES as f64;
            let along = if mark == last { self.span() } else { along };
            let away = self.place(along).distance_squared(point);
            if away < best.0 {
                best = (away, along);
            }
        }
        self.station_along(self.nearer(point, best.1))
    }

    /// How many curves between two points the line has.
    fn span(&self) -> f64 {
        (self.marks.len() - 1) as f64 / PIECES as f64
    }

    /// The four points that shape the curve after the point `index`.
    fn around(&self, index: usize) -> [DVec3; 4] {
        let count = self.points.len();
        let point = |offset: usize| {
            if self.closed {
                return self.points[(index + count + offset - 1) % count];
            }
            // An open line goes on past each end as it came: the point before the first
            // one mirrors the second.
            match (index + offset).checked_sub(1) {
                None => self.points[0] * 2.0 - self.points[1],
                Some(at) if at >= count => self.points[count - 1] * 2.0 - self.points[count - 2],
                Some(at) => self.points[at],
            }
        };
        [point(0), point(1), point(2), point(3)]
    }

    /// The curve and the part of it for a place along the line, counted in curves.
    fn curve(&self, along: f64) -> ([DVec3; 4], f64) {
        let last = (self.span() as usize).saturating_sub(1);
        let index = (along.max(0.0) as usize).min(last);
        (self.around(index), along - index as f64)
    }

    /// Where the line is, `along` curves from its first point.
    fn place(&self, along: f64) -> DVec3 {
        let ([a, b, c, d], t) = self.curve(along);
        let cubic = (b - c) * 3.0 + d - a;
        let square = a * 2.0 - b * 5.0 + c * 4.0 - d;
        b + ((c - a) + (square + cubic * t) * t) * (t * 0.5)
    }

    /// How fast the place moves as `along` grows: the direction of the line, not of
    /// length one.
    fn speed(&self, along: f64) -> DVec3 {
        let ([a, b, c, d], t) = self.curve(along);
        let cubic = (b - c) * 3.0 + d - a;
        let square = a * 2.0 - b * 5.0 + c * 4.0 - d;
        ((c - a) + (square * 2.0 + cubic * (3.0 * t)) * t) * 0.5
    }

    /// How the speed changes as `along` grows.
    fn bend(&self, along: f64) -> DVec3 {
        let ([a, b, c, d], t) = self.curve(along);
        let cubic = (b - c) * 3.0 + d - a;
        let square = a * 2.0 - b * 5.0 + c * 4.0 - d;
        square + cubic * (3.0 * t)
    }

    /// The length of the line between two places on one curve.
    fn length_between(&self, from: f64, to: f64) -> f64 {
        let (middle, half) = (f64::midpoint(from, to), (to - from) * 0.5);
        let sum = |sum: f64, (place, weight): &(f64, f64)| {
            sum + self.speed(middle + half * place).length() * weight
        };
        PLACES.iter().fold(0.0, sum) * half
    }

    /// Sums the table of lengths.
    fn measure(&mut self) {
        let curves = if self.closed {
            self.points.len()
        } else {
            self.points.len() - 1
        };
        // The table has to be there for `curve` to know how many curves the line has.
        self.marks = vec![0.0; curves * PIECES + 1];
        for piece in 0..curves * PIECES {
            let from = piece as f64 / PIECES as f64;
            let to = (piece + 1) as f64 / PIECES as f64;
            self.marks[piece + 1] = self.marks[piece] + self.length_between(from, to);
        }
    }

    /// The first point that is where the point before it is.
    fn first_repeated(&self) -> Option<usize> {
        let count = self.points.len();
        let pairs = if self.closed { count } else { count - 1 };
        let is_repeated = |index: &usize| self.points[*index] == self.points[(index + 1) % count];
        (0..pairs)
            .find(is_repeated)
            .map(|index| (index + 1) % count)
    }

    /// A station within the line: around it for a closed line, cut at the ends of an open
    /// one.
    fn wrapped(&self, station: f64) -> f64 {
        if self.closed {
            station.rem_euclid(self.length())
        } else {
            station.clamp(0.0, self.length())
        }
    }

    /// The piece of the table that a station within the line is in.
    fn piece_at(&self, station: f64) -> usize {
        let after = self.marks.partition_point(|mark| *mark <= station);
        after.clamp(1, self.marks.len() - 1) - 1
    }

    /// How many curves from the first point a station is.
    fn along(&self, station: f64) -> f64 {
        let station = self.wrapped(station);
        let piece = self.piece_at(station);
        let (from, to) = (self.marks[piece], self.marks[piece + 1]);
        let start = piece as f64 / PIECES as f64;
        let end = (piece + 1) as f64 / PIECES as f64;
        // On the straight line between the two marks first, then exact: the length up to
        // the place is compared with the station, and the place moved by what is missing.
        let mut along = start + (station - from) / (to - from) / PIECES as f64;
        for _ in 0..ROUNDS {
            let missing = station - from - self.length_between(start, along);
            along = (along + missing / self.speed(along).length()).clamp(start, end);
        }
        along
    }

    /// The station of a place, `along` curves from the first point.
    fn station_along(&self, along: f64) -> f64 {
        let last = self.marks.len() - 2;
        let piece = ((along * PIECES as f64) as usize).min(last);
        let start = piece as f64 / PIECES as f64;
        self.marks[piece] + self.length_between(start, along)
    }

    /// The place on the line nearest to a point, from a place that is near it: where the
    /// way to the point is across the line.
    fn nearer(&self, point: DVec3, mut along: f64) -> f64 {
        let span = self.span();
        for _ in 0..ROUNDS * 2 {
            let (speed, away) = (self.speed(along), self.place(along) - point);
            let slope = speed.length_squared() + away.dot(self.bend(along));
            // Where the line bends away faster than it comes nearer, the slope says
            // nothing: then the step is that of a straight line.
            let slope = if slope > 0.0 {
                slope
            } else {
                speed.length_squared()
            };
            // No further than half a piece in a round, so that a step never leaves the
            // part of the line that was looked at.
            let most = 0.5 / PIECES as f64;
            along += (-away.dot(speed) / slope).clamp(-most, most);
            along = if self.closed {
                along.rem_euclid(span)
            } else {
                along.clamp(0.0, span)
            };
        }
        along
    }
}
