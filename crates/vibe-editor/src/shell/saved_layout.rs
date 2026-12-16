//! The pane layout in the form saved with the preferences.
//!
//! The saved form is a small description of its own, not the serde form of
//! [`egui_tiles::Tree`]: it holds only what the user arranged (which panes share a tab group,
//! which tab is open, how rows and columns divide their space), it does not change when
//! `egui_tiles` does, and as a nested description it cannot hold a cycle or a shared tile.
//!
//! A value that cannot be used — another version, a damaged value, an unknown pane, or a set
//! of panes other than the one of the default layout — is rejected with the reason, and the
//! shell then uses the default layout. A pane that came after the layout was saved
//! ([`Pane::ADDED_LATER`]) is added as a tab beside the Inspector (ADR-0127).

use egui_tiles::{Container, LinearDir, Tile, TileId, Tiles, Tree};
use serde::{Deserialize, Serialize};

use super::layout::{default_tree, tree_id, Pane};

/// The version of the saved form. A saved layout of another version is not used.
const VERSION: u32 = 1;

/// A saved pane layout.
#[derive(Serialize, Deserialize)]
struct SavedLayout {
    version: u32,
    root: Node,
}

/// A tile of the saved layout.
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Node {
    /// One pane.
    Pane { pane: Pane },
    /// A tab group; `active` is the index of the open tab.
    Tabs { active: usize, children: Vec<Node> },
    /// Children side by side, each with its share of the width.
    Row {
        shares: Vec<f32>,
        children: Vec<Node>,
    },
    /// Children one above the other, each with its share of the height.
    Column {
        shares: Vec<f32>,
        children: Vec<Node>,
    },
}

/// The saved form of `tree`, or `None` if it holds a grid, which the shell never creates.
pub(super) fn save(tree: &Tree<Pane>) -> Option<serde_json::Value> {
    let root = describe(&tree.tiles, tree.root?)?;
    serde_json::to_value(SavedLayout {
        version: VERSION,
        root,
    })
    .ok()
}

/// The layout described by `value`.
///
/// # Errors
///
/// Returns the reason when `value` is not a usable layout.
fn restore(value: &serde_json::Value) -> Result<Tree<Pane>, String> {
    let mut saved = SavedLayout::deserialize(value).map_err(|e| e.to_string())?;
    if saved.version != VERSION {
        return Err(format!("version {} instead of {VERSION}", saved.version));
    }
    for pane in Pane::ADDED_LATER {
        if !saved.root.has(pane) {
            saved.root.add_beside_inspector(pane);
        }
    }
    let mut tiles = Tiles::default();
    let mut panes = Vec::new();
    let root = build(&mut tiles, &saved.root, &mut panes)?;
    check_panes(&panes)?;
    Ok(Tree::new(tree_id(), root, tiles))
}

/// The layout described by `saved`, or the default layout when there is none or it cannot
/// be used.
pub(super) fn restore_or_default(saved: Option<&serde_json::Value>) -> Tree<Pane> {
    let Some(value) = saved else {
        return default_tree();
    };
    restore(value).unwrap_or_else(|reason| {
        log::warn!("The saved pane layout cannot be used ({reason}); using the default layout");
        default_tree()
    })
}

impl Node {
    /// Whether `pane` is in this tile or in a tile inside it.
    fn has(&self, pane: Pane) -> bool {
        match self {
            Node::Pane { pane: own } => *own == pane,
            Node::Tabs { children, .. }
            | Node::Row { children, .. }
            | Node::Column { children, .. } => children.iter().any(|child| child.has(pane)),
        }
    }

    /// Puts `pane` as the last tab of the tab group of the Inspector, or makes a tab group of
    /// the Inspector and `pane`, with the Inspector open. Returns whether the Inspector was
    /// found.
    fn add_beside_inspector(&mut self, pane: Pane) -> bool {
        let inspector = |node: &Node| {
            matches!(
                node,
                Node::Pane {
                    pane: Pane::Inspector
                }
            )
        };
        match self {
            Node::Pane { .. } if inspector(self) => {
                let children = vec![
                    Node::Pane {
                        pane: Pane::Inspector,
                    },
                    Node::Pane { pane },
                ];
                *self = Node::Tabs {
                    active: 0,
                    children,
                };
                true
            }
            Node::Pane { .. } => false,
            Node::Tabs { children, .. } if children.iter().any(inspector) => {
                children.push(Node::Pane { pane });
                true
            }
            Node::Tabs { children, .. }
            | Node::Row { children, .. }
            | Node::Column { children, .. } => children
                .iter_mut()
                .any(|child| child.add_beside_inspector(pane)),
        }
    }
}

