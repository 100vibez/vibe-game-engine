//! The sprites of a frame: their order, the pictures that they show, and where they were
//! before (REQ-RND-045).

use std::collections::HashMap;

use glam::{Mat4, Vec3};
use vibe_assets::AssetId;
use vibe_core::ecs::Entity;
use vibe_renderer::objects::BlendOrder;
use vibe_renderer::{
    SampledView, SpriteFrame, SpritePicture, SpritePictures, SpritePlace, SpriteRow, SpriteRun,
    SpriteShift, Sprites,
};

use calls::draw_calls;

use super::extraction::{CameraData, ExtractedSprites, SpriteToDraw};
use super::tiles::{between_sprites, BlockToDraw, SceneTiles, Shows};

/// What the sprites are drawn with, and those of the frame before.
#[derive(Default)]
pub(super) struct SceneSprites {
    /// Made for the first sprite.
    gpu: Option<OnGpu>,
    /// The sprites of the frame before from the back to the front, if it had motion vectors.
    before: Vec<(Entity, SpritePlace)>,
    /// The blocks of the layers of tile maps.
    pub tiles: SceneTiles,
}

struct OnGpu {
    sprites: Sprites,
    /// White, for a sprite without a picture, and for one whose picture failed.
    stand_in: Bound,
    pictures: HashMap<AssetId, KnownPicture>,
}

/// A picture on the GPU.
struct KnownPicture {
    picture: Bound,
    size: [u32; 2],
    /// Whether a part that reaches out of it was reported.
    is_reported: bool,
}

/// A texture that a sprite can show, from the textures of the renderer.
pub(super) struct PictureTexture<'a> {
    pub view: SampledView<'a>,
    pub size: [u32; 2],
    pub is_nearest: bool,
}

/// A picture that a sprite names, as the renderer has it now.
pub(super) enum PictureNow<'a> {
    There(PictureTexture<'a>),
    /// Its file is read, or its texture is made. Its sprites are not drawn.
    Waiting,
    /// It will not come. Its sprites are white, so that the fault is seen.
    Failed,
}

impl SceneSprites {
    /// Forgets the pictures whose assets are gone.
    pub fn forget_pictures(&mut self, is_loaded: impl Fn(AssetId) -> bool) {
        if let Some(gpu) = &mut self.gpu {
            gpu.pictures.retain(|id, _| is_loaded(*id));
        }
    }

    /// Puts the sprites on the GPU, and returns what the pass draws. `None` before the first
    /// sprite; after the last one it is empty, so that the pass keeps its bind group.
    ///
    /// `white` is drawn for a picture that failed. `picture` tells what there is of one; the
    /// sprites and the blocks of tile layers whose picture is waiting are left out. `beside` is how
    /// far beside the picture blocks count, as a part of half its height.
    pub fn place<'a>(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        (data, camera, beside): (&ExtractedSprites, &CameraData, f32),
        has_motion: bool,
        white: &SampledView<'_>,
        picture: impl Fn(AssetId) -> PictureNow<'a>,
    ) -> Option<SpriteFrame> {
        let is_empty = data.sprites.is_empty() && data.layers.is_empty();
        if is_empty && self.gpu.is_none() {
            return None;
        }
        let on_gpu = self.gpu.get_or_insert_with(|| {
            let mut sprites = Sprites::new(gpu.0);
            let white = SpritePicture::new(white.view, white.sampler, true);
            OnGpu {
                stand_in: Bound::new(gpu.0, &mut sprites, white),
                sprites,
                pictures: HashMap::new(),
            }
        });
        let waits = on_gpu.bind_new(gpu.0, data, picture);

        let mut order = order_of(&data.sprites, &camera.view);
        if waits.contains(&true) {
            order.retain(|index| {
                let picture = data.sprites[*index as usize].picture;
                picture.is_none_or(|at| !waits[at as usize])
            });
        }
        let mut rows = on_gpu.rows(data, &order, camera);
        let mut runs = on_gpu.runs(gpu.0, data, &order, &mut rows);
        self.tiles.update(gpu, &data.layers);
        if !data.layers.is_empty() {
            let keys = keys_of(data, &order, camera);
            let seen = self.tiles.visible(&data.layers, camera, beside);
            let blocks = on_gpu.blocks(data, seen, &waits);
            runs = between_sprites(runs, &keys, blocks);
        }
        let entities = order
            .iter()
            .map(|index| data.sprites[*index as usize].entity);
        let now = || entities.clone().zip(rows.iter().map(|row| row.place));
        let before = has_motion.then(|| places_before(&self.before, now()));
        self.before.clear();
        if has_motion {
            self.before.extend(now());
        }
        let frame = on_gpu.sprites.place(gpu, &rows, before.as_deref(), runs);
        if data.layers.is_empty() {
            return frame;
        }
        Some(SpriteFrame::with_blocks(frame))
    }
}

