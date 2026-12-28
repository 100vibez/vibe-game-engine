//! The rails of the track from their kit: a post and a tie every 2 m of each edge, and a
//! rope from each post to the next.
//!
//! The rule is in the table of the deck kit, `rail-section.json`; the models are those of
//! the rail kit that the table names. Every post, tie and rope is an entity with the model
//! of the kit, so the engine draws all posts together, all ties together and all ropes
//! together. Nothing here collides: for a kart the rail is the wall of the grey track.

use std::path::Path;

use glam::DVec3;
use serde_json::Value;
use uuid::Uuid;
use vibe_engine::assets::road::{Road, RoadFrame, SectionPoint};
use vibe_engine::assets::AssetRoot;
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument, SceneSpawner};

use crate::kit::{self, Kit};
use crate::survey::Site;
use crate::track;

/// The names of the entities of the rails are made into their ids with this.
const IDS: Uuid = Uuid::from_u128(0x6b61_7274_2d72_6169_6c73_2d69_6473_0001);

/// The two sides of the road: to the left of its middle and to the right.
pub const SIDES: [f64; 2] = [-1.0, 1.0];

/// The rule of the rails, and the models that it is made with.
#[derive(Debug, Clone, PartialEq)]
pub struct Rails {
    /// The kit and its tier, as `rail-3/mid`.
    pub name: String,
    /// How far outside an edge of the road the wall of the rail begins, and how wide the
    /// ledge is that it stands on.
    pub ledge: (f64, f64),
    /// How far outside an edge the posts stand.
    pub axis: f64,
    /// How far apart the posts are along the edge. A rope is made for a bay of this length.
    pub pitch: f64,
    /// The two posts beside a start line: how far before and after the line they stand,
    /// along their own line and seen from above, and how far from the middle of the road
    /// that line is. The bay between them has no post on the line.
    pub at_start: Option<(f64, f64)>,
    /// The models of a post, of the tie on it and of the rope from it, under the folder of
    /// the kits.
    pub models: [String; 3],
}

impl Rails {
    /// Reads the rule from the rail table of a deck kit, and the names of the models from
    /// the list of the parts of the rail kit in a tier.
    ///
    /// # Errors
    ///
    /// When the table or the list is not one. The message says what is missing.
    pub fn read(table: &str, list: &str, tier: &str) -> Result<Self, String> {
        let table: Value = serde_json::from_str(table).map_err(|error| error.to_string())?;
        let decor = &table["decor"];
        let number = |value: &Value, name: &str| value.as_f64().ok_or(format!("no {name}"));
        let archive = decor["archive"].as_str().ok_or("no archive of the rail")?;
        let kit = archive.strip_suffix("-shared.zip").unwrap_or(archive);
        if kit.contains(['/', '\\']) || kit.contains("..") {
            return Err(format!("the rail kit {kit} is not a folder of the kits"));
        }
        let parts = Kit::read(list).map_err(|error| error.to_string())?;
        let model = |index: usize| {
            let name = decor["repeat"][index].as_str().ok_or("no repeat")?;
            let part = parts.parts.iter().find(|part| part.name == name);
            let part = part.ok_or(format!("the rail kit has no part {name}"))?;
            Ok::<_, String>(format!("{kit}/{tier}/{}", part.file))
        };
        let start = &decor["startOverride"];
        let at_start = start["stations"][1]
            .as_f64()
            .zip(start["axisAbsR"].as_f64());
        Ok(Self {
            name: format!("{kit}/{tier}"),
            ledge: (
                number(&table["offsetFromEdge"], "offsetFromEdge")?,
                number(&table["width"], "width")?,
            ),
            axis: number(&decor["axisOffsetFromEdge"], "axisOffsetFromEdge")?,
            pitch: number(&decor["periodAtEdge"], "periodAtEdge")?,
            at_start,
            models: [model(0)?, model(1)?, model(2)?],
        })
    }

