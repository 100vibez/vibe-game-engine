//! The start of the lap from its kit: the arch with its lamps over the line, and the marks
//! of the grid on the deck before it.
//!
//! The arch is placed, as the rigid thing that it is. The marks are laid: every corner of
//! their mesh goes to its own place on the road, so the paint follows the bend and the
//! bank of the road and lies 4 mm over what is drawn of it.

use std::path::Path;

use glam::Vec3;
use uuid::Uuid;
use vibe_engine::assets::road::{Band, DrawnMesh, Road, SectionPoint, SweepOptions};
use vibe_engine::assets::{read_model, AssetReader, AssetRoot};
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneSpawner;

use crate::kit::{self, Kit};
use crate::survey::Site;

/// The name of the kit, before its number.
const KIT: &str = "grid";
/// The role of a lamp of the arch, and of the marks on the deck.
const LAMP: &str = "lamp";
const PAINT: &str = "grid";

/// The start of the lap, as its kit has it.
#[derive(Debug, Clone)]
pub struct Start {
    /// The kit and its tier, as `grid-6/mid`.
    pub name: String,
    /// The parts that are placed at the line: the arch, its crown and its lamps.
    pub placed: Kit,
    /// The marks on the deck, as [`Road::lay`] reads a mesh: metres to the right of the
    /// middle of the road, over it, and back from the line.
    pub paint: DrawnMesh,
    /// The picture of the colours of the marks, and that of their small slopes.
    pub pictures: (Vec<u8>, Option<Vec<u8>>),
}

impl Start {
    /// Reads the newest grid kit of a folder of kits, in a tier.
    ///
    /// # Errors
    ///
    /// When there is no such kit, when its list is not one, and when a model or a picture
    /// of it is not what it should be. The message says which.
    pub fn find(folder: &Path, tier: &str) -> Result<Self, String> {
        let kit = kit::newest(folder, KIT).ok_or(format!("no kit {KIT}-<number>"))?;
        let home = folder.join(&kit).join(tier);
        let list = home.join("parts.json");
        let list = std::fs::read_to_string(&list)
            .map_err(|error| format!("{}: {error}", list.display()))?;
        let parts = Kit::read(&list).map_err(|error| error.to_string())?;
        let paint = parts.parts.iter().find(|part| part.role == PAINT);
        let paint = home.join(&paint.ok_or("the grid kit has no marks")?.file);
        for part in &parts.parts {
            let file = home.join(&part.file);
            if !kit::is_model(&file) {
                let why = "is not a model; without Git LFS it is a pointer, see games/README.md";
                return Err(format!("{} {why}", file.display()));
            }
        }
        Ok(Self {
            name: format!("{kit}/{tier}"),
            placed: at_the_line(parts),
            paint: marks(&paint)?,
            pictures: super::pictures(&home, PAINT)?,
        })
    }

    /// The marks on a road, before its start line: laid on what is drawn of the deck with
    /// these options, from edge to edge.
    #[must_use]
    pub fn laid(&self, road: &Road, options: &SweepOptions) -> DrawnMesh {
        let deck = Band::new(vec![
            SectionPoint::left(0.0, 0.0),
            SectionPoint::right(0.0, 0.0),
        ]);
        road.lay(&self.paint, 0.0, &deck, options)
    }
}

/// The parts of a grid kit that are placed at the line, with the lamps where the sheet of
/// the start has them.
///
/// The marks are left out: they are laid. And the lamps change places: the kit numbers
/// its four places from the driver's right to the left, and the sheet has the lamps in
/// that order from the left to the right, so that the last one, the green one, is at the
/// driver's right. Only the lamps move; the case that they sit in is as the kit has it.
#[must_use]
pub fn at_the_line(mut kit: Kit) -> Kit {
    kit.parts.retain(|part| part.role != PAINT);
    let lamps = || kit.parts.iter().filter(|part| part.role == LAMP);
    let mut names: Vec<String> = lamps().map(|part| part.name.clone()).collect();
    names.sort();
    // A kit has +X at the driver's left: the place furthest to the left comes first.
    let mut places: Vec<Vec3> = lamps().map(|part| part.pivot).collect();
    places.sort_by(|a, b| b.x.total_cmp(&a.x));
    for (name, place) in names.iter().zip(places) {
        let lamp = kit.parts.iter_mut().find(|part| &part.name == name);
        if let Some(lamp) = lamp {
            lamp.pivot = place;
        }
    }
    kit
}

/// A point or a direction of a kit as [`Road::lay`] reads a mesh. A kit has +X at the
/// driver's left and +Z ahead; a mesh to lay has +X at the right and -Z ahead. That is
/// half a turn about the up axis, and no mirror.
#[must_use]
pub fn to_lay([x, y, z]: [f32; 3]) -> [f32; 3] {
    [-x, y, -z]
}

/// Reads the mesh of the marks from its model file, as [`Road::lay`] reads a mesh.
fn marks(file: &Path) -> Result<DrawnMesh, String> {
    let reader = AssetReader::new(|file: &Path| std::fs::read(file));
    let model = read_model(&reader, file).map_err(|error| error.to_string())?;
    let mut marks = DrawnMesh::default();
    for part in model.meshes.iter().flat_map(|mesh| &mesh.parts) {
        let first = marks.positions.len() as u32;
        let corners = part.positions.len();
        let normals = part.normals.clone();
        let uvs = part.uvs.clone();
        marks
            .positions
            .extend(part.positions.iter().map(|at| to_lay(*at)));
        let normals = normals.unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; corners]);
        marks.normals.extend(normals.into_iter().map(to_lay));
        marks
            .uvs
            .extend(uvs.unwrap_or_else(|| vec![[0.0; 2]; corners]));
        let indices = part.indices.clone();
        let indices = indices.unwrap_or_else(|| (0..corners as u32).collect());
        marks
            .indices
            .extend(indices.into_iter().map(|index| first + index));
    }
    if marks.indices.is_empty() {
        return Err(format!("{} has no triangles", file.display()));
    }
    Ok(marks)
}

/// Places the arch of the start at the line of a road. `folder` is the folder of the kits,
/// which the models are read from.
///
/// # Errors
///
/// When the engine does not place the scene.
pub fn place(app: &mut App, folder: &Path, start: &Start, road: &Road) -> Result<(), String> {
    let scene = start.placed.scene(&start.name).scene;
    app.insert_resource(AssetRoot::new(folder));
    // The arch stands upright, whatever the bank of the road at the line.
    let at_the_line = Site::at(road, 0.0).transform();
    SceneSpawner::spawn_instance(app.world_mut(), &scene, Uuid::new_v4(), at_the_line)
        .map_err(|error| error.to_string())?;
    Ok(())
}

/// Places the start that the kits have, where they are there, and gives it for its marks
/// to be laid when the track is made. Without it the line has no arch and no marks.
pub fn asked(app: &mut App, road: &Road) -> Option<Start> {
    let folder = kit::folder()?;
    let found = Start::find(&folder, &kit::tier()).and_then(|start| {
        place(app, &folder, &start, road)?;
        Ok(start)
    });
    match found {
        Ok(start) => {
            log::info!("the start is the kit {}", start.name);
            Some(start)
        }
        Err(why) => {
            log::warn!("no arch and no marks at the start: {why}");
            None
        }
    }
}

#[cfg(test)]
mod tests;
