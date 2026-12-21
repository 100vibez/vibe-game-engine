//! Operations on the values of one entity: its Enabled flag, its transform, its tags and its
//! components.

use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::ComponentData;

use crate::commands::{EntityValues, SetEntityValuesCommand};

use super::EditorSession;

impl EditorSession {
    /// Enables or disables an entity, as one undo step. Returns `true` when the flag changed.
    pub fn set_entity_enabled(&mut self, entity_id: Uuid, enabled: bool) -> bool {
        let verb = if enabled { "Enable" } else { "Disable" };
        self.set_entity_values(
            entity_id,
            None,
            |name| format!("{verb} '{name}'"),
            |values| values.enabled = enabled,
        )
    }

    /// Sets the local transform of an entity. Returns `true` when it changed.
    ///
    /// Changes of the same entity that carry the same `drag` id, one after the other, are one
    /// undo step: pass a new id when a drag starts and that id on every frame of the drag.
    /// `None` makes the change an undo step of its own.
    pub fn set_entity_transform(
        &mut self,
        entity_id: Uuid,
        transform: Transform,
        drag: Option<Uuid>,
    ) -> bool {
        self.set_entity_values(
            entity_id,
            drag,
            |name| format!("Change the transform of '{name}'"),
            |values| values.transform = transform,
        )
    }

    /// Adds the tag `tag` to an entity, after its other tags, as one undo step. The tag is
    /// taken without the spaces at its ends. Returns `false` and changes nothing when the
    /// tag is empty or the entity has it already.
    pub fn add_entity_tag(&mut self, entity_id: Uuid, tag: &str) -> bool {
        let tag = tag.trim();
        if tag.is_empty() {
            return false;
        }
        self.set_entity_values(
            entity_id,
            None,
            |name| format!("Add the tag '{tag}' to '{name}'"),
            |values| {
                if !values.tags.iter().any(|own| own == tag) {
                    values.tags.push(tag.to_owned());
                }
            },
        )
    }

    /// Removes the tag `tag` from an entity, as one undo step. Returns `true` when the
    /// entity had it.
    pub fn remove_entity_tag(&mut self, entity_id: Uuid, tag: &str) -> bool {
        self.set_entity_values(
            entity_id,
            None,
            |name| format!("Remove the tag '{tag}' from '{name}'"),
            |values| values.tags.retain(|own| own != tag),
        )
    }

    /// Replaces the data of the component `name` of an entity. Returns `true` when it changed,
    /// and `false` when the entity has no component of that name.
    ///
    /// `drag` groups changes into one undo step as for [`EditorSession::set_entity_transform`].
    pub fn set_component(
        &mut self,
        entity_id: Uuid,
        name: &str,
        data: ComponentData,
        drag: Option<Uuid>,
    ) -> bool {
        let has_component = self
            .active_document()
            .and_then(|document| document.get_entity(entity_id))
            .is_some_and(|entity| entity.components.contains_key(name));
        if !has_component {
            return false;
        }
        self.set_entity_values(
            entity_id,
            drag,
            |entity_name| format!("Change {name} of '{entity_name}'"),
            |values| {
                values.components.insert(name.to_string(), data);
            },
        )
    }

    /// Applies `change` to the values of each of `entities`, as one undo step for all of them:
    /// what the Inspector does when several entities are selected. Returns `true` only
    /// when something changed. Keep the whole selection for a grouped edit: successive
    /// channels in a picker can change different subsets of it (REQ-EDITOR-283).
    ///
    /// `drag` groups changes into one undo step as for [`EditorSession::set_entity_transform`],
    /// when they are made to the same entities.
    pub(crate) fn set_values_of_entities(
        &mut self,
        entities: &[Uuid],
        drag: Option<Uuid>,
        description: &str,
        mut change: impl FnMut(&mut EntityValues),
    ) -> bool {
        let Some(document) = self.active_document() else {
            return false;
        };
        let mut changes = Vec::new();
        let mut changed = false;
        for &entity_id in entities {
            let Some(entity) = document.get_entity(entity_id) else {
                continue;
            };
            let before = EntityValues::of(entity);
            let mut after = before.clone();
            change(&mut after);
            let differs = !after.same_as(&before);
            changed |= differs;
            if differs || drag.is_some() {
                changes.push((entity_id, before, after));
            }
        }
        if !changed {
            return false;
        }
        let command = SetEntityValuesCommand::of_entities(description.to_owned(), changes, drag);
        self.execute_command(Box::new(command))
    }

    /// Applies `change` to the values of an entity as one command, when it changes something.
    pub(super) fn set_entity_values(
        &mut self,
        entity_id: Uuid,
        drag: Option<Uuid>,
        describe: impl FnOnce(&str) -> String,
        change: impl FnOnce(&mut EntityValues),
    ) -> bool {
        let Some(entity) = self
            .active_document()
            .and_then(|document| document.get_entity(entity_id))
        else {
            return false;
        };
        let before = EntityValues::of(entity);
        let mut after = before.clone();
        change(&mut after);
        if after.same_as(&before) {
            return false;
        }
        let description = describe(&entity.name);
        let command = SetEntityValuesCommand::new(description, entity_id, before, after, drag);
        self.execute_command(Box::new(command))
    }
}
