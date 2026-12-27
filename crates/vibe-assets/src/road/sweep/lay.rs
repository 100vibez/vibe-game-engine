//! A mesh laid on a band of a road (REQ-ASSET-041).

mod cut;

use glam::{DVec2, DVec3};

use super::{across, lanes, narrow, place, DrawnMesh, Row, SweepOptions};
use crate::road::section::Band;
use crate::road::{Road, SectionPoint};
use cut::{split, Corner, Line};

/// Twice the area under which a triangle has none, in square metres.
const NO_AREA: f64 = 1.0e-12;

/// The rows and lanes of a band along a road: the facets that a mesh is laid on.
struct Facets<'a> {
    road: &'a Road,
    rows: Vec<Row>,
    /// The corners of the band across each row: to the right and up.
    across: Vec<Vec<DVec2>>,
    /// How far a row is from the next, in metres of the road.
    step: f64,
}

impl Road {
    /// Lays a mesh on a band of the road, on what is drawn of it.
    ///
    /// The mesh is read as it would lie on a straight, level road that goes along -Z from
    /// the origin: `x` is metres to the right of the centre line, `y` metres over the band,
    /// and `-z` metres along the road from `station`. Laid on such a road, it is moved and
    /// nothing else. On any other road every corner goes to its own place: the mesh follows
    /// the bend, the bank, the climb and the width.
    ///
    /// **The triangles are cut** where the band has its rows, its lanes and the line across
    /// each of its quads, and every piece lies on one facet of the band. So a mark that is
    /// 4 mm over the road in the mesh is 4 mm over every facet. Uncut, a long triangle goes
    /// straight where the road goes over a crest, and sinks into it.
    ///
    /// Give the band and the options that the road was swept with: they say where the rows
    /// and lanes are. The band has to go from left to right. What reaches beyond its first
    /// or last point lies on its outermost lane, carried on.
    ///
    /// This is for what is flat or thin: a mark of paint, a line, a rope along the edge. A
    /// thing with a body is placed, not laid ([`Road::along_edge`]): laid, a box of 2 m on a
    /// bend of 15 m would shear.
    #[must_use]
    pub fn lay(
        &self,
        mesh: &DrawnMesh,
        station: f64,
        band: &Band,
        options: &SweepOptions,
    ) -> DrawnMesh {
        let centre = SectionPoint::centre(0.0, 0.0);
        self.lay_on_rows(
            mesh,
            (station, &centre),
            band,
            options.drawn_spacing,
            options,
        )
    }

    /// Lays a mesh on a band of the road with its origin at a point of the section, not at
    /// the centre line: [`Road::lay`], with `x` in metres to the right of that point and
    /// `y` in metres over it. For what follows an edge where the road gets wider, as a rope
    /// between two posts of a rail: 0.85 m outside the right edge is there at every
    /// station.
    #[must_use]
    pub fn lay_at(
        &self,
        mesh: &DrawnMesh,
        (station, across): (f64, &SectionPoint),
        band: &Band,
        options: &SweepOptions,
    ) -> DrawnMesh {
        self.lay_on_rows(
            mesh,
            (station, across),
            band,
            options.drawn_spacing,
            options,
        )
    }

    /// Lays a mesh on a band of the road, on the ground of it: [`Road::lay`], with the rows
    /// that bodies and wheels meet. For a mesh that is itself ground, as a plate to drive
    /// over.
    #[must_use]
    pub fn lay_on_ground(
        &self,
        mesh: &DrawnMesh,
        station: f64,
        band: &Band,
        options: &SweepOptions,
    ) -> DrawnMesh {
        let centre = SectionPoint::centre(0.0, 0.0);
        self.lay_on_rows(
            mesh,
            (station, &centre),
            band,
            options.ground_spacing,
            options,
        )
    }

    fn lay_on_rows(
        &self,
        mesh: &DrawnMesh,
        (station, across): (f64, &SectionPoint),
        band: &Band,
        spacing: f64,
        options: &SweepOptions,
    ) -> DrawnMesh {
        let mut laid = DrawnMesh::default();
        let facets = Facets::new(self, band, options, spacing);
        if facets.across.first().is_none_or(|row| row.len() < 2) {
            return laid;
        }
        let corner = |index: &u32| {
            let index = *index as usize;
            let [x, y, z] = mesh.positions[index].map(f64::from);
            // The origin is across the road where the point is at the corner's own station.
            let (right, up) = across.across(self.width_at(station - z));
            Corner {
                at: DVec2::new(right + x, station - z),
                height: up + y,
                normal: DVec3::from(mesh.normals[index].map(f64::from)),
                uv: DVec2::from(mesh.uvs[index].map(f64::from)),
            }
        };
        for triangle in mesh.indices.as_chunks::<3>().0 {
            let triangle: Vec<Corner> = triangle.iter().map(corner).collect();
            facets.lay(triangle, &mut laid);
        }
        laid
    }
}

impl<'a> Facets<'a> {
    fn new(road: &'a Road, band: &Band, options: &SweepOptions, spacing: f64) -> Self {
        let drawn = road.rows(options.drawn_spacing, false);
        let ground = road.rows(options.ground_spacing, road.line.is_closed());
        let lanes = lanes(band, [&drawn, &ground], options.lane_width);
        let rows = road.rows(spacing, false);
        let across = rows.iter().map(|row| across(band, &lanes, row)).collect();
        let step = road.line.length() / (rows.len() - 1).max(1) as f64;
        Self {
            road,
            rows,
            across,
            step,
        }
    }

