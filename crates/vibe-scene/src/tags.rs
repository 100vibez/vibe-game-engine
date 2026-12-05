//! The tags of a spawned entity.

use bevy_ecs::component::Component;

/// The tags that the scene gives an entity, in the order of the scene.
///
/// Every entity that is spawned from a scene has this component; it is empty when the scene
/// entity has no tags. A tag is compared exactly, with upper and lower case kept apart.
///
/// # Example
///
/// ```
/// use bevy_ecs::prelude::*;
/// use vibe_scene::Tags;
///
/// fn enemies(query: Query<(Entity, &Tags)>) -> Vec<Entity> {
///     query
///         .iter()
///         .filter(|(_, tags)| tags.has("enemy"))
///         .map(|(entity, _)| entity)
///         .collect()
/// }
/// ```
#[derive(Component, Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags(Vec<String>);

impl Tags {
    /// Creates the component from the tags of a scene entity.
    #[must_use]
    pub fn new(tags: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self(tags.into_iter().map(Into::into).collect())
    }

    /// Whether the entity has the tag.
    #[must_use]
    pub fn has(&self, tag: &str) -> bool {
        self.0.iter().any(|own| own == tag)
    }

    /// The tags, in the order of the scene.
    pub fn iter(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }

    /// The number of tags.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether the entity has no tag.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}
