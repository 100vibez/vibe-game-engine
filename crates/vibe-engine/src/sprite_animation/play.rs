//! Which frame a sprite shows, and the system that writes it.

use std::collections::HashMap;
use std::time::Duration;

use vibe_assets::{AssetId, AssetNames, Assets, FrameList, Sheet, SheetFrame};
use vibe_core::ecs::{
    Active, DetectChanges, DetectChangesMut, Entity, EventWriter, Mut, Query, Res, World,
};
use vibe_core::Time;
use vibe_renderer::{PictureRect, Sprite};

use super::{SpriteAnimation, SpriteAnimationEnded};
use crate::asset_handles::SpriteAnimationAssets;
use crate::asset_loading::{self, Named};

/// What a [`SpriteAnimation`] plays now. It is not part of a scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Playing {
    /// The game asked to start the list again.
    restart: bool,
    /// `None` until the sheet is loaded.
    started: Option<Started>,
}

/// A list that was looked for in its sheet.
#[derive(Clone, Debug, PartialEq)]
struct Started {
    sheet: AssetId,
    list: String,
    /// `None` when the sheet has no such list.
    place: Option<Place>,
}

/// A place in a list. Times are whole nanoseconds, so adding them loses nothing.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    /// The time since the start of the list.
    time: Duration,
    /// When the frame that is shown ends.
    until: Duration,
    frame: usize,
    /// Whether a list that plays once is over.
    ended: bool,
}

impl Playing {
    pub fn restart(&mut self) {
        self.restart = true;
    }

    fn place(&self) -> Option<&Place> {
        self.started.as_ref()?.place.as_ref()
    }

    pub fn frame(&self) -> Option<usize> {
        self.place().map(|place| place.frame)
    }

    pub fn has_ended(&self) -> bool {
        self.place().is_some_and(|place| place.ended)
    }
}

impl Place {
    fn start_of(list: &FrameList) -> Self {
        Self {
            time: Duration::ZERO,
            until: list.end_of(0).unwrap_or_default(),
            frame: 0,
            ended: false,
        }
    }

    /// Whether the frame that is shown stays the same, so that the list is not needed.
    fn stays(&self, step: Duration, looped: bool) -> bool {
        let is_over = self.time.saturating_add(step) >= self.until;
        step.is_zero() || (self.ended && !looped) || (!self.ended && !is_over)
    }

    /// Goes on by `step`, over as many frames and repetitions as it takes.
    fn advance(&mut self, step: Duration, looped: bool, list: &FrameList) {
        let length = list.length();
        self.time = self.time.saturating_add(step);
        self.ended = !looped && self.time >= length;
        if self.ended {
            self.time = length;
        } else if self.time >= length {
            self.time = remainder(self.time, length);
        }
        self.frame = list.frame_at(self.time);
        self.until = list.end_of(self.frame).unwrap_or(length);
    }
}

/// What is left of `time` after as many whole `length`s as it has. `length` is above 0.
fn remainder(time: Duration, length: Duration) -> Duration {
    let nanos = time.as_nanos() % length.as_nanos();
    let second = Duration::from_secs(1).as_nanos();
    let (seconds, rest) = (nanos / second, nanos % second);
    let seconds = u64::try_from(seconds).unwrap_or_default();
    Duration::from_secs(seconds) + Duration::from_nanos(u64::try_from(rest).unwrap_or_default())
}

impl SpriteAnimation {
    /// Whether another list than the one that plays was asked for, or the same from its start.
    fn is_other(&self, sheet: AssetId) -> bool {
        let same = |started: &Started| started.sheet == sheet && started.list == self.list;
        self.playing.restart || !self.playing.started.as_ref().is_some_and(same)
    }

    /// How far the list goes in a frame of this length.
    fn step(&self, frame: Duration) -> Duration {
        if self.paused || !self.speed.is_finite() || self.speed <= 0.0 {
            return Duration::ZERO;
        }
        if self.speed == 1.0 {
            return frame;
        }
        let seconds = frame.as_secs_f64() * f64::from(self.speed);
        Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX)
    }

    /// Looks for the list in its sheet, and starts it.
    fn start(&mut self, entity: Entity, id: AssetId, sheet: &Sheet) {
        let place = sheet.list(&self.list).map(Place::start_of);
        if place.is_none() && !self.list.is_empty() {
            log::warn!(
                "The sprite of entity {entity:?} plays nothing: the sheet '{}' has no list '{}'",
                self.sheet,
                self.list
            );
        }
        self.playing = Playing {
            restart: false,
            started: Some(Started {
                sheet: id,
                list: self.list.clone(),
                place,
            }),
        };
    }
}

