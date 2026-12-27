//! A section swept along a road into triangles (REQ-ASSET-038).

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

use super::section::{Band, Section};
use super::{Road, RoadFrame};

/// Triangles to draw: for each corner its place, its normal and its place on a picture.
///
/// A picture is laid on the road in metres: `uvs` has the way across the band first and
/// the station second.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawnMesh {
    /// The places of the corners, in the world.
    pub positions: Vec<[f32; 3]>,
    /// The normals of the surface at the corners, of length one.
    pub normals: Vec<[f32; 3]>,
    /// Across the band and along the road, in metres.
    pub uvs: Vec<[f32; 2]>,
    /// Three corners for each triangle, counter-clockwise as seen from its front.
    pub indices: Vec<u32>,
}

/// Triangles to collide with.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GroundMesh {
    /// The places of the corners, in the world.
    pub positions: Vec<[f32; 3]>,
    /// Three corners for each triangle, counter-clockwise as seen from its front.
    pub indices: Vec<[u32; 3]>,
}

/// A road as triangles.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SweptRoad {
    /// What is drawn, by material.
    pub drawn: BTreeMap<u8, DrawnMesh>,
    /// What bodies and wheels meet, by kind of surface: one mesh for the whole road for
    /// each kind, so that nothing is cut across the road.
    pub ground: BTreeMap<u8, GroundMesh>,
}

/// The road at one row of the sweep.
struct Row {
    station: f64,
    frame: RoadFrame,
    width: f64,
}

impl Road {
    /// Sweeps a section along the road.
    ///
    /// The section is placed at rows, and neighbouring rows are joined by triangles. The
    /// rows of what is drawn are `drawn_spacing` metres apart and those of the ground
    /// `ground_spacing`, both made a little shorter so that a whole number of them fits
    /// the road. The ground of a closed road joins its last row to its first one with the
    /// same corners, not with a copy of them: the lap has no seam. What is drawn has the
    /// first row again at the end, with the length of the road as its station, so that a
    /// picture along the road runs on to the end.
    ///
    /// The ground does not depend on what a machine can draw. Give it the same spacing on
    /// every machine.
    #[must_use]
    pub fn sweep(&self, section: &Section, drawn_spacing: f64, ground_spacing: f64) -> SweptRoad {
        let mut swept = SweptRoad::default();
        let rows = self.rows(drawn_spacing, false);
        for band in section.bands.iter().filter(|band| band.drawn) {
            let mesh = swept.drawn.entry(band.material).or_default();
            self.draw(band, &rows, mesh);
        }
        let rows = self.rows(ground_spacing, self.line.is_closed());
        for band in section.bands.iter().filter(|band| band.collides) {
            let mesh = swept.ground.entry(band.surface).or_default();
            self.lay(band, &rows, mesh);
        }
        swept
    }

    /// The rows of a sweep, with one at the end of the road. With `ends_on_first` there is
    /// none at the end: the last row is joined to the first one.
    fn rows(&self, spacing: f64, ends_on_first: bool) -> Vec<Row> {
        let length = self.line.length();
        // A length is a sum and can be off in its last digits: a road of 100 m has 200 gaps
        // of half a metre, not 201.
        let gaps = (length / spacing * (1.0 - 1.0e-12)).ceil().max(1.0);
        let count = gaps as usize + usize::from(!ends_on_first);
        let row = |index: usize| {
            let station = length * (index as f64 / gaps);
            Row {
                station,
                frame: self.frame(station),
                width: self.width_at(station),
            }
        };
        (0..count).map(row).collect()
    }

    /// Adds a band to what is drawn.
    fn draw(&self, band: &Band, rows: &[Row], mesh: &mut DrawnMesh) {
        let first = mesh.positions.len() as u32;
        for row in rows {
            let across: Vec<DVec2> = band.points.iter().map(|point| at(point, row)).collect();
            let mut way = 0.0;
            for (index, point) in across.iter().enumerate() {
                way += index
                    .checked_sub(1)
                    .map_or(0.0, |before| point.distance(across[before]));
                let normal = normal_at(&across, index);
                let normal = row.frame.right * normal.x + row.frame.up * normal.y;
                mesh.positions.push(narrow(place(row, *point)));
                mesh.normals.push(narrow(normal));
                mesh.uvs.push([way as f32, row.station as f32]);
            }
        }
        let corners = corners(band.points.len(), rows.len(), false);
        mesh.indices
            .extend(corners.flatten().map(|corner| first + corner));
    }

    /// Adds a band to the ground.
    fn lay(&self, band: &Band, rows: &[Row], mesh: &mut GroundMesh) {
        let first = mesh.positions.len() as u32;
        for row in rows {
            let points = band
                .points
                .iter()
                .map(|point| narrow(place(row, at(point, row))));
            mesh.positions.extend(points);
        }
        let corners = corners(band.points.len(), rows.len(), self.line.is_closed());
        mesh.indices
            .extend(corners.map(|triangle| triangle.map(|corner| first + corner)));
    }
}

/// A point of a section across a row: to the right and up.
fn at(point: &super::SectionPoint, row: &Row) -> DVec2 {
    let (right, up) = point.across(row.width);
    DVec2::new(right, up)
}

/// A point across a row, in the world.
fn place(row: &Row, across: DVec2) -> DVec3 {
    row.frame.centre + row.frame.right * across.x + row.frame.up * across.y
}

fn narrow(vector: DVec3) -> [f32; 3] {
    [vector.x as f32, vector.y as f32, vector.z as f32]
}

/// The normal of a band at one of its points, across the road: that of the line to the
/// next point and that of the line from the point before, together.
fn normal_at(across: &[DVec2], index: usize) -> DVec2 {
    // A line that goes to the right has its front up.
    let facing = |from: DVec2, to: DVec2| {
        let along = to - from;
        let length = along.length();
        if length > 0.0 {
            DVec2::new(-along.y, along.x) / length
        } else {
            DVec2::ZERO
        }
    };
    let before = index
        .checked_sub(1)
        .map(|before| facing(across[before], across[index]));
    let after = across
        .get(index + 1)
        .map(|after| facing(across[index], *after));
    let sum = before.unwrap_or(DVec2::ZERO) + after.unwrap_or(DVec2::ZERO);
    let length = sum.length();
    if length > 0.0 {
        sum / length
    } else {
        DVec2::Y
    }
}

/// The triangles between the rows of one band, as numbers of its corners: a row has
/// `points` corners, and the corners of a row follow those of the row before.
fn corners(points: usize, rows: usize, closed: bool) -> impl Iterator<Item = [u32; 3]> {
    let joins = if closed { rows } else { rows.saturating_sub(1) };
    let lines = points.saturating_sub(1);
    (0..joins).flat_map(move |row| {
        let next = (row + 1) % rows;
        (0..lines).flat_map(move |line| {
            let corner = |row: usize, point: usize| (row * points + point) as u32;
            let (left, right) = (corner(row, line), corner(row, line + 1));
            let (far_left, far_right) = (corner(next, line), corner(next, line + 1));
            [[left, right, far_right], [left, far_right, far_left]]
        })
    })
}

#[cfg(test)]
mod tests;
