//! The texts on the screen, as they are read from the world.

use std::collections::HashMap;
use std::sync::Arc;

use vibe_assets::AssetId;
use vibe_core::ecs::{DetectChanges, Entity, Ref, Tick, World};
use vibe_renderer::TextOnScreen;

use super::super::asset_paths;
use super::super::DisplayScale;
use super::with_names;

/// A text to draw.
///
/// The component is shared with the frame before as long as it does not change.
#[derive(Clone, Debug)]
pub(crate) struct ExtractedText {
    pub text: Arc<TextOnScreen>,
    /// The handle of the font that the text names.
    pub font: Option<AssetId>,
}

impl PartialEq for ExtractedText {
    fn eq(&self, other: &Self) -> bool {
        self.font == other.font && (Arc::ptr_eq(&self.text, &other.text) || self.text == other.text)
    }
}

/// The texts of a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExtractedTexts {
    /// The visible texts, from the back to the front.
    pub texts: Vec<ExtractedText>,
    /// The scale of the display, see [`DisplayScale`].
    pub scale: f32,
}

impl ExtractedTexts {
    /// The handles of the fonts that the texts name.
    pub fn fonts(&self) -> impl Iterator<Item = AssetId> + '_ {
        self.texts.iter().filter_map(|text| text.font)
    }
}

/// The copies of the frame before, and when their components were changed last.
#[derive(Default)]
struct TextCopies(HashMap<Entity, (Tick, ExtractedText)>);
vibe_core::resource!(TextCopies);

fn is_shown((_, text): &(Entity, Ref<'_, TextOnScreen>)) -> bool {
    text.visible && !text.text.is_empty()
}

/// Collects the visible texts, in the order in which they are drawn.
pub(crate) fn collect_texts(world: &mut World) -> ExtractedTexts {
    let scale = DisplayScale::of(world).0;
    let mut query = world.query::<(Entity, Ref<TextOnScreen>)>();
    if !query.iter(world).any(|text| is_shown(&text)) {
        world.remove_resource::<TextCopies>();
        return ExtractedTexts {
            texts: Vec::new(),
            scale,
        };
    }
    let mut before = world.remove_resource::<TextCopies>().unwrap_or_default().0;
    let copies = with_names(world, |world, names| {
        let shown = query.iter(world).filter(is_shown);
        let copy = |(entity, text): (Entity, Ref<'_, TextOnScreen>)| {
            let changed = text.last_changed();
            let known = before.remove(&entity).filter(|known| known.0 == changed);
            let copy = known.unwrap_or_else(|| {
                let font = asset_paths::font_id(names, &text.look);
                let text = Arc::new(text.clone());
                (changed, ExtractedText { text, font })
            });
            (entity, copy)
        };
        shown.map(copy).collect::<HashMap<_, _>>()
    });
    let mut texts: Vec<_> = copies
        .iter()
        .map(|(entity, (_, copy))| (copy.text.order, *entity, copy.clone()))
        .collect();
    texts.sort_unstable_by_key(|(order, entity, _)| (*order, *entity));
    world.insert_resource(TextCopies(copies));
    // Changes from now on are newer than what was read, as in `collect_renderable_entities`.
    world.increment_change_tick();
    ExtractedTexts {
        texts: texts.into_iter().map(|(.., copy)| copy).collect(),
        scale,
    }
}
