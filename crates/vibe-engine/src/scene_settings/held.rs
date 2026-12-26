//! Whose the settings in the world are, and what the program had set before them
//! (REQ-SCENE-025, criterion 8).
//!
//! A scene that does not carry a setting shall look the same whichever scene came before it.
//! So when a scene is loaded, each setting whose scene has left the world goes back: to that
//! of another scene that stays, else to what the program itself had set, or it goes when the
//! program had set none.
//!
//! A load only puts its settings ([`put`]) and says that it was one ([`note_load`]).
//! [`settle`] does the rest, once, after the scenes and the worlds have done their requests.
//! So it does not matter in which order a system asked for them.

use std::any::TypeId;

use vibe_core::ecs::{Resource, World};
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

impl SettingsOf {
    /// Whether the scene or the world is still there. A world that is being closed is not, and
    /// neither is a scene of `leaving`.
    fn stays(self, world: &World, leaving: &[SceneHandle]) -> bool {
        match self {
            Self::Scene(scene) => !leaving.contains(&scene) && is_spawned(world, scene),
            Self::World(request) => {
                let worlds = world.get_resource::<Worlds>();
                debug_assert!(
                    worlds.is_some(),
                    "the worlds are at work: settle after them"
                );
                worlds.is_some_and(|worlds| worlds.is_open(request))
            }
        }
    }
}

fn is_spawned(world: &World, scene: SceneHandle) -> bool {
    SceneSpawner::entities(world, scene).is_ok()
}

/// Beside the setting `T` in the world: whose it is, and what it took the place of.
struct Held<T> {
    of: SettingsOf,
    /// Those that put the setting before and may still be there, the latest last, each with
    /// its value.
    under: Vec<(SettingsOf, T)>,
    /// The value that was there when nothing held the setting: that of the program.
    before: Option<T>,
}
vibe_core::resource!(<T> Held<T>);

/// What happened to the scenes and worlds.
#[derive(Default)]
struct Changes {
    /// Whether a scene or a world was loaded since the last call of [`settle`].
    loaded: bool,
    /// The scenes that are removed unit by unit, and still have units.
    leaving: Vec<SceneHandle>,
}

/// Settles one setting.
type Settle = fn(&mut World, &Changes);

/// The settings that a scene has put into this world: the one list of them, filled by [`put`].
#[derive(Default)]
struct HeldSettings {
    settings: Vec<(TypeId, Settle)>,
    changes: Changes,
}
vibe_core::resource!(HeldSettings);

/// Puts a setting of a scene into the world. What was put last is in force.
pub(super) fn put<T: Resource>(world: &mut World, setting: T, of: SettingsOf) {
    note_setting::<T>(world);
    let shown = world.remove_resource::<T>();
    let held = match world.remove_resource::<Held<T>>() {
        None => Held {
            of,
            under: Vec::new(),
            before: shown,
        },
        Some(mut held) => {
            held.under.extend(shown.map(|value| (held.of, value)));
            held.under.retain(|(other, _)| *other != of);
            Held { of, ..held }
        }
    };
    world.insert_resource(setting);
    world.insert_resource(held);
}

/// Adds `T` to the list, once.
fn note_setting<T: Resource>(world: &mut World) {
    let mut list = world.remove_resource::<HeldSettings>().unwrap_or_default();
    let id = TypeId::of::<T>();
    if list.settings.iter().all(|(known, _)| *known != id) {
        list.settings.push((id, settle_one::<T>));
    }
    world.insert_resource(list);
}

/// Notes that a scene or a world was loaded, with a setting or without one.
pub(super) fn note_load(world: &mut World) {
    if let Some(mut list) = world.get_resource_mut::<HeldSettings>() {
        list.changes.loaded = true;
    }
}

/// Notes that a scene is being removed unit by unit. Its settings are those of a scene that
/// has left from now on, however long its last unit takes.
pub(crate) fn note_leaving(world: &mut World, scene: SceneHandle) {
    if let Some(mut list) = world.get_resource_mut::<HeldSettings>() {
        list.changes.leaving.push(scene);
    }
}

/// Takes the setting `T` of one scene back, as when that scene never had it.
pub(super) fn take_back<T: Resource>(world: &mut World, of: SettingsOf) {
    let Some(mut held) = world.remove_resource::<Held<T>>() else {
        return;
    };
    held.under.retain(|(other, _)| *other != of);
    if held.of == of {
        fall_back(world, held);
    } else {
        world.insert_resource(held);
    }
}

/// Puts the value of the latest that is left in force, else that of the program.
fn fall_back<T: Resource>(world: &mut World, mut held: Held<T>) {
    if let Some((of, value)) = held.under.pop() {
        world.insert_resource(value);
        world.insert_resource(Held { of, ..held });
    } else if let Some(before) = held.before {
        world.insert_resource(before);
    } else {
        world.remove_resource::<T>();
    }
}

/// Brings the settings in line with the scenes and worlds that are there now. A setting of one
/// that has left goes back to that of the latest that stays. When none that stays has it, it
/// goes back to what the program had set if something was loaded since the last call, and
/// stays if not: so no default is seen between a removal and a load in a later frame.
pub(crate) fn settle(world: &mut World) {
    let Some(mut list) = world.remove_resource::<HeldSettings>() else {
        return;
    };
    for (_, settle) in &list.settings {
        settle(world, &list.changes);
    }
    list.changes.loaded = false;
    let leaving = &mut list.changes.leaving;
    leaving.retain(|scene| is_spawned(world, *scene));
    world.insert_resource(list);
}

fn settle_one<T: Resource>(world: &mut World, changes: &Changes) {
    let Changes { loaded, leaving } = changes;
    let held = world.get_resource::<Held<T>>();
    if !held.is_some_and(|held| *loaded || !held.under.is_empty()) {
        return;
    }
    let Some(mut held) = world.remove_resource::<Held<T>>() else {
        return;
    };
    held.under.retain(|(of, _)| of.stays(world, leaving));
    let is_left = *loaded || !held.under.is_empty();
    if is_left && !held.of.stays(world, leaving) {
        fall_back(world, held);
    } else {
        world.insert_resource(held);
    }
}

/// The number of settings in the list.
#[cfg(test)]
pub(super) fn count(world: &World) -> usize {
    let list = world.get_resource::<HeldSettings>();
    list.map_or(0, |list| list.settings.len())
}
