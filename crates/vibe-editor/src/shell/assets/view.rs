//! The layout of the Assets pane: the toolbar, the folder tree at the left, and at the right
//! the breadcrumbs over the grid or the list, or an empty state.

use egui::{Rect, Sense, Ui};

use super::breadcrumbs::{self, Trail};
use super::empty::{self, EmptyState};
use super::import::files_hovering;
use super::interact::new_folder_item;
use super::toolbar::{self, Choices};
use super::{format, grid, list, tree};
use super::{Action, AssetRequest, AssetsState, Content, Listing, ViewMode, TREE_WIDTH};
use crate::session::move_asset::is_asset;
use crate::session::EditorSession;
use crate::shell::icons;
use crate::shell::theme::tokens;

/// The pane without a project.
pub(super) fn no_project(ui: &mut Ui) {
    let rect = ui.available_rect_before_wrap();
    let state = EmptyState {
        glyph: icons::ASSETS,
        title: "No project is open",
        hint: "Open or create a project from the File menu to see its assets.",
        link: None,
    };
    empty::show(ui, rect, &state);
    ui.allocate_rect(rect, Sense::hover());
}

/// Draws the pane with the content folder read. Returns what the user did.
pub(super) fn show(ui: &mut Ui, session: &EditorSession, state: &mut AssetsState) -> Vec<Action> {
    let mut actions = Vec::new();
    let Some(content) = state.content.as_mut() else {
        return actions;
    };
    content.thumbnails.begin_frame(ui.ctx());
    let mut choices = Choices {
        search: &mut state.search,
        filter: &mut state.filter,
        view: &mut state.view,
        card: &mut state.card,
    };
    toolbar::show(ui, &mut choices, &mut actions);
    ui.add_space(tokens::SPACE_6);
    let line_y = ui.cursor().top();
    let stroke = egui::Stroke::new(1.0, tokens::LINE_SUBTLE);
    let full = ui
        .max_rect()
        .expand2(egui::vec2(tokens::PANE_MARGIN_X, 0.0));
    ui.painter().hline(full.x_range(), line_y, stroke);
    egui::Panel::left("assets_folders")
        .resizable(true)
        .default_size(TREE_WIDTH)
        .size_range(120.0..=400.0)
        .frame(egui::Frame::NONE.inner_margin(egui::Margin {
            right: tokens::SPACE_8 as i8,
            top: tokens::SPACE_4 as i8,
            ..Default::default()
        }))
        .show(ui, |ui| tree::show(ui, content, &mut actions));
    let shown = ViewMode::shown(state.view, state.card);
    let browse = Browse {
        search: &state.search,
        filter: state.filter,
        shown,
        card: state.card,
        selected: session.selected_asset_path.as_deref(),
    };
    ui.add_space(tokens::SPACE_2);
    right_side(ui, content, &browse, &mut actions);
    rename_key(ui, session, &mut actions);
    actions
}

/// F2 renames the file that is selected. Selecting an entity clears that selection, so the key
/// is that of the Hierarchy pane then (REQ-EDITOR-118).
fn rename_key(ui: &Ui, session: &EditorSession, actions: &mut Vec<Action>) {
    let selected = session.selected_asset_path.as_deref();
    let Some(file) = selected.filter(|file| is_asset(file)) else {
        return;
    };
    let is_busy = ui.ctx().text_edit_focused() || ui.memory(|m| m.top_modal_layer().is_some());
    if !is_busy && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::F2)) {
        actions.push(Action::Ask(AssetRequest::Rename(file.to_owned())));
    }
}

/// What the right side shows besides the content folder.
struct Browse<'a> {
    search: &'a str,
    filter: super::KindFilter,
    shown: ViewMode,
    card: f32,
    selected: Option<&'a std::path::Path>,
}

impl Browse<'_> {
    /// Whether the pane shows the matching files of the whole content folder.
    fn is_searching(&self) -> bool {
        !self.search.is_empty() || self.filter != super::KindFilter::All
    }
}

/// The breadcrumbs, then the grid or the list or an empty state.
fn right_side(ui: &mut Ui, content: &mut Content, browse: &Browse<'_>, actions: &mut Vec<Action>) {
    let reveal = content.reveal_entry.take();
    let tree = &content.tree;
    let root = &tree.entry.path;
    let root_name = &tree.entry.name;
    let (entries, trail, count) = if browse.is_searching() {
        let entries = tree.search(browse.search, browse.filter);
        let count = format!("{} found", entries.len());
        (entries, Trail::Search { root, root_name }, count)
    } else {
        let folder = tree.find(&content.current).unwrap_or(tree);
        let entries = folder.contents();
        let count = format::items(entries.len());
        let folder = &folder.entry.path;
        (
            entries,
            Trail::Folder {
                root,
                root_name,
                folder,
            },
            count,
        )
    };
    breadcrumbs::show(ui, &trail, &count, actions);
    ui.add_space(tokens::SPACE_4);
    let listing = Listing {
        entries,
        root,
        selected: browse.selected,
        reveal: reveal.as_deref(),
        card: browse.card,
    };
    let current = content.current.clone();
    let thumbnails = &mut content.thumbnails;
    egui::ScrollArea::vertical()
        .id_salt("assets_grid")
        // A drag on a tile drags the asset or nothing; it does not scroll.
        .scroll_source(
            egui::scroll_area::ScrollSource::SCROLL_BAR
                | egui::scroll_area::ScrollSource::MOUSE_WHEEL,
        )
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut area = Area {
                listing: &listing,
                browse,
                current: &current,
                thumbnails,
            };
            area.show(ui, actions);
        });
}

