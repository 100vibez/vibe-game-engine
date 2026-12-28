//! Looks of surfaces beside the physically based one: light in bands, a colour for shadows
//! (REQ-RND-144, REQ-RND-147) and a highlight with an edge (REQ-RND-148), ADR-0218.
//!
//! A scene holds a list of looks, each with a name. A material names one. The shader of
//! surfaces reads the settings of a look from a table of sixteen rows: row 0 is the look of
//! materials that name none, rows 1 to 15 are the named looks.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use serde::{Deserialize, Serialize};

/// Named looks that one scene can hold.
pub const MAX_LOOKS: usize = 15;

/// Where a band of light ends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BandEdge {
    /// The cosine of the angle between the surface and the light at which the band ends,
    /// from -1 to 1. At 0 the band ends where the surface turns away from the light.
    pub at: f32,
    /// The width of the blend between the two bands, in the same unit, from 0 to 1. The blend
    /// is never thinner than one pixel.
    pub soft: f32,
}

impl Default for BandEdge {
    fn default() -> Self {
        Self {
            at: 0.0,
            soft: 0.05,
        }
    }
}

/// The highlight of a light on a surface, with an edge: inside the edge it has one brightness.
///
/// Its size follows the roughness of the material, as without a look.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookHighlight {
    /// Where the highlight ends, as a share of its brightness in the middle, above 0 and up
    /// to 1: at 0.5 it ends where the highlight of the material has half its peak.
    pub at: f32,
    /// The width of the blend at the edge, in the same unit, from 0 to 1. The blend is never
    /// thinner than one pixel.
    pub soft: f32,
    /// The brightness inside the edge, from 0 to 4, as a share of what the same light gives
    /// a white matt surface that faces it.
    pub level: f32,
    /// Widens or narrows the highlight, from 0.25 to 4: at 2 it is twice as wide.
    pub size: f32,
    /// From -1 to 1. The width along the horizon of the picture is multiplied by
    /// `1 + stretch` and the height by `1 - stretch`.
    pub stretch: f32,
    /// Multiplies the highlight. A metal also gives it its own colour.
    pub tint: Vec3,
    /// The roughness from which a surface has no highlight, from 0 to 1. It fades over the
    /// 0.15 below. A rough surface has a highlight so wide that it would cover the whole of
    /// it; at 1 every surface has one.
    pub upto: f32,
}

impl Default for LookHighlight {
    fn default() -> Self {
        Self {
            at: 0.5,
            soft: 0.05,
            level: 1.0,
            size: 1.0,
            stretch: 0.0,
            tint: Vec3::ONE,
            upto: 0.6,
        }
    }
}

/// The least `at` of a highlight: at 0 it would have no end.
const LEAST_HIGHLIGHT: f32 = 0.01;
/// The widest and the narrowest that `stretch` makes a highlight, as a share.
const MOST_STRETCH: f32 = 0.9;

/// How the surfaces that name this look are lit: in bands, with a colour for their shadows.
///
/// The fall of a lamp's light with distance, fog and the air are not changed. Bounced and
/// ambient light stay smooth and take the colours `shade` and `cast`. The highlight is that
/// of the material unless `highlight` gives it an edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurfaceLook {
    /// The name that materials choose the look by.
    pub name: String,
    /// One or two edges. Two edges make three bands.
    pub edges: Vec<BandEdge>,
    /// The share of a light's full strength in each band, from 0 to 1, from the darkest band
    /// on. One more than there are edges. A lowest level above 0 lets a light reach what it
    /// cannot see: keep it at 0 and colour the dark side with `shade` and `cast`.
    pub levels: Vec<f32>,
    /// A colour for each band, which multiplies the direct light in it. White where none is
    /// given.
    pub tints: Vec<Vec3>,
    /// The width of the blend at the edge of a cast shadow, as a share of what the filter of
    /// the shadow gives, from 0 to 1. At 1 the edge is as without the look.
    pub cast_soft: f32,
    /// Multiplies bounced and ambient light on the side turned away from the sun.
    pub shade: Vec3,
    /// Multiplies bounced and ambient light where only a cast shadow keeps the sun away.
    pub cast: Vec3,
    /// The highlight with an edge. `None`: the highlight of the material, as without a look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub highlight: Option<LookHighlight>,
}

impl Default for SurfaceLook {
    fn default() -> Self {
        Self {
            name: String::new(),
            edges: vec![BandEdge::default()],
            levels: Vec::new(),
            tints: Vec::new(),
            cast_soft: 0.25,
            shade: Vec3::ONE,
            cast: Vec3::ONE,
            highlight: None,
        }
    }
}

