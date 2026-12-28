//! The track in the colours of its kit, where the kit is there.
//!
//! The deck kit of the game has one picture and a table that says which part of the picture
//! lies on which band of the cut across the track (`section.json`). The ground of the track
//! does not change with it: a lap is driven on the same triangles, dressed or grey.

pub mod rails;
pub mod start;

use std::path::Path;

use serde_json::Value;
use vibe_engine::assets::road::{Band, Road, Section, SectionPoint, SweepOptions};
use vibe_engine::assets::{ModelMaterial, ModelTexture};

use crate::{kit, track};

/// The name of the deck kit in the folder of the kits.
const KIT: &str = "deck";

/// The lanes of the picture of the deck where the machine is a small one, in metres. The
/// ground keeps its lanes of a metre.
const WIDE_LANES: f64 = 4.0;

/// How the bands of the deck kit lie across the track, and where on its picture each is.
#[derive(Debug, Clone, PartialEq)]
pub struct Cut {
    /// The picture repeats every so many metres along the track.
    pub every: f64,
    /// The deck from one scallop band to the other: where on the picture its left side is
    /// and where its right one.
    pub deck: [f64; 2],
    /// The width of the scallop band inside each edge, and its picture from the deck out.
    pub scallop: (f64, [f64; 2]),
    /// The width of the strip outside each edge, and its picture from the edge out.
    pub runoff: (f64, [f64; 2]),
    /// The picture of the binding at the side of the deck, from its top down.
    pub binding: [f64; 2],
    /// How far the binding goes down from the deck, in metres: a height below it.
    pub drop: f64,
}

impl Cut {
    /// Reads the table of a deck kit.
    ///
    /// # Errors
    ///
    /// When the text is not such a table. The message names what is missing.
    pub fn read(text: &str) -> Result<Self, String> {
        let table: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let bands = table["bands"].as_array().ok_or("no bands")?;
        let band = |is_it: &dyn Fn(&Value) -> bool, name: &str| {
            let found = bands.iter().find(|band| is_it(band));
            found.ok_or_else(|| format!("no band of the {name}"))
        };
        let pair = |band: &Value, field: &str| {
            let numbers = band[field]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            match (numbers.len(), numbers.first(), numbers.last()) {
                (2, Some(Value::Number(first)), Some(Value::Number(last))) => first
                    .as_f64()
                    .zip(last.as_f64())
                    .map(<[f64; 2]>::from)
                    .ok_or_else(|| format!("no {field}")),
                _ => Err(format!("no {field}")),
            }
        };
        let width = |band: &Value| band["width"].as_f64().ok_or("a width is not a number");
        let deck = band(&|band| !band["u_left_to_right"].is_null(), "deck")?;
        let is_scallop = |band: &Value| band["kind"] == "deck" && !band["u_out"].is_null();
        let scallop = band(&is_scallop, "scallops")?;
        let runoff = band(&|band| band["kind"] == "runoff", "runoff")?;
        let binding = band(&|band| band["kind"] == "fascia", "binding")?;
        let every = table["repeat"]["station_m"].as_f64();
        Ok(Self {
            every: every.filter(|every| *every > 0.0).ok_or("no repeat")?,
            deck: pair(deck, "u_left_to_right")?,
            scallop: (width(scallop)?, pair(scallop, "u_out")?),
            runoff: (width(runoff)?, pair(runoff, "u_out")?),
            binding: pair(binding, "u_down")?,
            drop: pair(binding, "height")?[1],
        })
    }

    /// The cut across the dressed track. Its ground is that of [`track::section`], band for
    /// band; the deck, the scallops and the strips beside them are drawn with their parts of
    /// the picture. The rail is drawn as the wall that it is for a kart, in the binding of
    /// the deck: this is the cut where no posts and ropes of a rail kit stand there.
    #[must_use]
    pub fn section(&self) -> Section {
        self.beside(None)
    }

    /// The same cut beside rails that stand on a ledge: `ledge` is how far outside an edge
    /// of the road the ledge begins and how wide it is. The wall is then touched and not
    /// seen, as the kit has it: what a person sees there are the posts and the ropes, on a
    /// ledge in the red of the binding, and the binding that goes down from its far side.
    #[must_use]
    pub fn beside_rails(&self, ledge: (f64, f64)) -> Section {
        self.beside(Some(ledge))
    }

