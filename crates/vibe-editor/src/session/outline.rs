//! Which entities the outline of the selection goes around in the viewport: the selected ones
//! and every entity under them (REQ-EDITOR-221).

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_scene::SceneDocument;

use super::EditorSession;

impl EditorSession {
    /// The entities whose meshes the outline of the selection goes around: each selected
    /// entity and every entity under it, once each, in the order they are found. An entity
    /// that the viewport does not show is left out with what is under it. Empty when nothing
    /// is selected.
    #[must_use]
    pub fn outlined_entities(&self) -> Vec<Uuid> {
        let Some(document) = self.active_document() else {
            return Vec::new();
        };
        let shown = |id: Uuid| self.is_shown_in_viewport(id);
        with_descendants(document, self.selection(), shown)
    }
}

/// `roots` and every entity under them for which `shown` holds, each once: an entity that is
/// not shown is left out with its descendants. A circle of parents ends where it comes back.
fn with_descendants(
    document: &SceneDocument,
    roots: &[Uuid],
    shown: impl Fn(Uuid) -> bool,
) -> Vec<Uuid> {
    if roots.is_empty() {
        return Vec::new();
    }
    let mut children: HashMap<Uuid, Vec<Uuid>> = HashMap::new();
    for entity in &document.entities {
        if let Some(parent) = entity.parent {
            children.entry(parent).or_default().push(entity.id);
        }
    }
    let mut found = Vec::new();
    let mut seen = HashSet::new();
    let mut waiting: Vec<Uuid> = roots.iter().rev().copied().collect();
    while let Some(id) = waiting.pop() {
        if !seen.insert(id) || !shown(id) {
            continue;
        }
        found.push(id);
        if let Some(under) = children.get(&id) {
            waiting.extend(under.iter().rev());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use vibe_scene::SceneBuilderExt;

    use super::*;

    /// A gate without a mesh, with its model under it and a handle under the model, and a
    /// wall beside it.
    fn gate() -> (SceneDocument, [Uuid; 4]) {
        let mut document = SceneDocument::new("Gate");
        let gate = document.spawn("Gate").build();
        let model = document.spawn("GateModel").parent(gate).mesh_cube().build();
        let handle = document.spawn("Handle").parent(model).mesh_cube().build();
        let wall = document.spawn("Wall").mesh_cube().build();
        (document, [gate, model, handle, wall])
    }

    #[test]
    fn req_editor_221_a_parent_is_outlined_with_everything_under_it() {
        let (document, [gate, model, handle, wall]) = gate();
        let all = |_| true;
        assert_eq!(
            with_descendants(&document, &[gate], all),
            [gate, model, handle]
        );
        assert_eq!(with_descendants(&document, &[model], all), [model, handle]);
        assert_eq!(with_descendants(&document, &[wall], all), [wall]);
        assert!(with_descendants(&document, &[], all).is_empty());
    }

    #[test]
    fn req_editor_221_a_hidden_child_is_not_outlined() {
        let (document, [gate, model, _, _]) = gate();
        let shown = |id| id != model;
        assert_eq!(with_descendants(&document, &[gate], shown), [gate]);
    }

    #[test]
    fn req_editor_221_each_entity_is_outlined_once_and_a_circle_ends() {
        let (mut document, [gate, model, handle, _]) = gate();
        assert_eq!(
            with_descendants(&document, &[gate, model], |_| true),
            [gate, model, handle]
        );
        document.entities[0].parent = Some(handle);
        assert_eq!(
            with_descendants(&document, &[gate], |_| true),
            [gate, model, handle]
        );
    }
}
