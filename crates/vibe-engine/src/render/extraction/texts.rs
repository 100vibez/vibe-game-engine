//! The texts on the screen and in the world, as they are read from the world.

use std::collections::HashMap;
use std::sync::Arc;

use glam::Mat4;
use vibe_assets::AssetId;
use vibe_core::ecs::{Active, Component, DetectChanges, Entity, Ref, Tick, World};
use vibe_renderer::{TextInWorld, TextLook, TextOnScreen};

use super::super::asset_paths;
use super::super::DisplayScale;
use super::{with_names, world_transform};
use crate::open_worlds::Staged;
use crate::ui::{Menu, MenuState};

/// A component with a text to draw.
pub(crate) trait SceneText: Component + Clone + PartialEq {
    fn look(&self) -> &TextLook;
    /// Whether there is something to draw.
    fn is_shown(&self) -> bool;
}

impl SceneText for TextOnScreen {
    fn look(&self) -> &TextLook {
        &self.look
    }

    fn is_shown(&self) -> bool {
        self.visible && !self.text.is_empty()
    }
}

impl SceneText for TextInWorld {
    fn look(&self) -> &TextLook {
        &self.look
    }

    fn is_shown(&self) -> bool {
        self.visible && !self.text.is_empty()
    }
}

impl SceneText for Menu {
    fn look(&self) -> &TextLook {
        &self.look.text
    }

    fn is_shown(&self) -> bool {
        self.visible && !self.items.is_empty()
    }
}

/// A text to draw.
///
/// The component is shared with the frame before as long as it does not change.
#[derive(Clone, Debug)]
pub(crate) struct ExtractedText<T = TextOnScreen> {
    pub text: Arc<T>,
    /// The handle of the font that the text names.
    pub font: Option<AssetId>,
}

impl<T: PartialEq> PartialEq for ExtractedText<T> {
    fn eq(&self, other: &Self) -> bool {
        self.font == other.font && (Arc::ptr_eq(&self.text, &other.text) || self.text == other.text)
    }
}

/// The texts and the menus on the screen in a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ExtractedTexts {
    /// The visible texts, from the back to the front.
    pub texts: Vec<ExtractedText>,
    /// The visible menus, from the back to the front. They are in front of the texts.
    pub menus: Vec<ExtractedMenu>,
    /// The scale of the display, see [`DisplayScale`].
    pub scale: f32,
}

impl ExtractedTexts {
    /// The handles of the fonts that the texts and the menus name.
    pub fn fonts(&self) -> impl Iterator<Item = AssetId> + '_ {
        let menus = self.menus.iter().filter_map(|menu| menu.menu.font);
        self.texts.iter().filter_map(|text| text.font).chain(menus)
    }

    /// Whether there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.texts.is_empty() && self.menus.is_empty()
    }
}

/// A visible text in the world.
#[derive(Clone, Debug)]
pub(crate) struct ExtractedWorldText {
    pub entity: Entity,
    /// The world transform of the entity, with those of its parents applied.
    pub transform: Mat4,
    pub text: ExtractedText<TextInWorld>,
}

/// The copies of the frame before, and when their components were changed last.
struct TextCopies<T>(HashMap<Entity, (Tick, ExtractedText<T>)>);
vibe_core::resource!(<T> TextCopies<T>);

/// Copies the visible texts of one kind, in no order.
fn copies_of<T: SceneText>(world: &mut World) -> Vec<(Entity, ExtractedText<T>)> {
    let mut query = world.query_filtered::<(Entity, Ref<T>), Active>();
    if !query.iter(world).any(|(_, text)| text.is_shown()) {
        world.remove_resource::<TextCopies<T>>();
        return Vec::new();
    }
    let before = world.remove_resource::<TextCopies<T>>();
    let mut before = before.map(|copies| copies.0).unwrap_or_default();
    let copies = with_names(world, |world, names| {
        let shown = query.iter(world).filter(|(_, text)| text.is_shown());
        let copy = |(entity, text): (Entity, Ref<'_, T>)| {
            let changed = text.last_changed();
            let known = before.remove(&entity).filter(|known| known.0 == changed);
            let copy = known.unwrap_or_else(|| {
                let font = asset_paths::font_id(names, text.look());
                let text = Arc::new(T::clone(&text));
                (changed, ExtractedText { text, font })
            });
            (entity, copy)
        };
        shown.map(copy).collect::<HashMap<_, _>>()
    });
    let texts = copies.iter();
    let texts = texts.map(|(entity, (_, copy))| (*entity, copy.clone()));
    let texts = texts.collect();
    world.insert_resource(TextCopies(copies));
    // Changes from now on are newer than what was read, as in `collect_renderable_entities`.
    world.increment_change_tick();
    texts
}

/// Those of the texts whose scene is shown: the texts on the screen are drawn over the kept
/// picture of the scene before while a new one is prepared (ADR-0166).
fn seen<T>(world: &World, mut texts: Vec<(Entity, T)>) -> Vec<(Entity, T)> {
    texts.retain(|(entity, _)| world.get::<Staged>(*entity).is_none());
    texts
}

/// Collects the visible texts on the screen, in the order in which they are drawn.
pub(crate) fn collect_texts(world: &mut World) -> ExtractedTexts {
    let texts = copies_of::<TextOnScreen>(world);
    let mut texts = seen(world, texts);
    texts.sort_unstable_by_key(|(entity, copy)| (copy.text.order, *entity));
    ExtractedTexts {
        texts: texts.into_iter().map(|(_, copy)| copy).collect(),
        menus: collect_menus(world),
        scale: DisplayScale::of(world).0,
    }
}

/// Collects the visible texts in the world, in no order.
pub(crate) fn collect_world_texts(world: &mut World) -> Vec<ExtractedWorldText> {
    let texts = copies_of::<TextInWorld>(world).into_iter();
    let placed = texts.map(|(entity, text)| ExtractedWorldText {
        entity,
        transform: world_transform(world, entity),
        text,
    });
    placed.collect()
}

/// A menu to draw, with its font, and where the focus is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ExtractedMenu {
    pub menu: ExtractedText<Menu>,
    pub state: MenuState,
}

/// Collects the visible menus, from the back to the front. In front of all is the panel that
/// says why the first scene is not there.
pub(crate) fn collect_menus(world: &mut World) -> Vec<ExtractedMenu> {
    let first_scene = crate::first_scene::panel(world).map(|menu| ExtractedMenu {
        menu: ExtractedText {
            text: menu,
            font: None,
        },
        state: MenuState::default(),
    });
    let menus = copies_of::<Menu>(world);
    let mut menus = seen(world, menus);
    menus.sort_unstable_by_key(|(entity, copy)| (copy.text.order, *entity));
    let state = |entity| world.get::<MenuState>(entity).copied().unwrap_or_default();
    let menus = menus.into_iter().map(|(entity, menu)| ExtractedMenu {
        menu,
        state: state(entity),
    });
    menus.chain(first_scene).collect()
}
