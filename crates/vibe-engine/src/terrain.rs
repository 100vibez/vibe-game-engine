//! The ground of a scene from a folder of tiles (REQ-RND-161, REQ-PHYS-046, REQ-ASSET-045).
//!
//! An entity with [`Terrain`] names the folder. The engine reads it once, draws it, and
//! makes the colliders that bodies, wheels and characters stand on: one for each spacing
//! of the posts, with the cells cut out where a finer spacing has the ground.
//!
//! The terrains are followed at the start of a frame, before the steps of physics: a
//! terrain that is named, named anew or gone before an update is in the world of physics,
//! or out of it, in that update, and what is drawn in a frame is what is stood on in it.

use std::collections::HashMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use vibe_assets::{AssetReader, AssetRoot};
use vibe_core::ecs::{Commands, Entity, OptionalRes, Query, ResMut, SystemOrder, World};
use vibe_core::{App, Phase, Plugin, Transform, WindowInput};
use vibe_physics::Collider;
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
/// in the phase `Input`, after the scenes that are asked for in the frame are there and
/// before the steps of physics, which so have the ground of the frame.
/// [`DefaultPlugins`](crate::DefaultPlugins) adds it.
pub struct TerrainPlugin;

impl Plugin for TerrainPlugin {
    fn build(&self, app: &mut App) {
        app.world_mut().init_resource::<Terrains>();
        // The scenes of a game are made after `WindowInput` and before `MenuControls`.
        let follow = follow_in_frame
            .after(WindowInput)
            .after(crate::ui::MenuControls)
            .after(crate::ui::MenuInput);
        app.add_system_in(Phase::Input, follow);
    }

    fn name(&self) -> &'static str {
        "TerrainPlugin"
    }
}

impl Terrains {
    /// Forgets what was made of the terrains that are not among `named` as they were made,
    /// and gives the entities of their colliders.
    fn forget(&mut self, named: &HashMap<Entity, Terrain>) -> Vec<Entity> {
        let is_current = |entity: &Entity, made: &Made| named.get(entity) == Some(&made.of);
        let gone: Vec<Entity> = self
            .0
            .iter()
            .filter(|(entity, made)| !is_current(entity, made))
            .map(|(entity, _)| *entity)
            .collect();
        let made = gone.into_iter().filter_map(|entity| self.0.remove(&entity));
        made.flat_map(|made| made.grounds).collect()
    }

    /// Reads the terrains among `named` that nothing was made of yet, and has `spawn` make
    /// an entity of each of their colliders.
    fn read_new(
        &mut self,
        named: HashMap<Entity, Terrain>,
        assets: (Option<&AssetReader>, Option<&AssetRoot>),
        mut spawn: impl FnMut((Transform, Collider)) -> Entity,
    ) {
        for (entity, of) in named {
            if self.0.contains_key(&entity) {
                continue;
            }
            let data = read_folder(assets, &of.folder);
            let colliders = data
                .iter()
                .flat_map(|data| ground::colliders(data, of.collider_step));
            let grounds = colliders.map(&mut spawn).collect();
            let data = data.map(Arc::new);
            self.0.insert(entity, Made { of, data, grounds });
        }
    }
}

/// Reads the terrains that are new or name another folder, with their colliders, and takes
/// away what was made of those that are gone. It changes nothing but its own record and,
/// by commands, the entities of its colliders. The commands are done when the phase ends,
/// so the steps of physics of the same frame have the colliders, or have them no more. In a
/// frame without a step the queries of physics have the ground from before it.
fn follow_in_frame(
    named: Query<(Entity, &Terrain)>,
    mut terrains: ResMut<Terrains>,
    reader: OptionalRes<AssetReader>,
    root: OptionalRes<AssetRoot>,
    mut commands: Commands,
) {
    let named: HashMap<Entity, Terrain> = named
        .iter()
        .map(|(entity, terrain)| (entity, terrain.clone()))
        .collect();
    for ground in terrains.forget(&named) {
        commands.despawn(ground);
    }
    let assets = (reader.get(), root.get());
    terrains.read_new(named, assets, |parts| commands.spawn(parts));
}

/// The same for a world without systems, as the view of the editor is one.
pub(crate) fn follow(world: &mut World) {
    let mut query = world.query::<(Entity, &Terrain)>();
    let named: HashMap<Entity, Terrain> = query
        .iter(world)
        .map(|(entity, terrain)| (entity, terrain.clone()))
        .collect();
    let mut terrains = world.remove_resource::<Terrains>().unwrap_or_default();
    for ground in terrains.forget(&named) {
        world.despawn(ground);
    }
    let reader = world.get_resource::<AssetReader>().cloned();
    let root = world.get_resource::<AssetRoot>().cloned();
    let assets = (reader.as_ref(), root.as_ref());
    terrains.read_new(named, assets, |parts| world.spawn(parts));
    world.insert_resource(terrains);
}

/// The terrain in a folder among the assets, or `None` with the reason in the log.
fn read_folder(
    (reader, root): (Option<&AssetReader>, Option<&AssetRoot>),
    folder: &str,
) -> Option<TerrainData> {
    let root = root.cloned().unwrap_or_default();
    let reader = reader.cloned().unwrap_or_default();
    let folder = folder.trim_end_matches('/');
    let terrain = vibe_assets::terrain::Terrain::read_with(|file| {
        let name = format!("{folder}/{}", file.to_string_lossy());
        reader
            .read(root.file_of(&name))
            .map_err(|err| err.to_string())
    });
    let data = terrain.map(|terrain| read::for_renderer(&terrain));
    match data.map(|data| (data.fault(), data)) {
        Ok((None, data)) => Some(data),
        Ok((Some(fault), _)) => {
            log::error!("The terrain {folder} is not drawn: {fault}.");
            None
        }
        Err(reason) => {
            log::error!("The terrain {folder} is not drawn: {reason}");
            None
        }
    }
}
