//! Where an entity stands among the entities that the engine draws: what decides whether it
//! gets a marker in the viewport (REQ-EDITOR-149).

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_scene::SceneDocument;

use super::super::EditorSession;
use super::{look_of, Look, PictureReport};

/// What an entity has above and below it in the tree of the scene.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Lineage {
    /// It has children.
    pub has_children: bool,
    /// One of its descendants draws a mesh or a sprite.
    pub draws_below: bool,
    /// One of its ancestors draws a mesh or a sprite.
    pub draws_above: bool,
}

impl EditorSession {
    /// The lineage of each entity of the active scene, by its id.
    ///
    /// An entity draws when the engine draws a mesh or a sprite for it, whether or not it is
    /// enabled or hidden in the viewport: what it is does not change when the user hides it.
    /// A mesh whose file cannot be read draws nothing.
    pub(crate) fn lineages(&self) -> HashMap<Uuid, Lineage> {
        let Some(document) = self.active_document() else {
            return HashMap::new();
        };
        let nothing = PictureReport::default();
        let report = self.report().unwrap_or(&nothing);
        let unreadable: HashSet<&str> = report
            .unreadable
            .iter()
            .map(|file| file.name.as_str())
            .collect();
        let draws = document.entities.iter().filter(|entity| {
            !matches!(
                look_of(entity, self.asset_root(), &unreadable, true),
                Look::Marker
            )
        });
        lineages(document, draws.map(|entity| entity.id).collect())
    }
}

/// The lineages of the entities of `document`, of which those in `drawing` draw.
fn lineages(document: &SceneDocument, drawing: HashSet<Uuid>) -> HashMap<Uuid, Lineage> {
    let parents: HashMap<Uuid, Uuid> = document
        .entities
        .iter()
        .filter_map(|entity| Some((entity.id, entity.parent?)))
        .collect();
    let mut found: HashMap<Uuid, Lineage> = document
        .entities
        .iter()
        .map(|entity| (entity.id, Lineage::default()))
        .collect();
    for (child, parent) in &parents {
        if let Some(lineage) = found.get_mut(parent) {
            lineage.has_children = true;
        }
        for ancestor in ancestors(*child, &parents) {
            if drawing.contains(child) {
                found.entry(ancestor).or_default().draws_below = true;
            }
            if drawing.contains(&ancestor) {
                found.entry(*child).or_default().draws_above = true;
            }
        }
    }
    found
}

/// The ancestors of `id`, nearest first. A loop in the parents ends the walk.
fn ancestors(id: Uuid, parents: &HashMap<Uuid, Uuid>) -> impl Iterator<Item = Uuid> + '_ {
    let mut seen = HashSet::from([id]);
    let mut current = id;
    std::iter::from_fn(move || {
        let parent = *parents.get(&current)?;
        current = parent;
        seen.insert(parent).then_some(parent)
    })
}

#[cfg(test)]
mod tests {
    use vibe_scene::SceneBuilderExt;

    use super::*;

    #[test]
    fn req_editor_149_a_lineage_knows_what_draws_above_and_below() {
        let mut scene = SceneDocument::new("Lineage");
        let group = scene.spawn_empty("Group").build();
        let lamp = scene.spawn_empty("Lamp").parent(group).build();
        let shade = scene.spawn_cube().parent(lamp).build();
        let light = scene.spawn_empty("Light").parent(lamp).build();
        let inside = scene.spawn_empty("Inside").parent(shade).build();
        let alone = scene.spawn_empty("Alone").build();
        let found = lineages(&scene, HashSet::from([shade]));

        let lineage = |id| found.get(&id).copied().expect("every entity");
        let group_lineage = lineage(group);
        assert!(group_lineage.has_children && group_lineage.draws_below);
        assert!(lineage(lamp).draws_below, "a child draws");
        assert!(!lineage(light).draws_below && !lineage(light).draws_above);
        assert!(lineage(inside).draws_above, "its parent draws");
        assert!(!lineage(shade).draws_below && !lineage(shade).draws_above);
        assert_eq!(lineage(alone), Lineage::default());
    }

    #[test]
    fn req_editor_149_a_loop_of_parents_ends() {
        let mut scene = SceneDocument::new("Loop");
        let a = scene.spawn_empty("A").build();
        let b = scene.spawn_empty("B").parent(a).build();
        let a_entity = scene.get_entity_mut(a).expect("A");
        a_entity.parent = Some(b);
        let found = lineages(&scene, HashSet::from([a]));
        assert!(found[&b].draws_above);
        assert!(found[&b].draws_below);
    }
}
