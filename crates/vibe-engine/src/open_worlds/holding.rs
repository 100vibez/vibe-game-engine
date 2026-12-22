//! The time between the handover of a change of scene and its first picture (ADR-0166,
//! amendment of 2026-12-22).
//!
//! After the handover the scene is in the world, but the renderer still copies its assets and
//! has not measured its light that bounces. Until it has, the picture of the scene before
//! stays, no time passes, and the request is loading for the game. This file decides when the
//! wait is over; the renderer keeps the picture and says what is missing.

use std::time::{Duration, Instant};

use vibe_audio::{AudioSource, RainSound, SoundWaits, WindSound};
use vibe_core::ecs::{Entity, OptionalRes, ResMut, With, Without, World};
use vibe_core::hold_time;
use vibe_input::{Keyboard, Mouse, Touches};

use super::{SceneHandovers, Staged};
use crate::frame_trace::{self, TraceEvent};
use crate::scenes::{SceneRequest, Scenes};

/// How long a change waits at most for the copies of its assets. What is missing then pops in
/// before the eyes of the player, so this is long.
const COPIES_WITHIN: Duration = Duration::from_secs(10);
/// How long a change waits at most for its light after that.
const LIGHT_WITHIN: Duration = Duration::from_secs(2);
/// How often each probe is measured before the scene is shown. In the demo's levels the light
/// changes little after that (issue #1259).
const ROUNDS: u32 = 15;

/// There is a renderer that can keep the picture of a scene while another one is prepared.
/// Without this resource a change is shown at its handover.
pub(crate) struct KeepsPictures;
vibe_core::resource!(KeepsPictures);

/// The picture of this frame may be the last one of a scene that a change replaces, so the
/// renderer keeps it. The wish is there in each frame from the last unit of the change on, so
/// that a frame that the window does not take leaves the picture before it.
pub(crate) struct PictureWanted;
vibe_core::resource!(PictureWanted);

/// What the renderer still needs for the scene that it draws unseen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Missing {
    /// The assets whose copies are not there, by name, for the log.
    pub copies: Vec<String>,
    /// How often each probe has been measured since the last change of the scene. `None`
    /// without probes.
    pub rounds: Option<u32>,
}

/// The change whose scene is in the world and is not shown yet.
pub(crate) struct HeldScene {
    request: SceneRequest,
    since: Instant,
    /// When the last copy was there.
    copied: Option<Instant>,
    /// Whether the renderer drew the scene without some of its assets.
    was_incomplete: bool,
    /// What the renderer said after its last picture of the scene, if it drew one.
    missing: Option<Missing>,
}
vibe_core::resource!(HeldScene);

impl HeldScene {
    /// The change of `request`, held from now on.
    pub fn new(request: SceneRequest) -> Self {
        Self {
            request,
            since: Instant::now(),
            copied: None,
            was_incomplete: false,
            missing: None,
        }
    }

    /// Notes what the renderer still needs, after it drew the scene.
    pub fn note(&mut self, missing: Missing) {
        self.was_incomplete |= !missing.copies.is_empty();
        self.missing = Some(missing);
    }

    /// Whether the wait is over at `now`.
    fn is_ready(&mut self, now: Instant) -> bool {
        let Some(copied) = self.copied else {
            let copies = self.missing.as_ref().map(|missing| &missing.copies);
            if copies.is_some_and(Vec::is_empty) {
                self.copied = Some(now);
                return self.has_light();
            }
            let over = now.duration_since(self.since) >= COPIES_WITHIN;
            if over {
                let copies = copies.map_or_else(|| "no picture was drawn".into(), |c| c.join(", "));
                log::warn!(
                    "The scene is shown before its assets are on the GPU, after {} s: {copies}",
                    COPIES_WITHIN.as_secs()
                );
            }
            return over;
        };
        self.has_light() || now.duration_since(copied) >= LIGHT_WITHIN
    }

    fn has_light(&self) -> bool {
        let missing = self.missing.as_ref();
        missing.is_some_and(|missing| missing.rounds.is_none_or(|rounds| rounds >= ROUNDS))
    }
}

