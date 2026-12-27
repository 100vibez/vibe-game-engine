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

impl Road {
    /// Points along the line that a point of a section draws along the road, `spacing`
    /// metres apart along that line, the first one at the station `from`.
    ///
    /// On an open road the points go on to the end of the road. On a closed road they go
    /// once around, and the spacing is fitted: [`EdgePoints::spacing`].
    #[must_use]
    pub fn along_edge(&self, point: &SectionPoint, spacing: f64, from: f64) -> EdgePoints {
        let length = self.line.length();
        let closed = self.line.is_closed();
        let from = if closed {
            from
        } else {
            from.clamp(0.0, length)
        };
        let span = if closed { length } else { length - from };
        if !(spacing > 0.0 && span > 0.0) {
            return EdgePoints::default();
        }
        // The length of the line up to each place of the measure.
        let pieces = (span / MEASURE).ceil().max(1.0) as usize;
        let station = |piece: usize| from + span * (piece as f64 / pieces as f64);
        let mut ways = vec![0.0];
        let mut before = self.edge(point, from);
        for piece in 1..=pieces {
            let here = self.edge(point, station(piece));
            ways.push(ways[piece - 1] + here.distance(before));
            before = here;
        }
        let whole = ways[pieces];
        // A length is a sum and can be off in its last digits.
        let (count, spacing) = if closed {
            let count = (whole / spacing).round().max(1.0);
            (count as usize, whole / count)
        } else {
            (
                (whole / spacing * (1.0 + 1.0e-12)).floor() as usize + 1,
                spacing,
            )
        };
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
