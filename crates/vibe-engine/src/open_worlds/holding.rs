//! The time between the handover of a change of scene and its first picture (ADR-0166,
//! amendment of 2026-12-22).
//!
//! After the handover the scene is in the world, but the renderer still copies its assets and
//! has not measured its light that bounces. Until it has, the picture of the scene before
//! stays, no time passes, and the request is loading for the game. This file decides when the
//! wait is over; the renderer keeps the picture and says what is missing.

use std::time::{Duration, Instant};

use vibe_audio::{AudioSource, RainSound, SoundWaits, WindSound};
use vibe_core::ecs::{Commands, Entity, OptionalRes, Query, ResMut, With, Without, World};
use vibe_core::{hold_time, Clock};
use vibe_input::{Gamepads, Keyboard, Mouse, StepsWait, Touches};
use vibe_renderer::SceneBouncedLight;

use super::{SceneHandovers, Staged};
use crate::frame_trace::{self, TraceEvent};
use crate::scenes::{SceneRequest, Scenes};

/// How long a change waits at most for its shaders and the copies of its assets. What is
/// missing then pops in before the eyes of the player, so this is long.
const COPIES_WITHIN: Duration = Duration::from_secs(10);
/// How long a change waits at most for its light after that.
const LIGHT_WITHIN: Duration = Duration::from_secs(2);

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
    /// What the shaders that are not made yet are for, for the log.
    pub shaders: Vec<String>,
    /// How often each probe has been measured since the last change of the scene. `None`
    /// without probes.
    pub rounds: Option<u32>,
}

impl Missing {
    /// The names of the assets, and of what the shaders are for.
    fn names(&self) -> String {
        let shaders = self.shaders.iter().map(|name| format!("shaders of {name}"));
        let names: Vec<String> = self.copies.iter().cloned().chain(shaders).collect();
        names.join(", ")
    }
}