    fn beside(&self, ledge: Option<(f64, f64)>) -> Section {
        let [top, bottom] = self.binding;
        let mut section = Section::default();
        for mut band in track::section().bands {
            if band.surface == track::surface::RAIL && ledge.is_none() {
                band.material = 0;
                band.picture = Some((top, bottom));
            } else {
                band = band.unseen();
            }
            section = section.with(band);
        }
        if let Some((from, wide)) = ledge {
            let seen = |points: [SectionPoint; 2], picture: (f64, f64)| {
                Band::new(points.to_vec())
                    .textured(picture.0, picture.1)
                    .untouched()
            };
            let (to, down) = (from + wide, self.drop);
            // The binding has a dark piping at its top and its bottom, and its red between.
            let red = f64::midpoint(top, bottom);
            let (left, right) = (SectionPoint::left, SectionPoint::right);
            section = section
                .with(seen([left(to, down), left(to, 0.0)], (bottom, top)))
                .with(seen([left(to, 0.0), left(from, 0.0)], (red, red)))
                .with(seen([right(from, 0.0), right(to, 0.0)], (red, red)))
                .with(seen([right(to, 0.0), right(to, down)], (top, bottom)));
        }
        self.flat(section)
    }

    /// Adds the flat bands of the kit to a cut: runoff, scallops and deck.
    fn flat(&self, section: Section) -> Section {
        let (scallop, [scallop_in, scallop_out]) = self.scallop;
        let (runoff, [runoff_in, runoff_out]) = self.runoff;
        let flat = |from, to, picture: (f64, f64)| {
            Band::new(vec![from, to])
                .textured(picture.0, picture.1)
                .untouched()
        };
        let left = |out| SectionPoint::left(out, 0.0);
        let right = |out| SectionPoint::right(out, 0.0);
        section
            .with(flat(left(runoff), left(0.0), (runoff_out, runoff_in)))
            .with(flat(left(0.0), left(-scallop), (scallop_out, scallop_in)))
            .with(flat(
                left(-scallop),
                right(-scallop),
                (self.deck[0], self.deck[1]),
            ))
            .with(flat(right(-scallop), right(0.0), (scallop_in, scallop_out)))
            .with(flat(right(0.0), right(runoff), (runoff_in, runoff_out)))
    }
}

/// How fine the picture of the track is, by the tier of the kit that is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Detail {
    /// Metres between two rows of the picture.
    pub rows: f64,
    /// The width of a lane of the picture. `None`: the lanes of the ground, a metre.
    pub lanes: Option<f64>,
}

impl Detail {
    /// The detail of a tier: `low` is for a small machine, as a phone of some years.
    #[must_use]
    pub fn of(tier: &str) -> Self {
        if tier == "low" {
            Self {
                rows: 2.0,
                lanes: Some(WIDE_LANES),
            }
        } else {
            Self {
                rows: 1.0,
                lanes: None,
            }
        }
    }
}

/// What is swept along the road for the track, and what its picture is made of.
pub struct Plan {
    /// The cut across the track.
    pub section: Section,
    /// The rows of the picture and of the ground, and how a picture lies along the road.
    pub options: SweepOptions,
    /// The width of a lane of the picture where it has lanes of its own. `None`: the
    /// picture has the lanes of the ground.
    pub picture_lanes: Option<f64>,
    /// The materials of the picture, by the number that a band names.
    pub materials: Vec<ModelMaterial>,
    /// The pictures that the materials name.
    pub textures: Vec<ModelTexture>,
}

/// The deck kit as it is drawn: its cut, and its pictures as they are in their files.
pub struct Deck {
    /// The kit and its tier, as `deck-5/mid`.
    pub name: String,
    /// The cut across the track.
    pub cut: Cut,
    /// How fine the track is drawn.
    pub detail: Detail,
    /// The picture of the colours.
    pub colour: Vec<u8>,
    /// The picture of the small slopes of the cloth.
    pub normal: Option<Vec<u8>>,
}

