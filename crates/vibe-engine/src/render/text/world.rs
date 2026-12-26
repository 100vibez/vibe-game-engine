//! The texts in the world (REQ-TEXT-006): which are drawn, in which order, and where.

use std::collections::HashMap;

use glam::{Mat4, Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_renderer::objects::BlendOrder;
use vibe_renderer::{
    TextFacing, TextInWorld, TextLight, TextUnits, WorldText, WorldTextDraw, WorldTextFrame,
    WorldTextPlace,
};
use vibe_text::{LayoutCache, FIELD_SIZE};

use super::{describe, layers, FrameText, Gpu};
use crate::asset_loading::Stores;
use crate::render::extraction::{CameraData, ExtractedSceneData, ExtractedText};

/// What the texts in the world are drawn with, and those of the frame before.
#[derive(Default)]
pub(super) struct WorldTexts {
    /// Made for the first text.
    gpu: Option<WorldText>,
    pub(super) layouts: LayoutCache,
    /// The texts that `gpu` has, from the back to the front.
    pub(super) shown: Vec<(Entity, ExtractedText<TextInWorld>)>,
    /// Where each text was in the frame before.
    places: HashMap<Entity, Mat4>,
}

/// What a text is seen from.
struct View<'a> {
    camera: &'a CameraData,
    order: BlendOrder,
    /// The part of the height of the picture that a unit of the window size takes.
    unit: f32,
}

/// A text of the frame, ready to be drawn.
struct Placed {
    entity: Entity,
    text: ExtractedText<TextInWorld>,
    to_world: Mat4,
    /// How far it is along the direction of the camera ([`BlendOrder::depth`]).
    depth: f32,
}

impl FrameText {
    /// Puts the texts in the world on the GPU, and returns what the pass draws. `None` before the
    /// first text; after the last one it is empty, so that the pass keeps its bind groups. `view_height` is that of the view in pixels.
    pub(in crate::render) fn place_in_world(
        &mut self,
        gpu: Gpu<'_>,
        data: &ExtractedSceneData,
        view_height: u32,
        stores: Stores<'_>,
    ) -> Option<WorldTextFrame> {
        self.follow_fonts(gpu.0, stores);
        if data.world_texts.is_empty() && self.world.gpu.is_none() {
            return None;
        }
        let view = View {
            camera: &data.camera,
            order: BlendOrder::of(&data.camera.view),
            unit: data.texts.scale / view_height.max(1) as f32,
        };
        let mut placed = Vec::with_capacity(data.world_texts.len());
        for text in &data.world_texts {
            let Some((to_world, depth)) = view.place(&text.text.text, text.transform) else {
                continue;
            };
            if let Some(ready) = Self::with_font(&text.text, stores) {
                placed.push(Placed {
                    entity: text.entity,
                    text: ready,
                    to_world,
                    depth,
                });
            }
        }
        // Those that objects do not hide are the last, and each part is sorted from back to front.
        placed.sort_unstable_by(|a, b| {
            let hidden = |text: &Placed| text.text.text.hidden_by_objects;
            let in_front = hidden(b).cmp(&hidden(a));
            let key = |text: &Placed| (text.depth, text.entity);
            in_front.then_with(|| BlendOrder::compare(key(a), key(b)))
        });

        let before = std::mem::take(&mut self.world.places);
        let places = placed.iter().map(|text| WorldTextPlace {
            to_world: text.to_world,
            before: *before.get(&text.entity).unwrap_or(&text.to_world),
            strength: strength_of(&text.text.text),
            hidden_by_objects: text.text.text.hidden_by_objects,
        });
        let places: Vec<_> = places.collect();
        let now = placed.iter().map(|text| (text.entity, text.to_world));
        self.world.places = now.collect();
        let texts = placed.into_iter().map(|text| (text.entity, text.text));
        self.show_in_world(gpu, texts.collect());
        let world = self.world.gpu.as_mut()?;
        world.place(gpu.0, gpu.1, &places)
    }

    /// Lays out the texts that changed, and sends the glyphs of all to the GPU, if a text or the
    /// order is not that of the frame before.
    fn show_in_world(&mut self, gpu: Gpu<'_>, texts: Vec<(Entity, ExtractedText<TextInWorld>)>) {
        if self.world.shown == texts {
            return;
        }
        let WorldTexts {
            gpu: kept, layouts, ..
        } = &mut self.world;
        let laid_out = texts.iter().map(|(_, ExtractedText { text, font })| {
            let scale = FIELD_SIZE / text.look.size;
            let described = describe(&text.text, &text.look, *font, scale);
            (
                text,
                scale,
                described.map(|text| layouts.get(&mut self.fonts.lock().fonts, &text)),
            )
        });
        let laid_out: Vec<_> = laid_out.collect();
        layouts.end_frame();
        let draws = laid_out.iter().map(|(text, scale, layout)| {
            let layers = layout.iter().flat_map(|layout| {
                let [x, y] = text.anchor.fractions();
                let (width, height) = layout.size();
                let position = [-x * width, -y * height];
                let shadow = text.look.shadow.map_or(0.0, |shadow| shadow.width * scale);
                layers(layout, &text.look, position, *scale, shadow)
            });
            WorldTextDraw {
                layers: layers.collect(),
                lit: text.light == TextLight::Scene,
            }
        });
        let draws: Vec<_> = draws.collect();
        kept.get_or_insert_with(|| WorldText::new(gpu.0)).set_texts(
            gpu.0,
            gpu.1,
            &mut self.fonts.lock().fonts,
            &draws,
        );
        self.world.shown = texts;
    }
}

fn strength_of(text: &TextInWorld) -> f32 {
    match text.light {
        TextLight::Scene => 0.0,
        TextLight::Own(strength) => strength.max(0.0),
    }
}

impl View<'_> {
    /// From the texels of a distance field to the world, for a text whose entity is at `entity`,
    /// and the depth of the text in the order of blended things. `None` for a text that cannot be
    /// seen: one without a size, or with a size on the screen and behind the camera.
    fn place(&self, text: &TextInWorld, entity: Mat4) -> Option<(Mat4, f32)> {
        let (scale, _, position) = entity.to_scale_rotation_translation();
        let place = match text.facing {
            TextFacing::Entity => entity,
            TextFacing::Camera => {
                let upright = Quat::from_mat4(&self.camera.view).inverse();
                Mat4::from_scale_rotation_translation(scale, upright, position)
            }
        };
        let depth = self.order.depth(position);
        let unit = match text.units {
            TextUnits::World => 1.0,
            TextUnits::Screen => self.height_at(position) * self.unit,
        };
        let size = text.look.size * unit / FIELD_SIZE;
        // The lines of a text go down, and the world goes up.
        let place = place * Mat4::from_scale(Vec3::new(size, -size, 1.0));
        (size > 0.0 && place.is_finite()).then_some((place, depth))
    }

    /// How high the part of the world is that the picture shows at the distance of a point.
    fn height_at(&self, position: Vec3) -> f32 {
        let projection = self.camera.projection;
        let clip = projection * self.camera.view * position.extend(1.0);
        2.0 * clip.w / projection.y_axis.y
    }
}

#[cfg(test)]
mod tests;
