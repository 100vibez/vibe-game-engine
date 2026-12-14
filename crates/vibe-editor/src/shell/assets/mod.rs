//! The Assets pane: the files of the open project's content folder.
//!
//! A tree of folders on the left, and on the right a grid with the folders and files of the
//! chosen folder. A search text or a type filter turns the grid into the matching files of the
//! whole content folder. Tiles select, open and have a context menu.
//!
//! [`scan`] reads the file system and draws nothing; [`tree`] and [`grid`] draw.

mod grid;
mod scan;
mod thumbnails;
mod tree;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::project::ProjectState;
use crate::session::EditorSession;

use scan::{AssetKind, Entry, Folder, TypeFilter};
use thumbnails::Thumbnails;

/// The default width of the folder tree, in points.
const TREE_WIDTH: f32 = 180.0;
/// The folder, inside the project's cache folder, that keeps the thumbnails.
const THUMBNAIL_CACHE_DIR: &str = "thumbnails";

/// What the Assets pane remembers between frames.
#[derive(Default)]
pub(super) struct AssetsState {
    /// What was read from the content folder, if a project is open.
    content: Option<Content>,
    /// The search text.
    search: String,
    /// The type filter.
    filter: TypeFilter,
}

impl AssetsState {
    /// Draws the pictures of the models that were read in the background. See
    /// [`crate::shell::EditorShell::render_model_thumbnails`].
    pub(super) fn render_model_thumbnails(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if let Some(content) = &mut self.content {
            content.thumbnails.render_models(device, queue);
        }
    }
}

/// The content folder of the open project, as read, and where the user is in it.
struct Content {
    tree: Folder,
    /// The folder whose contents the grid shows.
    current: PathBuf,
    /// The folders whose subfolders the tree shows.
    expanded: HashSet<PathBuf>,
    thumbnails: Thumbnails,
}

impl Content {
    fn load(root: &Path, cache_dir: PathBuf) -> Self {
        let mut content = Self {
            tree: scan::scan(root),
            current: root.to_path_buf(),
            expanded: HashSet::from([root.to_path_buf()]),
            thumbnails: Thumbnails::new(cache_dir),
        };
        if let Some(dir) = std::env::var_os("MOCK_ASSETS_DIR") {
            content.navigate(root.join(dir));
        }
        content
    }

    /// Reads the content folder again, keeping the current folder when it still exists.
    fn refresh(&mut self) {
        self.tree = scan::scan(&self.tree.entry.path);
        if self.tree.find(&self.current).is_none() {
            self.current.clone_from(&self.tree.entry.path);
        }
        self.thumbnails.clear();
    }

    /// Shows `folder` in the grid and expands the tree down to it.
    fn navigate(&mut self, folder: PathBuf) {
        let root = self.tree.entry.path.clone();
        for ancestor in folder.ancestors().skip(1) {
            if !ancestor.starts_with(&root) {
                break;
            }
            self.expanded.insert(ancestor.to_path_buf());
        }
        self.current = folder;
    }
}

/// An asset dragged from the grid, which the Viewport pane accepts.
pub(super) enum DraggedAsset {
    /// A model file, which the viewport adds to the scene.
    Model(PathBuf),
    /// A scene file, which the viewport opens.
    Scene(PathBuf),
}

/// What the user did in the pane this frame. Applied after the pane is drawn.
enum Action {
    /// Show this folder in the grid.
    Navigate(PathBuf),
    /// Show or hide the subfolders of this folder in the tree.
    Toggle(PathBuf),
    /// Select this file.
    Select(PathBuf),
    /// Select no asset.
    ClearSelection,
    /// Open a scene, or show a folder in the grid.
    Open(Entry),
    /// Put the full path on the clipboard.
    CopyPath(PathBuf),
    /// Open the folder in the system's file manager.
    ShowInFileManager(PathBuf),
    /// Read the content folder again.
    Refresh,
}