/// Asks the renderer to keep the picture of this frame.
pub(super) fn want_picture(world: &mut World) {
    if world.contains_resource::<KeepsPictures>() {
        world.insert_resource(PictureWanted);
    }
}

/// A change was handed over: it is held until its picture is ready, or shown at once without
/// a renderer.
pub(super) fn begin(world: &mut World, request: SceneRequest) {
    world.remove_resource::<PictureWanted>();
    if !world.contains_resource::<KeepsPictures>() {
        show(world, request);
        return;
    }
    if let Some(mut scenes) = world.get_resource_mut::<Scenes>() {
        scenes.hold(Some(request));
    }
    hold_time(world, true);
    world.insert_resource(HeldScene::new(request));
}

/// Lets the sounds of a scene that nobody sees yet wait, also one that a system gave an entity
/// of it in this frame. Runs in every frame before the systems of sound.
pub(crate) fn quieten(world: &mut World) {
    if !world.contains_resource::<HeldScene>() {
        return;
    }
    let mut query = world.query_filtered::<(
        Entity,
        Option<&AudioSource>,
        Option<&RainSound>,
        Option<&WindSound>,
    ), (With<Staged>, Without<SoundWaits>)>();
    let sounds = query
        .iter(world)
        .filter(|(_, source, rain, wind)| source.is_some() || rain.is_some() || wind.is_some());
    let sounds: Vec<Entity> = sounds.map(|(entity, ..)| entity).collect();
    for entity in sounds {
        world.insert(entity, SoundWaits);
    }
}

/// Takes the input of a frame whose scene nobody sees, after the menus used theirs: the player
/// of the new scene does nothing before they see it.
pub(crate) fn withhold_input(
    held: OptionalRes<HeldScene>,
    mut keyboard: ResMut<Keyboard>,
    mut mouse: ResMut<Mouse>,
    mut touches: ResMut<Touches>,
) {
    if held.get().is_none() {
        return;
    }
    keyboard.take_all();
    mouse.take_all();
    touches.take_all();
}

/// Shows the held change if it is ready. Runs in every frame after the requests for scenes.
pub(super) fn go_on(world: &mut World) {
    go_on_at(world, Instant::now());
}

fn go_on_at(world: &mut World, now: Instant) {
    let Some(mut held) = world.get_resource_mut::<HeldScene>() else {
        return;
    };
    let request = held.request;
    let was_copied = held.copied.is_some();
    let mut ready = held.is_ready(now);
    if held.copied.is_some() && !was_copied && held.was_incomplete {
        // The light that was measured is that of a part of the scene: once, from the start.
        held.missing = None;
        ready = false;
        SceneHandovers::count(world);
    }
    let scenes = world.get_resource::<Scenes>();
    // The game removed the scene, or changed to another one in one frame.
    let gone = !scenes.is_some_and(|scenes| scenes.is_held(request));
    if !(ready || gone) {
        return;
    }
    world.remove_resource::<HeldScene>();
    if let Some(mut scenes) = world.get_resource_mut::<Scenes>() {
        scenes.hold(None);
    }
    hold_time(world, false);
    if gone {
        unmark(world, request);
    } else {
        show(world, request);
    }
}

/// The picture of this frame is the first of the change.
fn show(world: &mut World, request: SceneRequest) {
    unmark(world, request);
    frame_trace::note(world, TraceEvent::Shown(request));
}

/// Takes the marks of the change from its entities, and from those that the game marked.
fn unmark(world: &mut World, request: SceneRequest) {
    let mut query = world.query::<(Entity, &Staged)>();
    let marked = query.iter(world).filter(|(_, staged)| staged.0 == request);
    let marked: Vec<Entity> = marked.map(|(entity, _)| entity).collect();
    for entity in marked {
        world.remove::<Staged>(entity);
        world.remove::<SoundWaits>(entity);
    }
}

#[cfg(test)]
mod tests;