impl SurfaceLook {
    /// A look with one edge and the default settings.
    #[must_use]
    pub fn named(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// The level of band `band` of `bands`: as set, or spread evenly from 0 to 1.
    fn level(&self, band: usize, bands: usize) -> f32 {
        let even = band as f32 / (bands - 1) as f32;
        self.levels
            .get(band)
            .copied()
            .unwrap_or(even)
            .clamp(0.0, 1.0)
    }

    /// The row of the table for this look.
    fn row(&self) -> LookUniform {
        let mut edges: Vec<BandEdge> = self.edges.iter().take(2).copied().collect();
        if edges.is_empty() {
            edges.push(BandEdge::default());
        }
        edges.sort_by(|a, b| a.at.total_cmp(&b.at));
        let bands = edges.len() + 1;
        let band = |index: usize| {
            let index = index.min(bands - 1);
            let tint = self.tints.get(index).copied().unwrap_or(Vec3::ONE);
            tint.max(Vec3::ZERO) * self.level(index, bands)
        };
        // An edge that no cosine reaches stands for the second edge of a look with one.
        let edge = |index: usize| match edges.get(index) {
            Some(edge) => [edge.at.clamp(-1.0, 1.0), edge.soft.clamp(0.0, 1.0)],
            None => [2.0, 0.0],
        };
        let ([at0, soft0], [at1, soft1]) = (edge(0), edge(1));
        let [highlight, highlight_tint] = self.highlight.map_or([[0.0; 4]; 2], highlight_rows);
        let upto = self
            .highlight
            .map_or(0.0, |highlight| highlight.upto.clamp(0.0, 1.0));
        LookUniform {
            highlight,
            highlight_tint,
            edges: [at0, soft0, at1, soft1],
            low: band(0).extend(1.0).to_array(),
            middle: band(1).extend(self.cast_soft.clamp(0.0, 1.0)).to_array(),
            high: band(2).extend(upto).to_array(),
            shade: self.shade.max(Vec3::ZERO).extend(0.0).to_array(),
            cast: self.cast.max(Vec3::ZERO).extend(0.0).to_array(),
        }
    }
}

/// The two parts of a row for a highlight: at, soft, level, size; tint and stretch.
fn highlight_rows(highlight: LookHighlight) -> [[f32; 4]; 2] {
    let stretch = highlight.stretch.clamp(-MOST_STRETCH, MOST_STRETCH);
    let tint = highlight.tint.max(Vec3::ZERO).extend(stretch);
    [
        [
            highlight.at.clamp(LEAST_HIGHLIGHT, 1.0),
            highlight.soft.clamp(0.0, 1.0),
            highlight.level.clamp(0.0, 4.0),
            highlight.size.clamp(0.25, 4.0),
        ],
        tint.to_array(),
    ]
}

/// The looks of a scene. One entity of a scene carries it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SurfaceLooks {
    /// At most [`MAX_LOOKS`] looks. Later ones are left out, with a message in the log.
    pub looks: Vec<SurfaceLook>,
    /// The name of the look of materials that name none. `None`: they are lit as without
    /// looks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_look: Option<String>,
}
vibe_core::component!(SurfaceLooks);

/// One row of the table that the shader of surfaces reads. A row of zeros is a surface without
/// a look.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct LookUniform {
    /// The two edges: at, soft, at, soft.
    edges: [f32; 4],
    /// Level and tint of the lowest band (rgb), and 1 for a row that has a look (a).
    low: [f32; 4],
    /// Level and tint of the middle band (rgb), and `cast_soft` (a).
    middle: [f32; 4],
    /// Level and tint of the highest band (rgb), and the roughness from which a surface has
    /// no highlight with an edge (a).
    high: [f32; 4],
    /// The colour of the side turned away from the sun (rgb).
    shade: [f32; 4],
    /// The colour of cast shadows (rgb).
    cast: [f32; 4],
    /// The highlight with an edge: at, soft, level, size. `at` 0: the highlight of the
    /// material.
    highlight: [f32; 4],
    /// The colour of that highlight (rgb) and its stretch (a).
    highlight_tint: [f32; 4],
}

/// The rows of the table: the look of materials that name none, then the named looks.
pub type LookRows = [LookUniform; MAX_LOOKS + 1];

/// Which row of the table each name has. A name keeps its row as long as the renderer lives,
/// so that the rows of objects stay right when the list of the scene changes.
#[derive(Debug, Default)]
pub struct LookNames {
    names: Vec<String>,
    full: bool,
}