    /// The row that begins the gap of a number: around a closed road, and the first or the
    /// last gap for what is beyond the ends of an open one.
    fn row(&self, gap: i64) -> usize {
        let gaps = (self.rows.len() - 1).max(1) as i64;
        if self.road.line.is_closed() {
            gap.rem_euclid(gaps) as usize
        } else {
            gap.clamp(0, gaps - 1) as usize
        }
    }

    /// Cuts a triangle at the rows and lays each part.
    fn lay(&self, triangle: Vec<Corner>, laid: &mut DrawnMesh) {
        let stations = triangle.iter().map(|corner| corner.at.y);
        let (first, last) = stations.fold((f64::MAX, f64::MIN), |(first, last), station| {
            (first.min(station), last.max(station))
        });
        let (mut first, mut last) = (
            (first / self.step).floor() as i64,
            (last / self.step).floor() as i64,
        );
        if !self.road.line.is_closed() {
            let gaps = (self.rows.len() - 1).max(1) as i64;
            (first, last) = (first.clamp(0, gaps - 1), last.clamp(0, gaps - 1));
        }
        let mut rest = triangle;
        for gap in first..last {
            let station = (gap + 1) as f64 * self.step;
            // In front of the line is behind it along the road.
            let line = Line::through(DVec2::new(0.0, station), DVec2::new(1.0, station));
            let [beyond, before] = split(&rest, &line);
            self.lay_in_gap(before, gap, laid);
            rest = beyond;
        }
        self.lay_in_gap(rest, last, laid);
    }

    /// Cuts what is between two rows at the lanes and lays each part.
    fn lay_in_gap(&self, polygon: Vec<Corner>, gap: i64, laid: &mut DrawnMesh) {
        let row = self.row(gap);
        let (near, far) = (gap as f64 * self.step, (gap + 1) as f64 * self.step);
        let corner = |row: usize, station: f64, lane: usize| {
            let right = self.across[row][lane].x;
            DVec2::new(right, station)
        };
        let lanes = self.across[row].len() - 1;
        let mut rest = polygon;
        for lane in 0..lanes {
            let edges =
                [lane, lane + 1].map(|lane| [corner(row, near, lane), corner(row + 1, far, lane)]);
            let mut inside = std::mem::take(&mut rest);
            if lane + 1 < lanes {
                [inside, rest] = split(&inside, &Line::through(edges[1][0], edges[1][1]));
            }
            if inside.len() < 3 {
                continue;
            }
            // The line across the quad, from its near left corner to its far right one.
            let [left, right] = split(&inside, &Line::through(edges[0][0], edges[1][1]));
            let places = |lane: usize, row: usize| place(&self.rows[row], self.across[row][lane]);
            let (near_left, far_right) = (places(lane, row), places(lane + 1, row + 1));
            let flat = [edges[0][0], edges[1][1]];
            let facet = Facet(
                [flat[0], edges[1][0], flat[1]],
                [near_left, places(lane + 1, row), far_right],
            );
            self.put(&right, &facet, laid);
            let facet = Facet(
                [flat[0], flat[1], edges[0][1]],
                [near_left, far_right, places(lane, row + 1)],
            );
            self.put(&left, &facet, laid);
        }
    }

    /// Puts a polygon that lies on one facet into the mesh, as triangles.
    fn put(&self, polygon: &[Corner], facet: &Facet, laid: &mut DrawnMesh) {
        if polygon.len() < 3 {
            return;
        }
        let first = laid.positions.len() as u32;
        for corner in polygon {
            let frame = self.road.frame(corner.at.y);
            let Some(on_facet) = facet.place(corner.at) else {
                laid.positions.truncate(first as usize);
                laid.normals.truncate(first as usize);
                laid.uvs.truncate(first as usize);
                return;
            };
            let normal = frame.right * corner.normal.x + frame.up * corner.normal.y
                - frame.forward * corner.normal.z;
            laid.positions
                .push(narrow(on_facet + frame.up * corner.height));
            laid.normals.push(narrow(normal.normalize_or(frame.up)));
            laid.uvs.push([corner.uv.x as f32, corner.uv.y as f32]);
        }
        for third in 2..polygon.len() {
            // A triangle without an area, as where three corners are on one line, is left out.
            let (one, two) = (polygon[third - 1].at, polygon[third].at);
            let area = (one - polygon[0].at).perp_dot(two - polygon[0].at);
            if area.abs() > NO_AREA {
                let third = first + third as u32;
                laid.indices.extend([first, third - 1, third]);
            }
        }
    }
}

/// A triangle of a band: its corners to the right and along the road, and in the world.
struct Facet([DVec2; 3], [DVec3; 3]);

impl Facet {
    /// The place in the world of a point to the right and along the road: on the triangle,
    /// or on its plane beyond it. `None` for a triangle without an area.
    fn place(&self, at: DVec2) -> Option<DVec3> {
        let Self(flat, world) = self;
        let (one, two) = (flat[1] - flat[0], flat[2] - flat[0]);
        let area = one.perp_dot(two);
        if area.abs() < f64::MIN_POSITIVE {
            return None;
        }
        let from = at - flat[0];
        let (first, second) = (from.perp_dot(two) / area, one.perp_dot(from) / area);
        Some(world[0] + (world[1] - world[0]) * first + (world[2] - world[0]) * second)
    }
}
