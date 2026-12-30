//! Looks of surfaces beside the physically based one: light in bands and a colour for shadows
//! (REQ-RND-144, REQ-RND-147, ADR-0218).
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

/// The air that the surfaces of a look stand for, more than their distance says
/// (REQ-RND-160): a backing a short way off that stands for wood much deeper, a hill that
/// stands for the haze of a valley. The fog of the scene counts it once, with the fog of the
/// distance and with the same light. Without fog there is no air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LookAir {
    /// The optical depth for red, green and blue: of the light of the surface,
    /// `exp(-depth)` comes through it. Not below 0.
    pub depth: [f32; 3],
    /// The same where the surface is seen away from the sun, in fog that has a second
    /// colour (REQ-RND-159). `None`: as `depth`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub away: Option<[f32; 3]>,
}

/// How the surfaces that name this look are lit: in bands, with a colour for their shadows.
///
/// The highlight of a surface, the fall of a lamp's light with distance, fog and the air are
/// not changed. Bounced and ambient light stay smooth and take the colours `shade` and `cast`.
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
    /// Whether the surfaces are lit in bands. Without, they are lit as surfaces that name no
    /// look, and the look only says what air they stand for.
    pub bands: bool,
    /// The air that the surfaces stand for, more than their distance says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub air: Option<LookAir>,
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
            bands: true,
            air: None,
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

    /// The row of the table for this look: its bands, if it has any, and its air.
    fn row(&self) -> LookUniform {
        let depth = |[r, g, b]: [f32; 3]| [r.max(0.0), g.max(0.0), b.max(0.0), 0.0];
        let air = self.air.unwrap_or_default();
        // Without bands the row is that of no look, which the shader lights as without one.
        let lit = if self.bands {
            self.banded()
        } else {
            LookUniform::default()
        };
        LookUniform {
            air: depth(air.depth),
            air_away: depth(air.away.unwrap_or(air.depth)),
            ..lit
        }
    }

    /// The row of the bands of this look, without its air.
    fn banded(&self) -> LookUniform {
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
        LookUniform {
            edges: [at0, soft0, at1, soft1],
            low: band(0).extend(1.0).to_array(),
            middle: band(1).extend(self.cast_soft.clamp(0.0, 1.0)).to_array(),
            high: band(2).extend(0.0).to_array(),
            shade: self.shade.max(Vec3::ZERO).extend(0.0).to_array(),
            cast: self.cast.max(Vec3::ZERO).extend(0.0).to_array(),
            air: [0.0; 4],
            air_away: [0.0; 4],
        }
    }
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
    /// Level and tint of the highest band (rgb).
    high: [f32; 4],
    /// The colour of the side turned away from the sun (rgb).
    shade: [f32; 4],
    /// The colour of cast shadows (rgb).
    cast: [f32; 4],
    /// The optical depth of the air that the surface stands for (rgb), REQ-RND-160.
    air: [f32; 4],
    /// The same where it is seen away from the sun (rgb).
    air_away: [f32; 4],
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

    /// The rows of the looks of a scene that have no bands, as bits. Bit 0 is that of the look
    /// of materials that name none: set where the scene chooses none, or one without bands. A
    /// row whose look the scene does not hold is not among them.
    pub fn without_bands(&mut self, looks: &SurfaceLooks) -> u32 {
        let chosen = looks.default_look.as_deref();
        let default = looks.looks.iter().find(|look| Some(&*look.name) == chosen);
        let mut bits = u32::from(default.is_none_or(|look| !look.bands));
        for look in looks.looks.iter().take(MAX_LOOKS) {
            let row = self.row_of(Some(&look.name));
            if row > 0 {
                bits = (bits & !(1 << row)) | (u32::from(!look.bands) << row);
            }
        }
        bits
    }
}