/// Describes the tile `id` and everything in it.
fn describe(tiles: &Tiles<Pane>, id: TileId) -> Option<Node> {
    let describe_all = |children: &[TileId]| -> Option<Vec<Node>> {
        children
            .iter()
            .map(|&child| describe(tiles, child))
            .collect()
    };
    match tiles.get(id)? {
        Tile::Pane(pane) => Some(Node::Pane { pane: *pane }),
        Tile::Container(Container::Tabs(tabs)) => Some(Node::Tabs {
            active: tabs
                .active
                .and_then(|active| tabs.children.iter().position(|&c| c == active))
                .unwrap_or(0),
            children: describe_all(&tabs.children)?,
        }),
        Tile::Container(Container::Linear(linear)) => {
            let shares = linear.children.iter().map(|&c| linear.shares[c]).collect();
            let children = describe_all(&linear.children)?;
            Some(match linear.dir {
                LinearDir::Horizontal => Node::Row { shares, children },
                LinearDir::Vertical => Node::Column { shares, children },
            })
        }
        Tile::Container(Container::Grid(_)) => None,
    }
}

/// Inserts the tiles described by `node` and returns the id of its top tile. Every pane met
/// is added to `panes`.
fn build(tiles: &mut Tiles<Pane>, node: &Node, panes: &mut Vec<Pane>) -> Result<TileId, String> {
    match node {
        Node::Pane { pane } => {
            panes.push(*pane);
            Ok(tiles.insert_pane(*pane))
        }
        Node::Tabs { active, children } => {
            if *active >= children.len() {
                return Err(format!("open tab {active} of {}", children.len()));
            }
            let ids = build_all(tiles, children, panes)?;
            let active_id = ids[*active];
            let id = tiles.insert_tab_tile(ids);
            if let Some(Tile::Container(Container::Tabs(tabs))) = tiles.get_mut(id) {
                tabs.set_active(active_id);
            }
            Ok(id)
        }
        Node::Row { shares, children } => {
            build_linear(tiles, LinearDir::Horizontal, shares, children, panes)
        }
        Node::Column { shares, children } => {
            build_linear(tiles, LinearDir::Vertical, shares, children, panes)
        }
    }
}

/// Inserts a row or column whose children have the given shares.
fn build_linear(
    tiles: &mut Tiles<Pane>,
    dir: LinearDir,
    shares: &[f32],
    children: &[Node],
    panes: &mut Vec<Pane>,
) -> Result<TileId, String> {
    if shares.len() != children.len() {
        return Err(format!(
            "{} shares for {} tiles",
            shares.len(),
            children.len()
        ));
    }
    if let Some(share) = shares.iter().find(|s| !(s.is_finite() && **s > 0.0)) {
        return Err(format!("share {share} is not a positive number"));
    }
    let ids = build_all(tiles, children, panes)?;
    let id = tiles.insert_container(Container::new_linear(dir, ids.clone()));
    if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(id) {
        for (child, share) in ids.into_iter().zip(shares) {
            linear.shares.set_share(child, *share);
        }
    }
    Ok(id)
}

/// Inserts the children of a container, which must have at least one.
fn build_all(
    tiles: &mut Tiles<Pane>,
    children: &[Node],
    panes: &mut Vec<Pane>,
) -> Result<Vec<TileId>, String> {
    if children.is_empty() {
        return Err("a container without tiles".to_owned());
    }
    children
        .iter()
        .map(|child| build(tiles, child, panes))
        .collect()
}

/// Checks that `panes` holds every pane of the default layout once, and nothing else.
fn check_panes(panes: &[Pane]) -> Result<(), String> {
    let default = default_tree();
    let expected: Vec<Pane> = default.tiles.tiles().filter_map(pane_of).collect();
    for pane in &expected {
        match panes.iter().filter(|p| *p == pane).count() {
            1 => {}
            0 => return Err(format!("the {} pane is missing", pane.title())),
            _ => return Err(format!("the {} pane is there twice", pane.title())),
        }
    }
    if panes.len() != expected.len() {
        return Err("a pane that the default layout does not have".to_owned());
    }
    Ok(())
}

fn pane_of(tile: &Tile<Pane>) -> Option<Pane> {
    match tile {
        Tile::Pane(pane) => Some(*pane),
        Tile::Container(_) => None,
    }
}