/// Draws the Assets pane.
pub(super) fn show(ui: &mut egui::Ui, session: &mut EditorSession, state: &mut AssetsState) {
    let Some(project) = &session.project else {
        state.content = None;
        ui.centered_and_justified(|ui| ui.weak("No project is open"));
        return;
    };
    let root = content_root(project);
    if state.content.as_ref().map(|c| &c.tree.entry.path) != Some(&root) {
        let cache_dir = project.paths.cache_dir.join(THUMBNAIL_CACHE_DIR);
        state.content = Some(Content::load(&root, cache_dir));
    }
    let Some(content) = state.content.as_mut() else {
        return;
    };
    content.thumbnails.begin_frame(ui.ctx());

    let mut actions = Vec::new();
    toolbar(ui, &mut state.search, &mut state.filter, &mut actions);
    egui::Panel::left("assets_folders")
        .resizable(true)
        .default_size(TREE_WIDTH)
        .show(ui, |ui| tree::show(ui, content, &mut actions));
    let view = grid::View {
        search: &state.search,
        filter: state.filter,
        selected: session.selected_asset_path.as_deref(),
    };
    grid::show(ui, content, &view, &mut actions);

    for action in actions {
        apply(action, ui.ctx(), session, content);
    }
}

/// The folder the pane shows: the project's first content folder, or its root if it has none.
fn content_root(project: &ProjectState) -> PathBuf {
    project
        .paths
        .primary_content_dir()
        .cloned()
        .unwrap_or_else(|| project.root.clone())
}

/// The search field, the type filters and the Refresh button.
fn toolbar(
    ui: &mut egui::Ui,
    search: &mut String,
    filter: &mut TypeFilter,
    actions: &mut Vec<Action>,
) {
    use super::theme::{self, ic};
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: 8,
            right: 8,
            top: 6,
            bottom: 6,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                let import = egui::Button::new(theme::icon_text(
                    ic::ADD,
                    "Import",
                    12.5,
                    theme::TEXT_2,
                    theme::TEXT,
                ))
                .fill(theme::BG_RAISED)
                .min_size(egui::vec2(0.0, 26.0));
                ui.add(import);
                ui.add_space(4.0);
                super::proto::search_field(ui, search, "Search assets", 220.0);
                let label = filter.label();
                let shown = if *filter == TypeFilter::All {
                    "All types"
                } else {
                    label
                };
                if super::proto::pill(ui, ic::FILTER, shown, true).clicked() {
                    let all = TypeFilter::ALL;
                    let i = all.iter().position(|f| f == filter).unwrap_or(0);
                    *filter = all[(i + 1) % all.len()];
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if super::proto::icon_button(ui, ic::REFRESH, false, "Refresh").clicked() {
                        actions.push(Action::Refresh);
                    }
                    super::proto::icon_button(ui, ic::LIST_VIEW, false, "List");
                    super::proto::icon_button(ui, ic::GRID, true, "Grid");
                    let mut size = 88.0_f32;
                    ui.add_sized(
                        [90.0, 20.0],
                        egui::Slider::new(&mut size, 48.0..=160.0).show_value(false),
                    );
                    ui.label(theme::icon(ic::TEXTURE, 13.0, theme::TEXT_3));
                });
            });
        });
}

fn apply(action: Action, ctx: &egui::Context, session: &mut EditorSession, content: &mut Content) {
    match action {
        Action::Navigate(folder) => content.navigate(folder),
        Action::Toggle(folder) => {
            if !content.expanded.remove(&folder) {
                content.expanded.insert(folder);
            }
        }
        Action::Select(path) => session.select_asset(path),
        Action::ClearSelection => session.selected_asset_path = None,
        Action::Open(entry) => match entry.kind {
            AssetKind::Folder => content.navigate(entry.path),
            AssetKind::Scene => {
                session.open_scene(&entry.path);
            }
            AssetKind::Model | AssetKind::Image | AssetKind::Other => {}
        },
        Action::CopyPath(path) => ctx.copy_text(path.display().to_string()),
        Action::ShowInFileManager(folder) => show_in_file_manager(&folder),
        Action::Refresh => content.refresh(),
    }
}

/// Opens `folder` in the system's file manager. This starts another program.
fn show_in_file_manager(folder: &Path) {
    if let Err(e) = open::that_detached(folder) {
        log::warn!(
            "Failed to open {} in the file manager: {e}",
            folder.display()
        );
    }
}