/// The rows that the G-buffer leaves out, as bits (ADR-0218): their pixels are written as
/// those of row 0, with the occlusion of the material as it is, to the last bit. A row is left
/// out when its look has no bands (`without_bands`, from [`LookNames::without_bands`]) and its
/// air does not count, which it does only in fog (`in_fog`) and if it is above 0; and only
/// where row 0 is of that kind too, because the pass that lights all pixels at once reads
/// such a pixel as row 0. A look of bands is never left out (REQ-RND-160).
#[must_use]
pub fn rows_left_out(rows: &LookRows, without_bands: u32, in_fog: bool) -> u32 {
    let says_nothing = |row: usize| {
        let no_air = rows[row].air == [0.0; 4] && rows[row].air_away == [0.0; 4];
        (without_bands >> row) & 1 == 1 && (!in_fog || no_air)
    };
    if !says_nothing(0) {
        return 0;
    }
    let named = (1..=MAX_LOOKS).filter(|row| says_nothing(*row));
    named.fold(0, |bits, row| bits | (1u32 << row))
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

    // REQ-RND-160, criterion 6
    #[test]
    fn req_rnd_160_the_air_of_a_look_stands_in_its_row() {
        assert_eq!(two_edges().row().air, [0.0; 4], "no air by default");
        assert_eq!(two_edges().row().air_away, [0.0; 4]);
        let air = LookAir {
            depth: [0.3, 0.2, -0.1],
            away: None,
        };
        let look = SurfaceLook {
            air: Some(air),
            ..two_edges()
        };
        assert_eq!(look.row().air, [0.3, 0.2, 0.0, 0.0], "no depth below 0");
        assert_eq!(
            look.row().air_away,
            [0.3, 0.2, 0.0, 0.0],
            "as towards the sun"
        );
        assert_eq!(look.row().low[3], 1.0, "its bands stay");
        let two = SurfaceLook {
            air: Some(LookAir {
                away: Some([0.1, 0.1, 0.1]),
                ..air
            }),
            ..two_edges()
        };
        assert_eq!(two.row().air_away, [0.1, 0.1, 0.1, 0.0]);
    }

    // REQ-RND-160, criterion 5
    #[test]
    fn req_rnd_160_a_look_without_bands_has_the_row_of_no_look_and_its_air() {
        let look = SurfaceLook {
            bands: false,
            air: Some(LookAir {
                depth: [0.3, 0.2, 0.1],
                away: None,
            }),
            ..two_edges()
        };
        let row = look.row();
        let empty = LookUniform::default();
        assert_eq!(row.low, empty.low, "the mark of a look is not set");
        assert_eq!(
            (row.edges, row.middle, row.high),
            (empty.edges, empty.middle, empty.high)
        );
        assert_eq!(row.air, [0.3, 0.2, 0.1, 0.0]);
    }

    // REQ-RND-160, criterion 6
    #[test]
    fn req_rnd_160_a_scene_file_names_the_air_and_an_older_look_reads_as_before() {
        let text = r#"{"name":"hill","bands":false,"air":{"depth":[0.4,0.5,0.6]}}"#;
        let read: SurfaceLook = serde_json::from_str(text).expect("the look is read");
        assert!(!read.bands);
        assert_eq!(read.air.expect("its air").depth, [0.4, 0.5, 0.6]);
        let older: SurfaceLook = serde_json::from_str(r#"{"name":"toon"}"#).expect("read");
        assert!(older.bands);
        assert_eq!(older.air, None);
        assert_eq!(older, SurfaceLook::named("toon"));
    }

    /// The rows of `looks` that the G-buffer leaves out, without fog and in it.
    fn left_out(names: &mut LookNames, looks: &SurfaceLooks) -> [u32; 2] {
        let (rows, plain) = (names.rows(looks), names.without_bands(looks));
        [false, true].map(|in_fog| rows_left_out(&rows, plain, in_fog))
    }

    // REQ-RND-160, criterion 5: what keeps the occlusion of a material as it is.
    #[test]
    fn req_rnd_160_a_look_without_bands_is_left_out_while_its_air_does_not_count() {
        let plain = |name: &str, depth: f32| SurfaceLook {
            bands: false,
            air: Some(LookAir {
                depth: [depth, 0.0, 0.0],
                away: None,
            }),
            ..SurfaceLook::named(name)
        };
        let mut looks = SurfaceLooks {
            looks: vec![two_edges(), plain("hill", 0.4), plain("board", 0.0)],
            default_look: None,
        };
        let names = &mut LookNames::default();
        // Row 1 has bands. The air of row 2 counts in fog, row 3 has none.
        assert_eq!(left_out(names, &looks), [0b1100, 0b1000]);
        looks.looks[1].air.as_mut().expect("its air").away = Some([0.0; 3]);
        assert_eq!(left_out(names, &looks)[1], 0b1000, "air towards the sun");
        // A pixel without a row is read as the look of materials that name none.
        looks.default_look = Some("wood".into());
        assert_eq!(left_out(names, &looks), [0, 0], "which has bands here");
        looks.default_look = Some("hill".into());
        assert_eq!(left_out(names, &looks), [0b1100, 0], "and air here");
        looks.default_look = Some("board".into());
        assert_eq!(left_out(names, &looks), [0b1100, 0b1000]);
        // A row whose look the scene does not hold is written as before looks had air.
        looks.looks.pop();
        looks.default_look = None;
        assert_eq!(names.row_of(Some("gone")), 4);
        assert_eq!(left_out(names, &looks), [0b0100, 0]);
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