impl Deck {
    /// Reads the newest deck kit of a folder of kits, in a tier.
    ///
    /// # Errors
    ///
    /// When there is no such kit, when its table or its list is not one, and when a picture
    /// is not a picture. The message says which.
    pub fn find(folder: &Path, tier: &str) -> Result<Self, String> {
        let kit = kit::newest(folder, KIT).ok_or(format!("no kit {KIT}-<number>"))?;
        let text = |file: &Path| {
            std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))
        };
        let home = folder.join(&kit);
        let cut = Cut::read(&text(&home.join("section.json"))?)?;
        let (colour, normal) = pictures(&home.join(tier), "section")?;
        Ok(Self {
            name: format!("{kit}/{tier}"),
            cut,
            detail: Detail::of(tier),
            colour,
            normal,
        })
    }

    /// The dressed track on a road: the cut of the kit, the rows of the tier, the ground as
    /// ever, and a picture that meets itself at the start line.
    #[must_use]
    pub fn plan(&self, road: &Road, rails: Option<&rails::Rails>) -> Plan {
        let (material, textures) = self.material();
        Plan {
            section: self.cut.beside(rails.map(|rails| rails.ledge)),
            options: SweepOptions::new(self.detail.rows, track::GROUND_ROWS)
                .with_picture_every(road.picture_length_near(self.cut.every)),
            picture_lanes: self.detail.lanes,
            materials: vec![material],
            textures,
        }
    }

    /// The one material of the dressed track, with its pictures: cloth, which does not
    /// shine.
    fn material(&self) -> (ModelMaterial, Vec<ModelTexture>) {
        material(&self.colour, self.normal.as_deref())
    }
}

/// The pictures of a part of a kit, as the list of a tier names them: the colours, and the
/// small slopes of the surface where the part has them. `home` is the folder of the tier.
///
/// # Errors
///
/// When the list is not one or names no picture of the colours, and when a picture is not
/// a picture. The message says which.
pub fn pictures(home: &Path, part: &str) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let file = home.join("parts.json");
    let list =
        std::fs::read_to_string(&file).map_err(|why| format!("{}: {why}", file.display()))?;
    let list: Value = serde_json::from_str(&list).map_err(|error| error.to_string())?;
    let picture = |field: &str| {
        let name = list["parts"][part][field].as_str()?;
        let is_inside = !name.contains(['/', '\\']) && !name.contains("..");
        is_inside.then(|| home.join(name))
    };
    let read = |file: std::path::PathBuf| {
        let bytes = std::fs::read(&file).unwrap_or_default();
        // A checkout without Git LFS has a pointer in the place of a picture.
        let why = "is not a picture; without Git LFS it is a pointer, see games/README.md";
        let is_picture = bytes.starts_with(b"\x89PNG");
        is_picture
            .then_some(bytes)
            .ok_or(format!("{} {why}", file.display()))
    };
    let colour = picture("colour").ok_or("the list names no picture of the colours")?;
    Ok((read(colour)?, picture("normal").map(read).transpose()?))
}

/// A material with the pictures of a part of a kit, for a model that is made here.
#[must_use]
pub fn material(colour: &[u8], normal: Option<&[u8]>) -> (ModelMaterial, Vec<ModelTexture>) {
    let texture = |(index, data): (usize, &[u8])| ModelTexture {
        name: None,
        data: data.to_vec(),
        mime_type: Some("image/png".into()),
        path: None,
        image_index: index,
    };
    let material = ModelMaterial {
        base_color: [1.0; 4],
        metallic: 0.0,
        roughness: 1.0,
        base_color_texture_index: Some(0),
        normal_texture_index: normal.map(|_| 1),
        ..ModelMaterial::default()
    };
    let pictures = std::iter::once(colour).chain(normal);
    (material, pictures.enumerate().map(texture).collect())
}

/// The deck kit that the track is dressed with, where there is one.
///
/// With it, the rails that the kit names, where they are placed beside the track, and the
/// start, where its arch is placed at the line.
pub struct Dressed(
    pub Option<Deck>,
    pub Option<rails::Rails>,
    pub Option<start::Start>,
);
vibe_engine::resource!(Dressed);

/// The deck kit of the folder of the kits, in the tier that the environment names. Without
/// a folder the track is grey and nothing is said; with one, the program says what it found.
#[must_use]
pub fn asked() -> Dressed {
    let Some(folder) = kit::folder() else {
        return Dressed(None, None, None);
    };
    let deck = Deck::find(&folder, &kit::tier());
    match &deck {
        Ok(deck) => log::info!("the track is dressed with the kit {}", deck.name),
        Err(why) => log::warn!("no deck kit, the track is grey: {why}"),
    }
    Dressed(deck.ok(), None, None)
}

#[cfg(test)]
mod tests;