    /// Reads the rails that a deck kit names, in a tier: `deck` is the folder of the deck
    /// kit in the folder of the kits.
    ///
    /// # Errors
    ///
    /// When a file is missing or is not what it should be. The message names it.
    pub fn find(folder: &Path, deck: &str, tier: &str) -> Result<Self, String> {
        let text = |file: &Path| {
            std::fs::read_to_string(file).map_err(|error| format!("{}: {error}", file.display()))
        };
        let table: String = text(&folder.join(deck).join("rail-section.json"))?;
        let archive: Value = serde_json::from_str(&table).map_err(|error| error.to_string())?;
        let archive = archive["decor"]["archive"].as_str().unwrap_or_default();
        let kit = archive.strip_suffix("-shared.zip").unwrap_or(archive);
        let list = text(&folder.join(kit).join(tier).join("parts.json"))?;
        let rails = Self::read(&table, &list, tier)?;
        for model in &rails.models {
            let file = folder.join(model);
            if !kit::is_model(&file) {
                let why = "is not a model; without Git LFS it is a pointer, see games/README.md";
                return Err(format!("{} {why}", file.display()));
            }
        }
        Ok(rails)
    }

    /// The posts of one side of a road, in the order of travel: the road at each of them,
    /// with forward along the line of the posts.
    ///
    /// On a closed road the posts go from the one after the start line around to the one
    /// before it, and those two stand where the rule has them: the bay between them is
    /// over the line, with no post on it. Where the road bends at the line, the two posts
    /// of the left rail are not opposite those of the right one. `free` are the stations of this side where a bay
    /// is asked for with its middle there, so that no post stands beside that place: its
    /// two posts are half a bay before and after it along the line of the posts. Between
    /// such bays the posts are the same way apart, as near to the pitch as a whole number
    /// of bays allows.
    ///
    /// A road that is open, and a rule without a bay at the start, have their posts from
    /// the start on at the pitch, and no free bays.
    #[must_use]
    pub fn posts(&self, road: &Road, side: f64, free: &[f64]) -> Vec<RoadFrame> {
        let axis = self.line(side);
        let Some((beside, from_the_middle)) = self.at_start.filter(|_| road.line.is_closed())
        else {
            return road.along_edge(&axis, self.pitch, 0.0).frames;
        };
        // The stations of the two posts of each bay of its own, the one at the start first.
        let at = SectionPoint::centre(side * from_the_middle, 0.0);
        let start = [-beside, beside].map(|way| along(road, &at, 0.0, way, Measure::FromAbove));
        let mut own = vec![start];
        let mut free = free.to_vec();
        free.sort_by(f64::total_cmp);
        own.extend(free.iter().map(|middle| {
            [-0.5, 0.5].map(|bays| along(road, &axis, *middle, bays * self.pitch, Measure::Along))
        }));
        let mut posts = Vec::new();
        for (index, [_, from]) in own.iter().enumerate() {
            let [to, _] = own[(index + 1) % own.len()];
            let run = road.along_edge_between(&axis, self.pitch, *from, to);
            posts.extend(run.frames);
        }
        let at = road.along_edge_between(&at, 2.0 * beside, start[0], start[1]);
        if let ([before, after], Some(last)) = (at.frames.as_slice(), posts.len().checked_sub(1)) {
            posts[0] = *after;
            posts[last] = *before;
        }
        posts
    }

    /// The line of the posts of a side, as a point of the cut across the road.
    fn line(&self, side: f64) -> SectionPoint {
        if side < 0.0 {
            SectionPoint::left(self.axis, 0.0)
        } else {
            SectionPoint::right(self.axis, 0.0)
        }
    }

    /// The scene of the rails of a road: for each post of each side an entity with the
    /// post, one with its tie, and one with the rope to the next post. `free` are the
    /// places where a bay has its middle, each a station and a side: [`Self::posts`].
    #[must_use]
    pub fn scene(&self, road: &Road, free: &[(f64, f64)]) -> SceneDocument {
        let mut scene = SceneDocument::new(&self.name);
        for side in SIDES {
            let here = free.iter().filter(|(_, of)| *of == side);
            let here: Vec<f64> = here.map(|(station, _)| *station).collect();
            let posts = self.posts(road, side, &here);
            // The last post of an open road has no rope from it.
            let ropes = posts.len() - usize::from(!road.line.is_closed() && !posts.is_empty());
            let bays = posts.iter().enumerate().flat_map(|(index, here)| {
                let next = (index < ropes).then(|| &posts[(index + 1) % posts.len()]);
                let named = move |part: &str| format!("rail {side:+} {index} {part}");
                let parts = self.bay(here, next);
                parts.map(move |(part, model, place)| placed(&named(part), model, place))
            });
            for part in bays.collect::<Vec<_>>() {
                scene.add_entity(part);
            }
        }
        scene
    }

