//! Whose light the glowing entities of a scene are (REQ-RND-102).

use uuid::Uuid;
use vibe_scene::EntityIdMap;

use super::SceneRenderer;
use crate::render::Why;

/// An entity that glows, and the lamp that it is the bulb or the glass of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlowingEntity {
    /// The entity that glows.
    pub entity: Uuid,
    /// The lamp that stands for its light, and why. Without one, its glow is a light of its
    /// own.
    pub lamp: Option<(Uuid, Why)>,
}

impl SceneRenderer {
    /// The entities that the last picture showed glowing, and the lamp that each belongs to,
    /// in the order of their ids. Only the light that bounces needs to know: a lamp and its
    /// bulb are counted once in it.
    #[must_use]
    pub fn glowing_entities(&self) -> Vec<GlowingEntity> {
        let Some(ids) = self.world.get_resource::<EntityIdMap>() else {
            return Vec::new();
        };
        let glowing = self.state.glowing().filter_map(|(entity, lamp)| {
            Some(GlowingEntity {
                entity: ids.get_id(entity)?,
                lamp: lamp.and_then(|(lamp, why)| Some((ids.get_id(lamp)?, why))),
            })
        });
        let mut glowing: Vec<_> = glowing.collect();
        glowing.sort_by_key(|glowing| glowing.entity);
        glowing
    }

    /// Says whether an author works on the scene. Which lamp a glowing entity belongs to is
    /// then looked for again in every picture, and not only when one of the two appears.
    pub fn set_edited(&mut self, edited: bool) {
        self.state.set_edited(edited);
    }
}
