//! The ground of a scene from a folder of tiles (REQ-RND-161, REQ-PHYS-046, REQ-ASSET-045).
//!
//! An entity with [`Terrain`] names the folder. The engine reads it once, draws it, and
//! makes the colliders that bodies, wheels and characters stand on: one for each spacing
//! of the posts, with the cells cut out where a finer spacing has the ground.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use vibe_assets::{AssetReader, AssetRoot};
use vibe_core::ecs::{Entity, World};
use vibe_core::{App, Phase, Plugin};
use vibe_renderer::terrain::TerrainData;

mod ground;
mod read;

/// The ground of a scene: a grid of heights at several spacings, in a folder of tiles.
///
/// The terrain lies where its header puts it in the world; the place of the entity is not
/// read. A scene draws one terrain: of several, the one of the entity that was made first.
///
/// A scene file gives an entity the component as `"Terrain": { "folder": "ground/weir" }`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terrain {
    /// The folder of the terrain among the assets of the project.
    pub folder: String,
    /// Which posts of the finest spacing the collider has: every one (1, and 0), every second
    /// (2) or every fourth (4). What bodies meet is then the same on every device, whatever
    /// its settings draw: this is a choice of the game, not a level of quality.
    pub collider_step: u32,
}
vibe_core::component!(Terrain);

impl Terrain {
    /// The terrain in a folder among the assets of the project.
    #[must_use]
    pub fn new(folder: impl Into<String>) -> Self {
        Self {
            folder: folder.into(),
            collider_step: 1,
        }
    }

    /// The same with a collider of every `step`th post of the finest spacing: 1, 2 or 4.
    #[must_use]
    pub fn with_collider_step(mut self, step: u32) -> Self {
        self.collider_step = step;
        self
    }
}

/// What was made of a [`Terrain`].
struct Made {
    /// The terrain as it was named when this was made.
    of: Terrain,
    /// `None`: the folder could not be read. It is not tried again until it is named anew.
    data: Option<Arc<TerrainData>>,
    /// The entities of its colliders.
    grounds: Vec<Entity>,
}

/// The terrains of the world that were read.
#[derive(Default)]
pub(crate) struct Terrains(HashMap<Entity, Made>);
vibe_core::resource!(Terrains);

impl Terrains {
    /// The terrain to draw: of those that were read, that of the entity made first.
    pub(crate) fn drawn(world: &World) -> Option<Arc<TerrainData>> {
        let made = &world.get_resource::<Self>()?.0;
        let first = made.iter().filter(|(_, made)| made.data.is_some());
        let (_, made) = first.min_by_key(|(entity, _)| **entity)?;
        made.data.clone()
    }
}

/// Adds the system that reads the terrains of the world and makes their colliders. It runs
/// in the phase `Derive`. [`DefaultPlugins`](crate::DefaultPlugins) adds it.
pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().init_resource::<Terrains>();
        app.add_system_in(Phase::Derive, follow);
    }

    fn name(&self) -> &'static str {
        "TerrainPlugin"
    }
}

/// Reads the terrains that are new or name another folder, with their colliders, and takes
/// away what was made of those that are gone. Also for a world without systems, as the view
/// of the editor is one.
pub(crate) fn follow(world: &mut World) {
    let mut query = world.query::<(Entity, &Terrain)>();
    let named: HashMap<Entity, Terrain> = query
        .iter(world)
        .map(|(entity, terrain)| (entity, terrain.clone()))
        .collect();
    let mut terrains = world.remove_resource::<Terrains>().unwrap_or_default();
    let is_current = |entity: &Entity, made: &Made| named.get(entity) == Some(&made.of);
    let gone: Vec<Entity> = terrains
        .0
        .iter()
        .filter(|(entity, made)| !is_current(entity, made))
        .map(|(entity, _)| *entity)
        .collect();
    for entity in gone {
        let made = terrains.0.remove(&entity);
        for ground in made.into_iter().flat_map(|made| made.grounds) {
            world.despawn(ground);
        }
    }
    for (entity, of) in named {
        if terrains.0.contains_key(&entity) {
            continue;
        }
        let data = read_folder(world, &of.folder);
        let step = of.collider_step;
        let grounds = data.as_ref().map(|data| ground::spawn(world, data, step));
        terrains.0.insert(
            entity,
            Made {
                of,
                data: data.map(Arc::new),
                grounds: grounds.unwrap_or_default(),
            },
        );
    }
    world.insert_resource(terrains);
}

/// The terrain in a folder among the assets of the world, or `None` with the reason in
/// the log.
fn read_folder(world: &World, folder: &str) -> Option<TerrainData> {
    let root = world.get_resource::<AssetRoot>().cloned();
    let root = root.unwrap_or_default();
    let reader = world.get_resource::<AssetReader>().cloned();
    let reader = reader.unwrap_or_default();
    let folder = folder.trim_end_matches('/');
    let terrain = vibe_assets::terrain::Terrain::read_with(|file| {
        let name = format!("{folder}/{}", file.to_string_lossy());
        reader
            .read(root.file_of(&name))
            .map_err(|err| err.to_string())
    });
    match terrain.map(|terrain| read::for_renderer(&terrain)) {
        Ok(data) if data.is_whole() => Some(data),
        Ok(_) => {
            log::error!("The terrain {folder} is not drawn: a map does not fit its tiles.");
            None
        }
        Err(reason) => {
            log::error!("The terrain {folder} is not drawn: {reason}");
            None
        }
    }
}