impl OnGpu {
    /// Binds each picture that is shown for the first time alone. Returns for each picture of the
    /// frame whether its sprites have to wait for it.
    fn bind_new<'a>(
        &mut self,
        device: &wgpu::Device,
        data: &ExtractedSprites,
        picture: impl Fn(AssetId) -> PictureNow<'a>,
    ) -> Vec<bool> {
        let mut bind = |id: AssetId| {
            if self.pictures.contains_key(&id) {
                return false;
            }
            let texture = match picture(id) {
                PictureNow::There(texture) => texture,
                PictureNow::Waiting => return true,
                PictureNow::Failed => return false,
            };
            let SampledView { view, sampler } = texture.view;
            let picture = SpritePicture::new(view, sampler, texture.is_nearest);
            let known = KnownPicture {
                picture: Bound::new(device, &mut self.sprites, picture),
                size: texture.size,
                is_reported: false,
            };
            self.pictures.insert(id, known);
            false
        };
        let pictures = data.pictures.iter();
        pictures.map(|picture| bind(picture.id)).collect()
    }

    /// The rows of the sprites in their order, on the grid of the camera if it has one.
    fn rows(&self, data: &ExtractedSprites, order: &[u32], camera: &CameraData) -> Vec<SpriteRow> {
        let sorted = order.iter().map(|index| &data.sprites[*index as usize]);
        let Some(grid) = camera.art_grid.as_ref() else {
            return sorted.map(|sprite| sprite.row).collect();
        };
        // Without its picture a sprite is one pixel large.
        const NO_PICTURE: [u32; 2] = [1; 2];
        let size = |id| self.pictures.get(id).map_or(NO_PICTURE, |known| known.size);
        let sizes: Vec<[u32; 2]> = data.pictures.iter().map(|shown| size(&shown.id)).collect();
        let on_grid = |sprite: &SpriteToDraw| {
            let row = sprite.row;
            let size = match row.rect.map(u32::from) {
                [_, _, 0, _] => sprite.picture.map_or(NO_PICTURE, |at| sizes[at as usize]),
                [_, _, width, height] => [width, height],
            };
            // One that faces the camera is put on the grid as the shader turns it, and keeps
            // its sides in the plane it faces.
            let seen = row.place_seen_from(&camera.view);
            let anchor = grid.place(&seen, row.anchor, size).anchor;
            SpriteRow {
                place: SpritePlace {
                    anchor,
                    ..row.place
                },
                ..row
            }
        };
        sorted.map(on_grid).collect()
    }

    /// The draw calls for the sprites in their order, and the place of the picture of each
    /// in its call, in its row.
    fn runs(
        &mut self,
        device: &wgpu::Device,
        data: &ExtractedSprites,
        order: &[u32],
        rows: &mut [SpriteRow],
    ) -> Vec<SpriteRun> {
        self.report_outside(data);
        let Self {
            sprites,
            stand_in,
            pictures,
        } = self;
        let known = data.pictures.iter();
        let known: Vec<Option<&Bound>> = known
            .map(|picture| pictures.get(&picture.id).map(|known| &known.picture))
            .collect();
        // Sprites without a picture, and those whose picture failed, all show the white one.
        let picture_of = |index: &u32| {
            let at = data.sprites[*index as usize].picture;
            at.and_then(|at| known[at as usize]).unwrap_or(stand_in)
        };
        let picture_of = |at: usize| picture_of(&order[at]);
        let calls = draw_calls(rows, |row| &mut row.picture, picture_of);
        let run = |call: calls::DrawCall<'_, Bound>| {
            // A picture alone has its own group, which stays while the picture is known.
            let pictures = match call.pictures[..] {
                [alone] => alone.alone.clone(),
                _ => {
                    let bound = call.pictures.iter().map(|bound| bound.picture.clone());
                    sprites.pictures(device, &bound.collect::<Vec<_>>())
                }
            };
            SpriteRun {
                pictures,
                rows: call.rows,
                block: None,
                shift: SpriteShift::default(),
            }
        };
        calls.into_iter().map(run).collect()
    }

    /// Writes a warning for the first sprite of each picture whose part reaches out of it.
    fn report_outside(&mut self, data: &ExtractedSprites) {
        let mut by_id: HashMap<AssetId, &mut KnownPicture> = self
            .pictures
            .iter_mut()
            .map(|(id, known)| (*id, known))
            .collect();
        let known = data.pictures.iter();
        let mut known: Vec<Option<&mut KnownPicture>> =
            known.map(|picture| by_id.remove(&picture.id)).collect();
        for sprite in &data.sprites {
            let Some(at) = sprite.picture.map(|at| at as usize) else {
                continue;
            };
            if let Some(known) = &mut known[at] {
                known.report_outside(sprite, &data.pictures[at].file);
            }
        }
    }
}

