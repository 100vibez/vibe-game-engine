//! The sprites, as they are read from the world.

use std::collections::{HashMap, HashSet};

use glam::Mat4;
use vibe_assets::{AssetId, AssetNames, AssetRoot, Sheet};
use vibe_core::ecs::{Active, Entity, World};
use vibe_core::GlobalTransform;
use vibe_renderer::{Sprite, SpriteRow};

use super::super::asset_paths;
use super::parallax::LayerShifts;
use super::{between_steps, with_names, DrawnPlaces};
use crate::asset_loading::{Named, Stores};
use crate::sprite_animation::SpriteAnimation;

/// The visible sprites of a frame, in no order.
#[derive(Clone, Debug, Default)]
pub(crate) struct ExtractedSprites {
    pub sprites: Vec<SpriteToDraw>,
    /// The pictures that the sprites and the layers of tile maps show, each once.
    pub pictures: Vec<PictureOfSprites>,
    /// The layers of tile maps, which the pass of the sprites draws.
    pub layers: Vec<super::tiles::LayerToDraw>,
}

/// A visible sprite.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SpriteToDraw {
    pub entity: Entity,
    pub row: SpriteRow,
    /// Its picture in [`ExtractedSprites::pictures`]. `None` for a sprite without one.
    pub picture: Option<u32>,
}

/// A picture that a sprite names.
#[derive(Clone, Debug)]
pub(crate) struct PictureOfSprites {
    pub id: AssetId,
    /// Its file under the asset root.
    pub file: String,
}

/// What is kept from frame to frame, so that a sprite costs no more than its row. A world
/// without a sprite has none.
#[derive(Default)]
struct KnownSprites {
    /// The pictures of the frame before, by the names that the sprites give them.
    pictures: HashMap<String, PictureOfSprites>,
    /// The sprites that were not drawn because of a number that means nothing.
    wrong: HashSet<Entity>,
    /// How many sprites were drawn, so that the list of the next frame is made as large at
    /// once.
    count: usize,
}
vibe_core::resource!(KnownSprites);

/// Finds the place of a picture in the list of the frame by its name.
struct Pictures<'a> {
    root: &'a AssetRoot,
    names: &'a mut AssetNames,
    before: HashMap<String, PictureOfSprites>,
    places: HashMap<String, u32>,
    list: Vec<PictureOfSprites>,
    /// The place of each picture in the list. Two names can be spellings of one path.
    by_id: HashMap<AssetId, u32>,
    /// The last names and their places: most sprites show one of a few pictures.
    recent: Vec<(String, u32)>,
}

/// How many names [`Pictures::recent`] holds.
const RECENT: usize = 8;

impl<'a> Pictures<'a> {
    fn new(
        root: &'a AssetRoot,
        names: &'a mut AssetNames,
        before: HashMap<String, PictureOfSprites>,
    ) -> Self {
        Self {
            root,
            names,
            before,
            places: HashMap::new(),
            list: Vec::new(),
            by_id: HashMap::new(),
            recent: Vec::with_capacity(RECENT),
        }
    }

    fn place_of(&mut self, name: &str) -> u32 {
        if let Some((_, place)) = self.recent.iter().find(|(known, _)| known == name) {
            return *place;
        }
        let place = match self.places.get(name) {
            Some(place) => *place,
            None => self.add(name),
        };
        if self.recent.len() == RECENT {
            self.recent.remove(0);
        }
        self.recent.push((name.to_owned(), place));
        place
    }

    fn add(&mut self, name: &str) -> u32 {
        let known = self.before.remove_entry(name);
        let (name, picture) = known.unwrap_or_else(|| {
            let picture = PictureOfSprites {
                id: asset_paths::texture_id(self.names, name),
                file: self.root.file_of(name),
            };
            (name.to_owned(), picture)
        });
        let next = self.list.len() as u32;
        let place = *self.by_id.entry(picture.id).or_insert(next);
        if place == next {
            self.list.push(picture);
        }
        self.places.insert(name, place);
        place
    }
}

