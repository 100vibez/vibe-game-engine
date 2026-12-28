//! Points the same way apart along a line beside a road (REQ-ASSET-041).

use glam::DVec3;

use super::{Road, RoadFrame, SectionPoint};

/// How far apart the places are at which a line beside a road is measured, in metres of
/// the road. On a bend of 5 m the length is then good to 2 parts in 100,000.
const MEASURE: f64 = 0.1;
/// Half the way over which the direction of a line beside a road is taken, in metres.
const NEAR: f64 = 0.05;

/// Points along a line beside a road, the same way apart along that line.
///
/// For what stands beside a road at a pitch of its own: the posts of a rail every 2 m of
/// the rail, not of the middle of the road. On the outside of a bend the two differ.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EdgePoints {
    /// The road at each point. The centre of a frame is the point, its forward is along
    /// the line, and its up is as near to the up of the road there as that allows.
    pub frames: Vec<RoadFrame>,
    /// The station of each point.
    pub stations: Vec<f64>,
    /// How far apart the points are along the line, in metres. On a closed road it is
    /// what was asked for, made a little longer or shorter so that the last point is as
    /// far from the first one as every point is from the next.
    pub spacing: f64,
}

/// How the points of a stretch are counted and spaced.
#[derive(Clone, Copy, PartialEq)]
enum Fit {
    /// As far apart as asked, as many as there is room for.
    AsAsked,
    /// Once around a closed road: the spacing is fitted, and the last point is one
    /// spacing before the first.
    Around,
    /// From one end of the stretch to the other: the spacing is fitted, and there is a
    /// point at each end.
    Ends,
}

impl Road {
    /// Points along the line that a point of a section draws along the road, `spacing`
    /// metres apart along that line, the first one at the station `from`.
    ///
    /// On an open road the points go on to the end of the road. On a closed road they go
    /// once around, and the spacing is fitted: [`EdgePoints::spacing`].
    #[must_use]
    pub fn along_edge(&self, point: &SectionPoint, spacing: f64, from: f64) -> EdgePoints {
        let length = self.line.length();
        if self.line.is_closed() {
            return self.edge_points(point, spacing, (from, length), Fit::Around);
        }
        let from = from.clamp(0.0, length);
        self.edge_points(point, spacing, (from, length - from), Fit::AsAsked)
    }

    /// Points along the same line between two stations: the first one at `from`, the last
    /// one at `to`, and all the same way apart, as near to `spacing` as a whole number of
    /// bays allows ([`EdgePoints::spacing`]).
    ///
    /// For a rail that ends at a gate, or that leaves one bay of its own over a start
    /// line. On a closed road a `to` at or before `from` is reached through the start: from
    /// 1.2 m to -1.2 m is nearly the whole lap. On an open road both stations are kept on
    /// the road.
    #[must_use]
    pub fn along_edge_between(
        &self,
        point: &SectionPoint,
        spacing: f64,
        from: f64,
        to: f64,
    ) -> EdgePoints {
        let length = self.line.length();
        let (from, span) = if self.line.is_closed() {
            let span = (to - from).rem_euclid(length);
            (from, if span > 0.0 { span } else { length })
        } else {
            let from = from.clamp(0.0, length);
            (from, to.clamp(0.0, length) - from)
        };
        self.edge_points(point, spacing, (from, span), Fit::Ends)
    }

    /// The points of a stretch of the line, from a station over a span of stations.
    fn edge_points(
        &self,
        point: &SectionPoint,
        spacing: f64,
        (from, span): (f64, f64),
        fit: Fit,
    ) -> EdgePoints {
        if !(spacing > 0.0 && span > 0.0) {
            return EdgePoints::default();
        }
        let pieces = (span / MEASURE).ceil().max(1.0) as usize;
        let station = |piece: usize| from + span * (piece as f64 / pieces as f64);
        let ways = self.edge_ways(point, pieces, &station);
        let whole = ways[pieces];
        let bays = (whole / spacing).round().max(1.0);
        // A length is a sum and can be off in its last digits.
        let (count, spacing) = match fit {
            Fit::AsAsked => (
                (whole / spacing * (1.0 + 1.0e-12)).floor() as usize + 1,
                spacing,
            ),
            Fit::Around => (bays as usize, whole / bays),
            Fit::Ends => (bays as usize + 1, whole / bays),
        };
        let length = self.line.length();
        let closed = self.line.is_closed();
        let mut points = EdgePoints {
            spacing,
            ..EdgePoints::default()
        };
        let mut piece = 0;
        for index in 0..count {
            let way = (spacing * index as f64).min(whole);
            while piece + 1 < pieces && ways[piece + 1] < way {
                piece += 1;
            }
            let part = (way - ways[piece]) / (ways[piece + 1] - ways[piece]).max(f64::MIN_POSITIVE);
            let at = station(piece) + (station(piece + 1) - station(piece)) * part;
            points.frames.push(self.edge_frame(point, at));
            points
                .stations
                .push(if closed { at.rem_euclid(length) } else { at });
        }
        points
    }

    /// The length of the line up to each place of the measure: `pieces` and one numbers.
    fn edge_ways(
        &self,
        point: &SectionPoint,
        pieces: usize,
        station: &dyn Fn(usize) -> f64,
    ) -> Vec<f64> {
        let mut ways = vec![0.0];
        let mut before = self.edge(point, station(0));
        for piece in 1..=pieces {
            let here = self.edge(point, station(piece));
            ways.push(ways[piece - 1] + here.distance(before));
            before = here;
        }
        ways
    }

    /// Where a point of a section is at a station, in the world.
    fn edge(&self, point: &SectionPoint, station: f64) -> DVec3 {
        let frame = self.frame(station);
        let (right, up) = point.across(self.width_at(station));
        frame.centre + frame.right * right + frame.up * up
    }

    /// The road at a point of a section, with forward along the line that the point draws.
    fn edge_frame(&self, point: &SectionPoint, station: f64) -> RoadFrame {
        let centre = self.edge(point, station);
        let road = self.frame(station);
        let along = self.edge(point, station + NEAR) - self.edge(point, station - NEAR);
        let length = along.length();
        // A line that stands still, as at a point that the road turns about: the road's own
        // forward.
        let forward = if length > 0.0 {
            along / length
        } else {
            road.forward
        };
        let right = forward.cross(road.up);
        let right = right / right.length();
        RoadFrame {
            centre,
            forward,
            right,
            up: right.cross(forward),
        }
    }
}

#[cfg(test)]
mod tests;
