//! Copy, Paste and Duplicate of entities: a copied entity takes everything under it with it,
//! and only the copied roots are placed (REQ-EDITOR-265).

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::{EntityData, SceneDocument};

use crate::commands::PasteEntitiesCommand;
use crate::world_transform::world_matrix;

use super::entities::ancestors;
use super::EditorSession;

/// The entities that Copy took, as they were when it took them.
#[derive(Default)]
pub(super) struct Clipboard {
    /// Each copied root followed by everything under it, a parent before its children, with
    /// the ids of the scene that they were copied from.
    entities: Vec<EntityData>,
    /// The world transform of each copied root that has a parent, for a paste into a scene
    /// where that parent is not.
    world: HashMap<Uuid, Transform>,
}

impl Clipboard {
    /// The selected entities of `document`, each with everything under it. An entity under
    /// another selected entity comes once, with that one. The roots are in the order of the
    /// document.
    fn of(document: &SceneDocument, selection: &[Uuid]) -> Self {
        let selected: HashSet<Uuid> = selection.iter().copied().collect();
        let mut children: HashMap<Uuid, Vec<&EntityData>> = HashMap::new();
        for entity in &document.entities {
            if let Some(parent) = entity.parent {
                children.entry(parent).or_default().push(entity);
            }
        }
        let mut clipboard = Self::default();
        for root in document.entities.iter().filter(|entity| {
            let under_selected = ancestors(document, entity.id).any(|id| selected.contains(&id));
            selected.contains(&entity.id) && !under_selected
        }) {
            if let Some(matrix) = root.parent.and(world_matrix(document, root.id)) {
                clipboard.world.insert(root.id, transform_of(matrix));
            }
            push_subtree(root, &children, &mut clipboard.entities);
        }
        clipboard
    }

    /// Copies of the entities for a paste into `document`, with new ids, and the ids of the
    /// copied roots. A copy under a copied entity keeps its transform, relative to that
    /// entity. A copied root gets the suffix " (Copy)" and keeps its place: under its parent
    /// when `document` has it, and otherwise as a root at the world transform it had.
    fn copies(&self, document: &SceneDocument) -> (Vec<EntityData>, Vec<Uuid>) {
        let new_ids: HashMap<Uuid, Uuid> = self
            .entities
            .iter()
            .map(|entity| (entity.id, Uuid::new_v4()))
            .collect();
        let mut roots = Vec::new();
        let mut copies = Vec::with_capacity(self.entities.len());
        for entity in &self.entities {
            let mut copy = entity.clone();
            copy.id = new_ids
                .get(&entity.id)
                .copied()
                .unwrap_or_else(Uuid::new_v4);
            match entity.parent.and_then(|parent| new_ids.get(&parent)) {
                Some(&parent) => copy.parent = Some(parent),
                None => {
                    self.place_root(entity, &mut copy, document);
                    roots.push(copy.id);
                }
            }
            copies.push(copy);
        }
        (copies, roots)
    }

    /// Names and places `copy`, the copy of the copied root `original`.
    fn place_root(&self, original: &EntityData, copy: &mut EntityData, document: &SceneDocument) {
        copy.name = format!("{} (Copy)", original.name);
        let parent_here = original
            .parent
            .is_some_and(|p| document.get_entity(p).is_some());
        if parent_here {
            return;
        }
        copy.parent = None;
        if let Some(world) = self.world.get(&original.id) {
            copy.transform = *world;
        }
    }
}

/// Puts `entity` and everything under it into `into`, depth first, a parent before its
/// children and the children in the order of the document.
fn push_subtree(
    entity: &EntityData,
    children: &HashMap<Uuid, Vec<&EntityData>>,
    into: &mut Vec<EntityData>,
) {
    let mut passed = HashSet::new();
    let mut stack = vec![entity];
    while let Some(entity) = stack.pop() {
        if !passed.insert(entity.id) {
            continue;
        }
        into.push(entity.clone());
        if let Some(under) = children.get(&entity.id) {
            stack.extend(under.iter().rev());
        }
    }
}

/// The transform of a world matrix.
fn transform_of(matrix: glam::Mat4) -> Transform {
    let (scale, rotation, position) = matrix.to_scale_rotation_translation();
    Transform {
        position,
        rotation: rotation.normalize(),
        scale,
    }
}

impl EditorSession {
    /// Copies the selected entities and pastes the copies; the copied roots become the
    /// selection (REQ-EDITOR-265).
    ///
    /// The clipboard then holds the copied entities. Returns how many entities were added.
    pub fn duplicate_selected(&mut self) -> usize {
        if self.copy_selected() == 0 {
            return 0;
        }
        self.paste()
    }

    /// Copies the selected entities, each with everything under it, to the clipboard
    /// (REQ-EDITOR-265). Returns how many entities were copied.
    pub fn copy_selected(&mut self) -> usize {
        let Some(document) = self.active_document() else {
            return 0;
        };
        let clipboard = Clipboard::of(document, self.selection());
        if clipboard.entities.is_empty() {
            return 0;
        }
        log::info!("Copied {} entities", clipboard.entities.len());
        self.clipboard = clipboard;
        self.clipboard.entities.len()
    }

    /// The entities on the clipboard: each copied root followed by everything under it.
    #[must_use]
    pub fn clipboard(&self) -> &[EntityData] {
        &self.clipboard.entities
    }

    /// Pastes the clipboard into the active scene, as one undo step, and selects the copied
    /// roots (REQ-EDITOR-265).
    ///
    /// The copies get new ids; an instance stays an instance of the same scene, with the same
    /// changes. A copied root gets the suffix " (Copy)" and the place of its original: no
    /// offset, so that it can be moved from there. Returns how many entities were added.
    pub fn paste(&mut self) -> usize {
        let Some(document) = self.active_document() else {
            return 0;
        };
        let (copies, roots) = self.clipboard.copies(document);
        if copies.is_empty() {
            return 0;
        }
        let count = copies.len();
        if !self.execute_command(Box::new(PasteEntitiesCommand::new(copies))) {
            return 0;
        }
        log::info!("Pasted {count} entities");
        self.set_selection(roots);
        count
    }
}