/// What the scrolled space of the pane shows.
struct Area<'a, 'b> {
    listing: &'a Listing<'a>,
    browse: &'a Browse<'a>,
    current: &'a std::path::Path,
    thumbnails: &'b mut super::Thumbnails,
}

impl Area<'_, '_> {
    /// The background, which selects no asset and has the menu of the folder, then the tiles,
    /// the rows or an empty state over it.
    fn show(&mut self, ui: &mut Ui, actions: &mut Vec<Action>) {
        let area = ui.available_rect_before_wrap();
        // The background lies under the tiles, so it is made first, as tall as the tiles
        // were in the last frame.
        let height_id = ui.scope_id().with("assets_content_height");
        let last_height = ui.data(|d| d.get_temp::<f32>(height_id)).unwrap_or(0.0);
        let behind = area.with_max_y(area.bottom().max(area.top() + last_height));
        let background = ui.interact(
            behind,
            ui.scope_id().with("assets_background"),
            Sense::click(),
        );
        let used = if self.listing.entries.is_empty() {
            empty_state(ui, area, self.browse, actions);
            area
        } else if self.browse.shown == ViewMode::List {
            list::show(ui, self.listing, self.thumbnails, actions)
        } else {
            grid::show(ui, self.listing, self.thumbnails, actions)
        };
        ui.data_mut(|d| d.insert_temp(height_id, used.height()));
        background_actions(&background, self.current, actions);
        let rest = Rect::from_min_max(egui::pos2(area.left(), used.bottom()), area.max);
        if rest.height() > 0.0 {
            ui.allocate_rect(rest, Sense::hover());
        }
        if files_hovering(ui) {
            drop_hint(ui, area, self.current);
        }
    }
}

/// The empty state of a folder with nothing in it, or of a search that found nothing.
fn empty_state(ui: &mut Ui, area: Rect, browse: &Browse<'_>, actions: &mut Vec<Action>) {
    let height = area.height().max(200.0);
    let rect = Rect::from_min_size(area.min, egui::vec2(area.width(), height));
    let clicked = if browse.is_searching() {
        let title = if browse.search.is_empty() {
            format!("No {} here", browse.filter.label().to_lowercase())
        } else {
            format!("Nothing matches \u{201c}{}\u{201d}", browse.search)
        };
        let state = EmptyState {
            glyph: icons::SEARCH,
            title: &title,
            hint: "Try other words, or another kind.",
            link: Some("Clear the search"),
        };
        empty::show(ui, rect, &state)
    } else {
        let state = EmptyState {
            glyph: icons::FOLDER_OPEN,
            title: "This folder is empty",
            hint: "Drop files here or Import",
            link: None,
        };
        empty::show(ui, rect, &state)
    };
    if clicked {
        actions.push(Action::ClearSearch);
    }
}

/// A click on the space around the tiles selects no asset; a right click opens the menu of the
/// folder shown.
fn background_actions(
    response: &egui::Response,
    current: &std::path::Path,
    actions: &mut Vec<Action>,
) {
    if response.clicked() {
        actions.push(Action::ClearSelection);
    }
    response.context_menu(|ui| {
        new_folder_item(ui, current, actions);
        if ui.button("Refresh").clicked() {
            actions.push(Action::Refresh);
        }
        if ui.button("Show in File Manager").clicked() {
            actions.push(Action::ShowInFileManager(current.to_path_buf()));
        }
    });
}

/// While files are dragged over the window: a frame of the accent around the grid and where
/// they will go.
fn drop_hint(ui: &Ui, area: Rect, current: &std::path::Path) {
    let rect = ui.clip_rect().intersect(area).shrink(2.0);
    let painter = ui.painter();
    painter.rect(
        rect,
        tokens::RADIUS_MENU,
        tokens::SCRIM,
        egui::Stroke::new(2.0, tokens::ACCENT),
        egui::StrokeKind::Inside,
    );
    let name = current
        .file_name()
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("Drop to import into {name}"),
        egui::TextStyle::Heading.resolve(ui.style()),
        tokens::TEXT_PRIMARY,
    );
}