/// The change whose scene is in the world and is not shown yet, or what the game starts with.
pub(crate) struct HeldScene {
    /// The change. `None` before the first picture of a game, which has no request to wait
    /// for: its scene was loaded before the systems of the start ran.
    request: Option<SceneRequest>,
    since: Instant,
    /// When the last copy and the last shader were there.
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
        Self::of(Some(request))
    }

    fn of(request: Option<SceneRequest>) -> Self {
        Self {
            request,
            since: Instant::now(),
            copied: None,
            was_incomplete: false,
            missing: None,
        }
    }

    /// Whether the player has not seen a picture of the game yet.
    pub fn is_first(&self) -> bool {
        self.request.is_none()
    }

    /// Notes what the renderer still needs, after it drew the scene.
    pub fn note(&mut self, missing: Missing) {
        self.was_incomplete |= !missing.copies.is_empty();
        self.missing = Some(missing);
    }

    /// Whether the wait is over at `now`.
    /// Its light has to be measured `rounds` times.
    fn is_ready(&mut self, now: Instant, rounds: u32) -> bool {
        let Some(copied) = self.copied else {
            let missing = self.missing.as_ref();
            if missing.is_some_and(|m| m.copies.is_empty() && m.shaders.is_empty()) {
                self.copied = Some(now);
                return self.has_light(rounds);
            }
            let over = now.duration_since(self.since) >= COPIES_WITHIN;
            if over {
                let missing = missing.map_or_else(|| "no picture was drawn".into(), Missing::names);
                log::warn!(
                    "The scene is shown before all of it is on the GPU, after {} s: {missing}",
                    COPIES_WITHIN.as_secs()
                );
            }
            return over;
        };
        self.has_light(rounds) || now.duration_since(copied) >= LIGHT_WITHIN
    }

    fn has_light(&self, wanted: u32) -> bool {
        let missing = self.missing.as_ref();
        missing.is_some_and(|missing| missing.rounds.is_none_or(|rounds| rounds >= wanted))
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

/// The renderer was made in this frame, and the game has not been seen: its first picture is
/// held as that of a change is, behind an empty one with the menus over it. No time passes
/// from the next frame on.
pub(crate) fn begin_first(world: &mut World) {
    // Only a game looks every frame whether the wait is over.
    if !world.contains_resource::<Scenes>() {
        return;
    }
    if let Some(mut clock) = world.get_resource_mut::<Clock>() {
        clock.hold(true);
    }
    world.insert_resource(StepsWait);
    world.insert_resource(HeldScene::of(None));
}

/// Lets the sounds of a scene that nobody sees yet wait, also one that a system gave an entity
/// of it in this frame. Runs in every frame before the systems of sound.
pub(crate) fn quieten(
    held: OptionalRes<HeldScene>,
    sources: Query<Entity, Unheard<AudioSource>>,
    rain: Query<Entity, Unheard<RainSound>>,
    wind: Query<Entity, Unheard<WindSound>>,
    mut commands: Commands,
) {
    if held.get().is_none() {
        return;
    }
    for entity in sources.iter().chain(rain.iter()).chain(wind.iter()) {
        commands.insert(entity, SoundWaits);
    }
}

/// An entity of a scene that nobody sees yet, with a sound `S` that does not wait.
type Unheard<S> = (With<S>, With<Staged>, Without<SoundWaits>);

/// Takes the input of a frame whose scene nobody sees, after the menus used theirs: the player
/// of the new scene does nothing before they see it.
pub(crate) fn withhold_input(
    held: OptionalRes<HeldScene>,
    mut keyboard: ResMut<Keyboard>,
    mut mouse: ResMut<Mouse>,
    mut touches: ResMut<Touches>,
    mut pads: ResMut<Gamepads>,
) {
    if held.get().is_none() {
        return;
    }
    keyboard.take_all();
    mouse.take_all();
    touches.take_all();
    pads.take_all();
}

/// Shows the held change if it is ready. Runs in every frame after the requests for scenes.
pub(super) fn go_on(world: &mut World) {
    go_on_at(world, Instant::now());
}

fn go_on_at(world: &mut World, now: Instant) {
    let light = world.get_resource::<SceneBouncedLight>();
    let rounds = light.copied().unwrap_or_default().rounds_before_picture;
    let Some(mut held) = world.get_resource_mut::<HeldScene>() else {
        return;
    };
    let request = held.request;
    let was_copied = held.copied.is_some();
    let mut ready = held.is_ready(now, rounds);
    if held.copied.is_some() && !was_copied && held.was_incomplete {
        // The light that was measured is that of a part of the scene: once, from the start.
        held.missing = None;
        ready = false;
        SceneHandovers::count(world);
    }
    let scenes = world.get_resource::<Scenes>();
    // The game removed the scene, or changed to another one in one frame.
    let gone = request.is_some_and(|request| !scenes.is_some_and(|s| s.is_held(request)));
    if !(ready || gone) {
        return;
    }
    world.remove_resource::<HeldScene>();
    if let Some(mut scenes) = world.get_resource_mut::<Scenes>() {
        scenes.hold(None);
    }
    hold_time(world, false);
    let Some(request) = request else {
        world.remove_resource::<StepsWait>();
        release_all(world);
        return;
    };
    if gone {
        unmark(world, request);
    } else {
        show(world, request);
    }
}

/// Lets go of what the player pressed before the first picture. Only a new press counts, in the
/// game and in a recording of it.
fn release_all(world: &mut World) {
    if let Some(mut keyboard) = world.get_resource_mut::<Keyboard>() {
        keyboard.release_all();
    }
    if let Some(mut mouse) = world.get_resource_mut::<Mouse>() {
        mouse.release_all();
    }
    if let Some(mut touches) = world.get_resource_mut::<Touches>() {
        touches.release_all();
    }
    if let Some(mut pads) = world.get_resource_mut::<Gamepads>() {
        pads.release_all();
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