    /// The parts of one bay: the post, the tie on it, and the rope to the next post where
    /// there is one. Each with its name, its model and its place.
    fn bay(
        &self,
        post: &RoadFrame,
        next: Option<&RoadFrame>,
    ) -> impl Iterator<Item = (&'static str, &str, Transform)> {
        let [post_model, tie, rope] = &self.models;
        let stands = Site(*post).transform();
        let hangs = next.map(|next| ("rope", rope.as_str(), rope_between(post, next, self.pitch)));
        [
            ("post", post_model.as_str(), stands),
            ("tie", tie.as_str(), stands),
        ]
        .into_iter()
        .chain(hangs)
    }
}

/// How a way along a line beside a road is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// Along the line as it climbs and falls.
    Along,
    /// On a plan of the road, seen from above.
    FromAbove,
}

/// The station at which a line beside the road is `way` metres from where it is at `from`:
/// after it for a way above zero, before it for one below. For a way of a metre or two,
/// where straight is as long as along the line to a tenth of a millimetre.
#[must_use]
pub fn along(road: &Road, line: &SectionPoint, from: f64, way: f64, measure: Measure) -> f64 {
    let length = road.line.length();
    let place = |station: f64| {
        let frame = road.frame(station);
        let (right, up) = line.across(road.width.around(station, length));
        let place = frame.centre + frame.right * right + frame.up * up;
        match measure {
            Measure::Along => place,
            Measure::FromAbove => place * DVec3::new(1.0, 0.0, 1.0),
        }
    };
    let start = place(from);
    // On the inside of the tightest bend a metre of the rail is two of the road.
    let (mut near, mut far) = (from, from + 4.0 * way);
    for _ in 0..48 {
        let middle = f64::midpoint(near, far);
        if place(middle).distance(start) < way.abs() {
            near = middle;
        } else {
            far = middle;
        }
    }
    f64::midpoint(near, far)
}

/// An entity that shows a model of a kit at a place.
fn placed(name: &str, model: &str, place: Transform) -> EntityData {
    let mesh = ComponentData::from_value(&Mesh::asset(model)).expect("a mesh is plain data");
    EntityData::with_id(Uuid::new_v5(&IDS, name.as_bytes()), name)
        .with_transform(place)
        .with_component("Mesh", mesh)
}

/// Where the rope hangs that goes from one post to the next: from the first post straight
/// towards the second, as long as they are apart. Its model is made for a bay of `pitch`
/// metres along +Z, and is stretched or shortened along the rope only.
fn rope_between(from: &RoadFrame, to: &RoadFrame, pitch: f64) -> Transform {
    let along = to.centre - from.centre;
    let length = along.length();
    let forward = along / length;
    let right = forward.cross(from.up + to.up).normalize();
    let frame = RoadFrame {
        centre: from.centre,
        forward,
        right,
        up: right.cross(forward),
    };
    let stretch = DVec3::new(1.0, 1.0, length / pitch);
    Site(frame).transform().with_scale(stretch.as_vec3())
}

/// Places the rails of a road in the world of a game. `folder` is the folder of the kits,
/// which the models are read from.
///
/// # Errors
///
/// When the engine does not place the scene.
pub fn place(app: &mut App, folder: &Path, rails: &Rails, road: &Road) -> Result<usize, String> {
    let scene = rails.scene(road, &track::FREE_BAYS);
    app.insert_resource(AssetRoot::new(folder));
    let placed = Transform::default();
    SceneSpawner::spawn_instance(app.world_mut(), &scene, Uuid::new_v4(), placed)
        .map_err(|error| error.to_string())?;
    Ok(scene.entity_count())
}

/// Places the rails that a deck kit names, where the kits are there. Without them the
/// track keeps the wall that it has without a rail kit, and is driven as ever.
pub fn asked(app: &mut App, deck: Option<&super::Deck>, road: &Road) -> Option<Rails> {
    let (deck, folder) = deck.zip(kit::folder())?;
    let deck = deck.name.split('/').next().unwrap_or_default();
    let placed = Rails::find(&folder, deck, &kit::tier()).and_then(|rails| {
        let count = place(app, &folder, &rails, road)?;
        Ok((rails, count))
    });
    match placed {
        Ok((rails, count)) => {
            let name = &rails.name;
            log::info!("the rails are the kit {name}: {count} posts, ties and ropes");
            Some(rails)
        }
        Err(why) => {
            log::warn!("no rails beside the track: {why}");
            None
        }
    }
}

#[cfg(test)]
mod tests;