/// Takes the sprites of a frame one by one.
struct Reader<'a> {
    pictures: Pictures<'a>,
    sprites: Vec<SpriteToDraw>,
    wrong_before: HashSet<Entity>,
    wrong: HashSet<Entity>,
}

impl Reader<'_> {
    /// Takes a sprite at its place. One that cannot be drawn is left out, with a warning when
    /// that starts.
    fn add(&mut self, entity: Entity, sprite: &Sprite, place: &Mat4) {
        let row = match SpriteRow::new(sprite, place) {
            Ok(row) => row,
            Err(reason) => {
                if !self.wrong_before.contains(&entity) {
                    log::warn!("The sprite of entity {entity:?} is not drawn: {reason}");
                }
                self.wrong.insert(entity);
                return;
            }
        };
        let picture = sprite.picture.as_deref();
        self.sprites.push(SpriteToDraw {
            entity,
            row,
            picture: picture.map(|name| self.pictures.place_of(name)),
        });
    }

    fn finish(self) -> (ExtractedSprites, KnownSprites) {
        let pictures = self.pictures.list;
        let by_name = self.pictures.places.into_iter();
        let by_name = by_name.map(|(name, place)| (name, pictures[place as usize].clone()));
        let known = KnownSprites {
            pictures: by_name.collect(),
            wrong: self.wrong,
            count: self.sprites.len(),
        };
        let sprites = self.sprites;
        let layers = Vec::new();
        let extracted = ExtractedSprites {
            sprites,
            pictures,
            layers,
        };
        (extracted, known)
    }
}

/// Whether a sprite gets its picture from a sheet that is not loaded yet. It is not drawn
/// until then, as one whose picture is not loaded.
fn waits_for_sheet(
    sprite: &Sprite,
    animation: Option<&SpriteAnimation>,
    (names, stores): (&mut AssetNames, Stores<'_>),
) -> bool {
    let Some(animation) = animation.filter(|_| sprite.picture.is_none()) else {
        return false;
    };
    let sheet = animation.sheet.as_str();
    !sheet.trim().is_empty() && stores.is_waiting(Named::Sheet(names.handle::<Sheet>(sheet).id()))
}

/// A sprite as it is read from the world.
type SpriteInWorld<'a> = (
    Entity,
    &'a Sprite,
    Option<&'a GlobalTransform>,
    Option<&'a SpriteAnimation>,
);

/// Reads the visible sprites that do not wait for their sheet.
pub(crate) fn collect_sprites(world: &mut World) -> ExtractedSprites {
    let mut query = world.query_filtered::<SpriteInWorld<'static>, Active>();
    if query.iter(world).next().is_none() {
        world.remove_resource::<KnownSprites>();
        return ExtractedSprites::default();
    }
    let known = world.remove_resource::<KnownSprites>().unwrap_or_default();
    let root = asset_paths::root_of(world);
    let (sprites, known) = with_names(world, |world, names| {
        let mut reader = Reader {
            pictures: Pictures::new(&root, names, known.pictures),
            sprites: Vec::with_capacity(known.count),
            wrong_before: known.wrong,
            wrong: HashSet::new(),
        };
        let moved = DrawnPlaces::of(world);
        let shifts = LayerShifts::of(world);
        let stores = Stores::of(world);
        let visible = query.iter(world).filter(|(_, sprite, ..)| sprite.visible);
        for (entity, sprite, global, animation) in visible {
            if waits_for_sheet(sprite, animation, (&mut *reader.pictures.names, stores)) {
                continue;
            }
            let mut place = between_steps::place_of(moved, entity, global);
            place.w_axis += LayerShifts::shift_of(shifts, entity).extend(0.0);
            reader.add(entity, sprite, &place);
        }
        reader.finish()
    });
    world.insert_resource(known);
    sprites
}