impl LookNames {
    /// The row of the look `name`, or 0 for no name. A sixteenth name gets row 0, with one
    /// message in the log.
    pub fn row_of(&mut self, name: Option<&str>) -> u32 {
        let Some(name) = name else { return 0 };
        if let Some(known) = self.names.iter().position(|known| known == name) {
            return known as u32 + 1;
        }
        if self.names.len() == MAX_LOOKS {
            if !std::mem::replace(&mut self.full, true) {
                log::warn!("More than {MAX_LOOKS} looks are named; '{name}' is left out");
            }
            return 0;
        }
        self.names.push(name.to_owned());
        self.names.len() as u32
    }

    /// The table for the looks of a scene.
    pub fn rows(&mut self, looks: &SurfaceLooks) -> LookRows {
        let mut rows = LookRows::default();
        for look in looks.looks.iter().take(MAX_LOOKS) {
            let row = self.row_of(Some(&look.name)) as usize;
            if row > 0 {
                rows[row] = look.row();
            }
        }
        if looks.looks.len() > MAX_LOOKS && !std::mem::replace(&mut self.full, true) {
            log::warn!("A scene holds at most {MAX_LOOKS} looks; the others are left out");
        }
        let chosen = looks.default_look.as_deref();
        if let Some(default) = looks.looks.iter().find(|look| Some(&*look.name) == chosen) {
            rows[0] = default.row();
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn two_edges() -> SurfaceLook {
        SurfaceLook {
            edges: vec![
                BandEdge { at: 0.5, soft: 0.1 },
                BandEdge { at: 0.0, soft: 0.2 },
            ],
            tints: vec![Vec3::new(0.5, 0.5, 1.0)],
            ..SurfaceLook::named("wood")
        }
    }

    #[test]
    fn req_rnd_144_the_bands_of_a_row_stand_as_the_levels() {
        let row = two_edges().row();
        // The edges are sorted, the levels spread evenly, the first tint is on the lowest band.
        assert_eq!(row.edges, [0.0, 0.2, 0.5, 0.1]);
        assert_eq!(row.low, [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(row.middle, [0.5, 0.5, 0.5, 0.25]);
        assert_eq!(row.high, [1.0, 1.0, 1.0, 0.0]);
        let one = SurfaceLook {
            levels: vec![0.2, 0.9],
            ..SurfaceLook::named("one")
        }
        .row();
        // With one edge the second is out of reach and both upper bands are the lit one.
        assert_eq!(one.edges, [0.0, 0.05, 2.0, 0.0]);
        assert_eq!(one.low[0], 0.2);
        assert_eq!(one.middle[0], 0.9);
        assert_eq!(one.high[0], 0.9);
    }

    #[test]
    fn req_rnd_148_a_row_holds_the_highlight_inside_its_ranges() {
        // Without a highlight the row leaves it to the material.
        assert_eq!(two_edges().row().highlight, [0.0; 4]);
        let highlight = LookHighlight {
            at: 0.0,
            level: 9.0,
            size: 0.1,
            stretch: 2.0,
            tint: Vec3::new(1.0, 0.5, -1.0),
            ..LookHighlight::default()
        };
        let row = SurfaceLook {
            highlight: Some(highlight),
            ..two_edges()
        }
        .row();
        assert_eq!(row.highlight, [0.01, 0.05, 4.0, 0.25]);
        assert_eq!(row.highlight_tint, [1.0, 0.5, 0.0, 0.9]);
        assert_eq!(row.high[3], 0.6);
    }

    #[test]
    fn req_rnd_144_a_name_keeps_its_row_and_no_name_has_the_default() {
        let mut names = LookNames::default();
        assert_eq!(names.row_of(Some("wood")), 1);
        let mut looks = SurfaceLooks {
            looks: vec![SurfaceLook::named("gold"), two_edges()],
            default_look: None,
        };
        let rows = names.rows(&looks);
        assert_eq!(rows[0], LookUniform::default());
        assert_eq!(rows[1], two_edges().row());
        assert_eq!(names.row_of(Some("gold")), 2);
        // A look that leaves the list leaves its row empty; its name keeps the row.
        looks.looks.remove(1);
        looks.default_look = Some("gold".into());
        let rows = names.rows(&looks);
        assert_eq!(rows[1], LookUniform::default());
        assert_eq!(rows[0], rows[2]);
        assert_eq!(names.row_of(Some("wood")), 1);
        assert_eq!(names.row_of(None), 0);
    }

    #[test]
    fn req_rnd_144_a_sixteenth_look_is_left_out() {
        let mut names = LookNames::default();
        for index in 0..MAX_LOOKS {
            assert_eq!(
                names.row_of(Some(&format!("look {index}"))),
                index as u32 + 1
            );
        }
        assert_eq!(names.row_of(Some("one more")), 0);
        assert_eq!(names.row_of(Some("look 3")), 4);
    }
}