impl OnGpu {
    /// The runs of the blocks that the camera sees, with the pictures of their layers. Those
    /// whose picture is not there yet are left out; one that failed is white.
    fn blocks(
        &self,
        data: &ExtractedSprites,
        seen: Vec<BlockToDraw>,
        waits: &[bool],
    ) -> Vec<((f32, Entity), SpriteRun)> {
        let failed: HashMap<u32, bool> = data
            .layers
            .iter()
            .map(|layer| (layer.picture, layer.picture_failed))
            .collect();
        let picture = |at: u32| {
            let id = data.pictures[at as usize].id;
            let known = self.pictures.get(&id);
            let has_failed = failed.get(&at).copied().unwrap_or(false) || !waits[at as usize];
            match Shows::of(known.is_some(), has_failed) {
                Shows::Picture => known.map(|known| known.picture.clone()),
                Shows::White => Some(self.stand_in.clone()),
                Shows::Nothing => None,
            }
        };
        let runs = seen.into_iter().filter_map(|block| {
            let run = block.rows.run(picture(block.picture)?.alone);
            let shift = block.shift;
            Some((block.key, SpriteRun { shift, ..run }))
        });
        runs.collect()
    }
}

/// The depth and the entity of each sprite, in their order.
fn keys_of(data: &ExtractedSprites, order: &[u32], camera: &CameraData) -> Vec<(f32, Entity)> {
    let blend = BlendOrder::of(&camera.view);
    let key = |index: &u32| {
        let sprite = &data.sprites[*index as usize];
        (
            blend.depth(Vec3::from(sprite.row.place.anchor)),
            sprite.entity,
        )
    };
    order.iter().map(key).collect()
}

/// A picture, with the group that binds it alone. Pictures compare as their textures and
/// samplers do.
#[derive(Clone, Debug)]
struct Bound {
    picture: SpritePicture,
    alone: SpritePictures,
}

impl Bound {
    fn new(device: &wgpu::Device, sprites: &mut Sprites, picture: SpritePicture) -> Self {
        let alone = sprites.pictures(device, std::slice::from_ref(&picture));
        Self { picture, alone }
    }
}

impl PartialEq for Bound {
    fn eq(&self, other: &Self) -> bool {
        self.picture == other.picture
    }
}

impl Eq for Bound {}

impl PartialOrd for Bound {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Bound {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.picture.cmp(&other.picture)
    }
}

impl KnownPicture {
    /// Writes a warning for the first sprite whose part reaches out of the picture.
    fn report_outside(&mut self, sprite: &SpriteToDraw, file: &str) {
        let [x, y, width, height] = sprite.row.rect.map(u32::from);
        let [all_x, all_y] = self.size;
        if self.is_reported || (x + width <= all_x && y + height <= all_y) {
            return;
        }
        self.is_reported = true;
        log::warn!(
            "The sprite of entity {:?} shows a part outside of '{file}', which has {all_x}x{all_y} \
             pixels: x {x}, y {y}, width {width}, height {height}. The pixels at the edge of the \
             picture go on there",
            sprite.entity
        );
    }
}

/// The order in which the sprites are drawn, from the back to the front: by the depth of their
/// places along the view, and at equal depths by their entities.
fn order_of(sprites: &[SpriteToDraw], view: &Mat4) -> Vec<u32> {
    let order = BlendOrder::of(view);
    let key = |(index, sprite): (u32, &SpriteToDraw)| {
        let depth = order.depth(Vec3::from(sprite.row.place.anchor));
        ((depth, sprite.entity), index)
    };
    let mut keys: Vec<_> = (0..).zip(sprites).map(key).collect();
    keys.sort_unstable_by(|a, b| BlendOrder::compare(a.0, b.0));
    keys.into_iter().map(|(_, index)| index).collect()
}

/// Where each sprite was in the frame before. One that was not there has not moved.
fn places_before(
    before: &[(Entity, SpritePlace)],
    now: impl Iterator<Item = (Entity, SpritePlace)>,
) -> Vec<SpritePlace> {
    // Most frames have the same sprites in the same order, and need no search.
    let mut by_entity: Option<HashMap<Entity, SpritePlace>> = None;
    let place = |(index, (entity, now)): (usize, (Entity, SpritePlace))| match before.get(index) {
        Some((known, place)) if *known == entity => *place,
        _ => {
            let places = by_entity.get_or_insert_with(|| before.iter().copied().collect());
            *places.get(&entity).unwrap_or(&now)
        }
    };
    now.enumerate().map(place).collect()
}

mod calls;
#[cfg(test)]
mod tests;
