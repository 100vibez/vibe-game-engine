//! The rows of the tree: which entities are shown, in which order and how deep, with the
//! search applied (REQ-EDITOR-006, REQ-EDITOR-112).

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_scene::{ComponentTypes, EntityData, SceneDocument};

use crate::scene::ViewFlags;

use super::kind::Kind;

/// Whether a flag of the view is set on an entity: on the entity itself, on one of its
/// ancestors only, or on neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Flag {
    Off,
    /// An ancestor has it, and the entity follows.
    Above,
    On,
}

impl Flag {
    fn of(own: bool, above: Self) -> Self {
        match (own, above) {
            (true, _) => Self::On,
            (false, Self::Off) => Self::Off,
            (false, _) => Self::Above,
        }
    }
}

/// One visible row of the tree.
pub(super) struct Row {
    pub id: Uuid,
    pub name: String,
    pub parent: Option<Uuid>,
    pub depth: usize,
    /// Whether the entity has children, whether they are shown or not.
    pub has_children: bool,
    /// Whether the children are shown under the row.
    pub expanded: bool,
    pub kind: Kind,
    /// Whether the entity and all its ancestors are enabled.
    pub enabled: bool,
    /// Whether the name matches the search. A row that does not is shown only because an
    /// entity under it matches. Every row matches when there is no search.
    pub matches: bool,
    /// Whether the entity is hidden in the viewport.
    pub hidden: Flag,
    /// Whether the entity is locked in the viewport.
    pub locked: Flag,
}

/// The children of each entity in the order of the scene; the roots are under `None`. An
/// entity whose parent is not in the scene is a root here, so that it is listed.
struct Children<'a> {
    of: HashMap<Option<Uuid>, Vec<&'a EntityData>>,
}

impl<'a> Children<'a> {
    fn new(document: &'a SceneDocument) -> Self {
        let ids: HashSet<Uuid> = document.entities.iter().map(|entity| entity.id).collect();
        let mut of: HashMap<Option<Uuid>, Vec<&EntityData>> = HashMap::new();
        for entity in &document.entities {
            let parent = entity.parent.filter(|parent| ids.contains(parent));
            of.entry(parent).or_default().push(entity);
        }
        Self { of }
    }

    fn of(&self, parent: Option<Uuid>) -> &[&'a EntityData] {
        self.of.get(&parent).map_or(&[], Vec::as_slice)
    }
}

/// What decides which rows are shown.
pub(super) struct Filter<'a> {
    /// The entities whose children are hidden. Ignored while searching.
    pub collapsed: &'a HashSet<Uuid>,
    /// The search, in lower case; empty when there is none.
    pub search: &'a str,
    /// What is hidden and locked in the viewport.
    pub flags: Option<&'a ViewFlags>,
    /// The component types that the editor knows, which give the kinds that a game names.
    pub types: &'a ComponentTypes,
}

/// The rows of `document` in display order.
///
/// Without a search, the children of a collapsed entity are left out. With one, an entity is
/// shown when its name holds the search, ignoring case, and so is every ancestor of such an
/// entity; nothing else is.
pub(super) fn rows(document: &SceneDocument, filter: &Filter<'_>) -> Vec<Row> {
    let children = Children::new(document);
    let wanted = (!filter.search.is_empty()).then(|| matching(document, &children, filter));
    let mut walk = Walk {
        children: &children,
        filter,
        wanted: wanted.as_ref(),
        rows: Vec::new(),
    };
    let top = Above {
        enabled: true,
        hidden: Flag::Off,
        locked: Flag::Off,
    };
    for root in children.of(None) {
        walk.visit(root, 0, top);
    }
    walk.rows
}

/// What a row takes from the row of its parent.
#[derive(Clone, Copy)]
struct Above {
    enabled: bool,
    hidden: Flag,
    locked: Flag,
}

/// Whether `name` holds the search `search`, which is in lower case.
pub(super) fn name_matches(name: &str, search: &str) -> bool {
    name.to_lowercase().contains(search)
}

