//! Which scene a setting in the world is of, and what the program had set before it
//! (REQ-SCENE-025, criterion 8).
//!
//! A scene that does not carry a setting shall look the same whichever scene came before it.
//! So when a scene is loaded, each setting whose scene has left the world goes back to what
//! the program itself had set, or goes when it had set none.

use vibe_core::ecs::{Resource, World};
use vibe_renderer::fog::FogSettings;
use vibe_renderer::{AmbientLight, SceneBloom, SceneFilm, SceneGrade};
use vibe_scene::{SceneHandle, SceneSpawner};

use crate::open_worlds::{WorldRequest, Worlds};

/// Whose settings are put into the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsOf {
    /// A scene that was spawned.
    Scene(SceneHandle),
    /// The always loaded part of an open world.
    World(WorldRequest),
}

/// Beside the setting `T` in the world: whose it is, and the value before the first scene
/// that set it.
struct Held<T> {
    of: SettingsOf,
    before: Option<T>,
}
vibe_core::resource!(<T> Held<T>);

/// Puts a setting of a scene into the world.
pub(super) fn put<T: Resource>(world: &mut World, setting: T, of: SettingsOf) {
    let before = match world.remove_resource::<Held<T>>() {
        Some(held) => held.before,
        None => world.remove_resource::<T>(),
    };
    world.insert_resource(setting);
    world.insert_resource(Held { of, before });
}

/// Takes a setting out of the world: what the program had set takes its place, if it had set
/// one.
pub(super) fn take_back<T: Resource>(world: &mut World) {
    let held = world.remove_resource::<Held<T>>();
    match held.and_then(|held| held.before) {
        Some(before) => world.insert_resource(before),
        None => {
            world.remove_resource::<T>();
        }
    }
}

/// The worlds that are open, for [`take_back_settings`]. Not while the worlds do their work:
/// they are out of the world then, and know it themselves.
pub(crate) fn open_worlds(world: &World) -> Vec<WorldRequest> {
    let worlds = world.get_resource::<Worlds>();
    worlds.map_or_else(Vec::new, Worlds::open_requests)
}

/// Takes back every setting of a scene that is not in the world any more, and of a world that
/// is not among those that are `open`.
pub(crate) fn take_back_settings(world: &mut World, open: &[WorldRequest]) {
    take_back_left::<AmbientLight>(world, open);
    take_back_left::<FogSettings>(world, open);
    take_back_left::<SceneBloom>(world, open);
    take_back_left::<SceneGrade>(world, open);
    take_back_left::<SceneFilm>(world, open);
}

fn take_back_left<T: Resource>(world: &mut World, open: &[WorldRequest]) {
    let Some(held) = world.get_resource::<Held<T>>() else {
        return;
    };
    let stays = match held.of {
        SettingsOf::Scene(scene) => SceneSpawner::entities(world, scene).is_ok(),
        SettingsOf::World(request) => open.contains(&request),
    };
    if !stays {
        take_back::<T>(world);
    }
}
