//! A section swept along a road into triangles (REQ-ASSET-038, REQ-ASSET-040).

mod lay;
mod options;

use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

use super::section::{Band, Section};
use super::{Road, RoadFrame};

pub use options::SweepOptions;

/// Triangles to draw: for each corner its place, its normal and its place on a picture.
///
/// `uvs` has the place across the band first and the place along the road second. Across,
/// a picture lies in metres, or a band has its own part of it ([`Band::textured`]). Along,
/// it repeats every [`SweepOptions::picture_length`] metres.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DrawnMesh {
    /// The places of the corners, in the world.
    pub positions: Vec<[f32; 3]>,
    /// The normals of the surface at the corners, of length one.
    pub normals: Vec<[f32; 3]>,
    /// Across the band and along the road.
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
    /// On a closed road: the part of a repeat of the picture by which its end does not meet
    /// its start at the start line, from 0 to a half. Zero when the picture fits the road a
    /// whole number of times, and on an open road.
    pub picture_break: f64,
}

/// The road at one row of the sweep.
struct Row {
    station: f64,
    frame: RoadFrame,
    width: f64,
}

impl Road {
    /// Sweeps a section along the road, with lanes of a metre and a picture in metres:
    /// [`Road::sweep_with`] and [`SweepOptions::new`].
    #[must_use]
    pub fn sweep(&self, section: &Section, drawn_spacing: f64, ground_spacing: f64) -> SweptRoad {
        self.sweep_with(section, &SweepOptions::new(drawn_spacing, ground_spacing))
    }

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
    /// **Lanes.** Each stretch of a band between two of its points is cut into lanes no
    /// wider than [`SweepOptions::lane_width`], as many in every row. A quad from one row
    /// to the next is flat only where the road is straight and leans the same at both
    /// rows. Where its lean changes, or where it climbs in a bend, the two triangles of
    /// the quad make a fold, and a wheel that crosses a wide one goes over an edge that the
    /// road does not have. Lanes make the folds small. They multiply the triangles of the
    /// band by their number.
    ///
    /// The ground does not depend on what a machine can draw. Give it the same spacing and
    /// the same lanes on every machine.
    #[must_use]
    pub fn sweep_with(&self, section: &Section, options: &SweepOptions) -> SweptRoad {
        let mut swept = SweptRoad {
            picture_break: self.picture_break(options.picture_length),
            ..SweptRoad::default()
        };
        let drawn = self.rows(options.drawn_spacing, false);
        let ground = self.rows(options.ground_spacing, self.line.is_closed());
        for band in &section.bands {
            let lanes = lanes(band, [&drawn, &ground], options.lane_width);
            if band.drawn {
                let mesh = swept.drawn.entry(band.material).or_default();
                draw(band, &lanes, &drawn, options.picture_length, mesh);
            }
            if band.collides {
                let mesh = swept.ground.entry(band.surface).or_default();
                lay(band, &lanes, &ground, self.line.is_closed(), mesh);
            }
        }
        swept
    }

    /// A length near `about` metres that fits the road a whole number of times: for
    /// [`SweepOptions::with_picture_every`], so that a picture along a closed road meets
    /// itself at the start line.
    #[must_use]
    pub fn picture_length_near(&self, about: f64) -> f64 {
        let length = self.line.length();
        length / (length / about).round().max(1.0)
    }

    /// The part of a repeat by which a picture does not meet itself at the start line.
    fn picture_break(&self, picture_length: f64) -> f64 {
        if !self.line.is_closed() {
            return 0.0;
        }
        let repeats = self.line.length() / picture_length;
        let off = (repeats - repeats.round()).abs();
        // A length is a sum of many parts: what is off by less than its rounding fits.
        if off < 1.0e-9 * repeats.max(1.0) {
            0.0
        } else {
            off
        }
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
}

/// How many lanes each stretch of a band has, between a point and the next: as many as
/// keep a lane no wider than `width` in the row where the stretch is widest.
fn lanes(band: &Band, rows: [&Vec<Row>; 2], width: Option<f64>) -> Vec<usize> {
    let stretches = band.points.len().saturating_sub(1);
    let Some(width) = width.filter(|width| *width > 0.0) else {
        return vec![1; stretches];
    };
    let widest = |stretch: usize| {
        let wide =
            |row: &Row| at(&band.points[stretch], row).distance(at(&band.points[stretch + 1], row));
        let all = rows.into_iter().flatten().map(wide);
        all.fold(0.0, f64::max)
    };
    // A width is a sum and can be off in its last digits: 8 m have 8 lanes of a metre.
    let count =
        |stretch: usize| (widest(stretch) / width * (1.0 - 1.0e-12)).ceil().max(1.0) as usize;
    (0..stretches).map(count).collect()
}

/// The points of a band across a row, with those that its lanes add between them.
fn across(band: &Band, lanes: &[usize], row: &Row) -> Vec<DVec2> {
    let mut points = Vec::with_capacity(lanes.iter().sum::<usize>() + 1);
    for (stretch, count) in lanes.iter().enumerate() {
        let (from, to) = (
            at(&band.points[stretch], row),
            at(&band.points[stretch + 1], row),
        );
        let part = |lane: usize| from.lerp(to, lane as f64 / *count as f64);
        points.extend((0..*count).map(part));
    }
    points.extend(band.points.last().map(|last| at(last, row)));
    points
}

/// Adds a band to what is drawn.
fn draw(band: &Band, lanes: &[usize], rows: &[Row], picture_length: f64, mesh: &mut DrawnMesh) {
    let first = mesh.positions.len() as u32;
    let mut points = 0;
    for row in rows {
        let across = across(band, lanes, row);
        points = across.len();
        let ways = ways(&across);
        for (index, point) in across.iter().enumerate() {
            let normal = normal_at(&across, index);
            let normal = row.frame.right * normal.x + row.frame.up * normal.y;
            let side = side_on_picture(band, &ways, index);
            mesh.positions.push(narrow(place(row, *point)));
            mesh.normals.push(narrow(normal));
            mesh.uvs
                .push([side as f32, (row.station / picture_length) as f32]);
        }
    }
    let corners = corners(points, rows.len(), false);
    mesh.indices
        .extend(corners.flatten().map(|corner| first + corner));
}

/// Where a point of a band is across a picture: its way across in metres, or its part of
/// the picture when the band has one, from the band's first point to its last.
fn side_on_picture(band: &Band, ways: &[f64], index: usize) -> f64 {
    let Some((from, to)) = band.picture else {
        return ways[index];
    };
    let whole = ways.last().copied().unwrap_or(0.0);
    let part = if whole > 0.0 {
        ways[index] / whole
    } else {
        0.0
    };
    from + (to - from) * part
}

/// The way across a band to each of its points, from its first one, in metres.
fn ways(across: &[DVec2]) -> Vec<f64> {
    let mut way = 0.0;
    let mut ways = Vec::with_capacity(across.len());
    for (index, point) in across.iter().enumerate() {
        way += index
            .checked_sub(1)
            .map_or(0.0, |before| point.distance(across[before]));
        ways.push(way);
    }
    ways
}

/// Adds a band to the ground.
fn lay(band: &Band, lanes: &[usize], rows: &[Row], closed: bool, mesh: &mut GroundMesh) {
    let first = mesh.positions.len() as u32;
    let mut points = 0;
    for row in rows {
        let across = across(band, lanes, row);
        points = across.len();
        mesh.positions
            .extend(across.into_iter().map(|point| narrow(place(row, point))));
    }
    let corners = corners(points, rows.len(), closed);
    mesh.indices
        .extend(corners.map(|triangle| triangle.map(|corner| first + corner)));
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
