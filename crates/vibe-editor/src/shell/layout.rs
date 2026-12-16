//! The panes of the editor and their default arrangement.

use egui_tiles::{Container, Tile, TileId, Tiles, Tree};
use serde::{Deserialize, Serialize};

/// A docked pane of the editor.
///
/// The saved pane layout names each pane by its variant name, so renaming a variant makes
/// saved layouts unusable: they then give the default layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pane {
    /// The entity tree of the active scene.
    Hierarchy,
    /// The 3D view of the active scene.
    Viewport,
    /// The properties of the selection.
    Inspector,
    /// The sky, sun, ambient light, fog and exposure of the active scene (REQ-EDITOR-270).
    Environment,
    /// The files of the project.
    Assets,
    /// The messages of the editor.
    Console,
}

impl Pane {
    /// Every pane, in the order of the Window menu.
    pub const ALL: [Pane; 6] = [
        Pane::Hierarchy,
        Pane::Viewport,
        Pane::Inspector,
        Pane::Environment,
        Pane::Assets,
        Pane::Console,
    ];

    /// The panes that came after the saved form of the layout: a saved layout without one of
    /// them gets it as a tab beside the Inspector (ADR-0127).
    pub(super) const ADDED_LATER: [Pane; 1] = [Pane::Environment];

    /// The title shown on the pane's tab.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Pane::Hierarchy => "Hierarchy",
            Pane::Viewport => "Viewport",
            Pane::Inspector => "Inspector",
            Pane::Environment => "Environment",
            Pane::Assets => "Assets",
            Pane::Console => "Console",
        }
    }
}

/// An arrangement of the panes that the Window menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutPreset {
    /// The default layout.
    Standard,
    /// The Viewport over the whole width, the other panes in a row under it.
    WideViewport,
    /// The Console in an area of its own under the Viewport, as high as the Viewport.
    Debug,
}

impl LayoutPreset {
    /// Every preset, in the order of the Window menu.
    pub const ALL: [Self; 3] = [Self::Standard, Self::WideViewport, Self::Debug];

    /// The text of the preset in the Window menu.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Standard => "Standard",
            Self::WideViewport => "Wide Viewport",
            Self::Debug => "Debug",
        }
    }

    /// The panes in this arrangement, all shown.
    pub(super) fn tree(self) -> Tree<Pane> {
        match self {
            Self::Standard => default_tree(),
            Self::WideViewport => wide_viewport_tree(),
            Self::Debug => debug_tree(),
        }
    }
}

/// The Viewport on top, and under it Hierarchy, a tab group of Assets and Console, and a tab
/// group of Inspector and Environment.
fn wide_viewport_tree() -> Tree<Pane> {
    let mut tiles = Tiles::default();
    let [hierarchy, viewport, inspector, environment, assets, console] =
        Pane::ALL.map(|p| tiles.insert_pane(p));

    let inspector = tiles.insert_tab_tile(vec![inspector, environment]);
    let files = tiles.insert_tab_tile(vec![assets, console]);
    let bottom = tiles.insert_horizontal_tile(vec![hierarchy, files, inspector]);
    set_shares(
        &mut tiles,
        bottom,
        &[(hierarchy, 0.25), (files, 0.5), (inspector, 0.25)],
    );
    let root = tiles.insert_vertical_tile(vec![viewport, bottom]);
    set_shares(&mut tiles, root, &[(viewport, 0.65), (bottom, 0.35)]);
    Tree::new(tree_id(), root, tiles)
}

/// A tab group of Hierarchy and Assets on the left, a tab group of Inspector and Environment
/// on the right, and between them the Viewport above the Console, each half of the height.
fn debug_tree() -> Tree<Pane> {
    let mut tiles = Tiles::default();
    let [hierarchy, viewport, inspector, environment, assets, console] =
        Pane::ALL.map(|p| tiles.insert_pane(p));

    let inspector = tiles.insert_tab_tile(vec![inspector, environment]);
    let left = tiles.insert_tab_tile(vec![hierarchy, assets]);
    let centre = tiles.insert_vertical_tile(vec![viewport, console]);
    set_shares(&mut tiles, centre, &[(viewport, 0.5), (console, 0.5)]);
    let root = tiles.insert_horizontal_tile(vec![left, centre, inspector]);
    set_shares(
        &mut tiles,
        root,
        &[(left, 0.2), (centre, 0.6), (inspector, 0.2)],
    );
    Tree::new(tree_id(), root, tiles)
}

/// The default layout: Hierarchy on the left, a tab group of Inspector and Environment on the
/// right, the Inspector open, and between them the Viewport above a tab group of Assets and
/// Console.
pub(super) fn default_tree() -> Tree<Pane> {
    let mut tiles = Tiles::default();
    let [hierarchy, viewport, inspector, environment, assets, console] =
        Pane::ALL.map(|p| tiles.insert_pane(p));

    let inspector = tiles.insert_tab_tile(vec![inspector, environment]);
    let bottom = tiles.insert_tab_tile(vec![assets, console]);
    let centre = tiles.insert_vertical_tile(vec![viewport, bottom]);
    set_shares(&mut tiles, centre, &[(viewport, 0.7), (bottom, 0.3)]);
    let root = tiles.insert_horizontal_tile(vec![hierarchy, centre, inspector]);
    set_shares(
        &mut tiles,
        root,
        &[(hierarchy, 0.2), (centre, 0.6), (inspector, 0.2)],
    );
    Tree::new(tree_id(), root, tiles)
}

/// Whether `pane` is shown: it is in the layout and not hidden.
pub(super) fn is_pane_shown(tree: &Tree<Pane>, pane: Pane) -> bool {
    let tile = tree.tiles.find_pane(&pane);
    tile.is_some_and(|tile| tree.is_visible(tile))
}

/// Hides `pane` if it is shown. Otherwise shows it and, in a group of tabs, brings it to
/// the front.
pub(super) fn toggle_pane(tree: &mut Tree<Pane>, pane: Pane) {
    let Some(tile) = tree.tiles.find_pane(&pane) else {
        return;
    };
    let show = !tree.is_visible(tile);
    tree.set_visible(tile, show);
    if show {
        tree.make_active(|id, _| id == tile);
    }
}

/// Shows `pane`, if it is in the layout, and in a group of tabs brings it to the front.
pub(super) fn show_pane(tree: &mut Tree<Pane>, pane: Pane) {
    let Some(tile) = tree.tiles.find_pane(&pane) else {
        return;
    };
    tree.set_visible(tile, true);
    tree.make_active(|id, _| id == tile);
}

/// The id of the tree of panes, the same for the default and a restored layout.
pub(super) fn tree_id() -> egui::Id {
    egui::Id::unique("editor_panes")
}

/// Sets how a row or column divides its space among its children.
fn set_shares(tiles: &mut Tiles<Pane>, container: TileId, shares: &[(TileId, f32)]) {
    if let Some(Tile::Container(Container::Linear(linear))) = tiles.get_mut(container) {
        for &(child, share) in shares {
            linear.shares.set_share(child, share);
        }
    }
}