/// The entities shown by a search: those that match and their ancestors.
fn matching(
    document: &SceneDocument,
    children: &Children<'_>,
    filter: &Filter<'_>,
) -> HashSet<Uuid> {
    fn visit(
        entity: &EntityData,
        children: &Children<'_>,
        search: &str,
        wanted: &mut HashSet<Uuid>,
    ) -> bool {
        let mut any = name_matches(&entity.name, search);
        for child in children.of(Some(entity.id)) {
            any |= visit(child, children, search, wanted);
        }
        if any {
            wanted.insert(entity.id);
        }
        any
    }
    let mut wanted = HashSet::with_capacity(document.entities.len());
    for root in children.of(None) {
        visit(root, children, filter.search, &mut wanted);
    }
    wanted
}

struct Walk<'a, 'b> {
    children: &'a Children<'b>,
    filter: &'a Filter<'a>,
    /// While searching, the entities that are shown.
    wanted: Option<&'a HashSet<Uuid>>,
    rows: Vec<Row>,
}

impl Walk<'_, '_> {
    /// Adds the row of `entity` and those under it. A circle of parents is under no root,
    /// so the walk ends.
    fn visit(&mut self, entity: &EntityData, depth: usize, above: Above) {
        if self
            .wanted
            .is_some_and(|wanted| !wanted.contains(&entity.id))
        {
            return;
        }
        let children = self.children.of(Some(entity.id));
        let searching = self.wanted.is_some();
        let expanded = searching || !self.filter.collapsed.contains(&entity.id);
        let flags = self.filter.flags;
        let own = |test: fn(&ViewFlags, Uuid) -> bool| flags.is_some_and(|f| test(f, entity.id));
        let this = Above {
            enabled: above.enabled && entity.enabled,
            hidden: Flag::of(own(ViewFlags::is_hidden), above.hidden),
            locked: Flag::of(own(ViewFlags::is_locked), above.locked),
        };
        self.rows.push(Row {
            id: entity.id,
            name: entity.name.clone(),
            parent: entity.parent,
            depth,
            has_children: !children.is_empty(),
            expanded,
            kind: Kind::of(entity, self.filter.types),
            enabled: this.enabled,
            matches: !searching || name_matches(&entity.name, self.filter.search),
            hidden: this.hidden,
            locked: this.locked,
        });
        if expanded {
            for child in children {
                self.visit(child, depth + 1, this);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Floor; Player with Camera under it; Sun.
    fn scene() -> SceneDocument {
        let mut document = SceneDocument::new("Test");
        document.create_entity("Floor");
        let player = document.create_entity("Player");
        document
            .create_child_entity(player, "Camera")
            .expect("the parent exists");
        document.create_entity("Sun");
        document
    }

    fn names(rows: &[Row]) -> Vec<(&str, usize, bool)> {
        rows.iter()
            .map(|row| (row.name.as_str(), row.depth, row.matches))
            .collect()
    }

    #[test]
    fn req_editor_112_a_search_keeps_the_matches_and_their_ancestors() {
        let document = scene();
        let collapsed = HashSet::new();
        let filter = Filter {
            collapsed: &collapsed,
            search: "cam",
            flags: None,
            types: &ComponentTypes::default(),
        };
        let rows = rows(&document, &filter);
        assert_eq!(names(&rows), [("Player", 0, false), ("Camera", 1, true)]);
    }

    #[test]
    fn req_editor_112_a_search_shows_the_children_of_a_collapsed_entity() {
        let document = scene();
        let player = document.entities[1].id;
        let collapsed = HashSet::from([player]);
        let all = Filter {
            collapsed: &collapsed,
            search: "",
            flags: None,
            types: &ComponentTypes::default(),
        };
        assert_eq!(rows(&document, &all).len(), 3, "Camera is hidden");
        let search = Filter {
            collapsed: &collapsed,
            search: "camera",
            flags: None,
            types: &ComponentTypes::default(),
        };
        assert_eq!(rows(&document, &search).len(), 2);
    }

    #[test]
    fn req_editor_006_an_entity_whose_parent_is_missing_is_listed_as_a_root() {
        let mut document = scene();
        document.entities[2].parent = Some(Uuid::new_v4());
        let collapsed = HashSet::new();
        let filter = Filter {
            collapsed: &collapsed,
            search: "",
            flags: None,
            types: &ComponentTypes::default(),
        };
        let rows = rows(&document, &filter);
        assert_eq!(rows.len(), 4);
        assert!(rows.iter().all(|row| row.depth == 0));
    }
}