/// Goes on by `frame` with the list of one sprite, and writes the sprite where it differs from
/// the frame of the list. Returns the name of the list if it ended now.
fn play(
    entity: Entity,
    (mut animation, mut sprite): (Mut<'_, SpriteAnimation>, Mut<'_, Sprite>),
    id: AssetId,
    sheets: &Assets<Sheet>,
    frame: Duration,
) -> Option<String> {
    let changed = animation.is_changed() || animation.playing.started.is_none();
    // What plays is the engine's own note in the component: a game that asks for changed
    // components is not told of it.
    let animation = animation.bypass_change_detection();
    if changed && animation.is_other(id) {
        let Some(sheet) = sheets.get_by_id(id) else {
            animation.playing.started = None;
            return None;
        };
        animation.start(entity, id, sheet);
        show(&mut sprite, sheet, animation);
        return None;
    }
    let (step, looped) = (animation.step(frame), animation.looped);
    let place = animation.playing.started.as_mut()?.place.as_mut()?;
    let stays = place.stays(step, looped);
    if stays && !place.ended {
        place.time = place.time.saturating_add(step);
    }
    // A game that wrote the sprite gets the frame of the list back.
    if stays && !sprite.is_changed() {
        return None;
    }
    let sheet = sheets.get_by_id(id)?;
    let had_ended = place.ended;
    if let Some(list) = sheet.list(&animation.list).filter(|_| !stays) {
        place.advance(step, looped, list);
    }
    let ended = place.ended && !had_ended;
    show(&mut sprite, sheet, animation);
    ended.then(|| animation.list.clone())
}

/// Writes what differs, so that a sprite that shows the same part is not a changed sprite.
fn show(sprite: &mut Mut<'_, Sprite>, sheet: &Sheet, animation: &SpriteAnimation) {
    let list = sheet.list(&animation.list);
    let frame = animation.frame();
    let Some(frame) = list.zip(frame).and_then(|(list, at)| list.frames().get(at)) else {
        return;
    };
    let SheetFrame { rect, .. } = *frame;
    let rect = Some(PictureRect::from(rect));
    if sprite.rect != rect {
        sprite.rect = rect;
    }
    if sprite.picture.as_deref() != Some(sheet.picture()) {
        sprite.picture = Some(sheet.picture().to_owned());
    }
}

/// A sprite that plays, with the handle of its sheet.
type PlayingSprite<'a> = (
    Entity,
    &'a mut SpriteAnimation,
    &'a mut Sprite,
    &'a SpriteAnimationAssets,
);

/// Gives every sprite with a [`SpriteAnimation`] the frame of its list.
///
/// A sprite whose frame stays the same costs an addition and a comparison, and is not written.
pub(crate) fn play_sprites(
    time: Res<Time>,
    sheets: Res<Assets<Sheet>>,
    mut sprites: Query<PlayingSprite<'static>, Active>,
    mut ended: EventWriter<SpriteAnimationEnded>,
) {
    for (entity, animation, sprite, assets) in &mut sprites {
        let (sprite, sheet) = ((animation, sprite), assets.sheet().id());
        if let Some(list) = play(entity, sprite, sheet, &sheets, time.delta()) {
            ended.send(SpriteAnimationEnded { entity, list });
        }
    }
}

/// Loads the sheets of a world that has no systems, as the scene of an editor is one, and puts
/// on each sprite the first frame of its list. Nothing plays there. Returns the sheets.
pub(crate) fn show_first_frames(world: &mut World) -> Vec<Named> {
    let mut query = world.query_filtered::<(Entity, &SpriteAnimation), Active>();
    if query.iter(world).next().is_none() {
        return Vec::new();
    }
    let mut names = world.remove_resource::<AssetNames>().unwrap_or_default();
    let mut known: HashMap<&str, AssetId> = HashMap::new();
    let mut sprites = Vec::new();
    for (entity, animation) in query.iter(world) {
        let sheet = animation.sheet.as_str();
        if !sheet.trim().is_empty() {
            let id = known.entry(sheet);
            let id = *id.or_insert_with(|| names.handle::<Sheet>(sheet).id());
            sprites.push((entity, id));
        }
    }
    let wanted: Vec<Named> = known.into_values().map(Named::Sheet).collect();
    world.insert_resource(names);
    asset_loading::load(world, &wanted);
    let sheets = world.remove_resource::<Assets<Sheet>>().unwrap_or_default();
    let mut query = world.query_filtered::<(&mut SpriteAnimation, &mut Sprite), Active>();
    for (entity, id) in sprites {
        if let Some(sprite) = query.get_mut(world, entity) {
            play(entity, sprite, id, &sheets, Duration::ZERO);
        }
    }
    world.insert_resource(sheets);
    wanted
}
