//! The Assets pane: the files of the open project's content folder
//! (`docs/editor/design.md`, "Assets").
//!
//! A toolbar (Import, search, the filter by kind, the size of the tiles, grid or list,
//! Refresh); a tree of folders on the left; on the right the breadcrumbs of the folder shown
//! and its folders and files, as tiles or as a list. A search text or a filter turns the grid
//! into the matching files of the whole content folder. Files dropped on the window are
//! imported into the folder shown.
//!
//! [`scan`] reads the file system and draws nothing; the other modules draw.

mod breadcrumbs;
mod companions;
mod empty;
mod format;
mod grid;
mod import;
mod inspection;
mod interact;
mod kind;
mod list;
mod name_fit;
mod progress;
mod scan;
mod scenes;
mod search_field;
mod thumbnails;
mod toolbar;
mod tree;
mod view;
mod widgets;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use vibe_assets::AssetRoot;

use crate::project::ProjectState;
use crate::session::EditorSession;

use kind::{AssetKind, KindFilter};
use scan::{Entry, Folder};
use thumbnails::Thumbnails;

/// The default width of the folder tree, in points.
const TREE_WIDTH: f32 = 200.0;
/// The folder, inside the project's cache folder, that keeps the thumbnails.
const THUMBNAIL_CACHE_DIR: &str = "thumbnails";
/// The sizes of a tile's card that the slider offers, in points.
const CARD_SIZES: std::ops::RangeInclusive<f32> = 48.0..=160.0;
/// The size of a tile's card when the editor starts, in points.
const DEFAULT_CARD: f32 = 88.0;

/// Whether the pane shows tiles or rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ViewMode {
    /// Tiles with thumbnails.
    #[default]
    Grid,
    /// Rows in columns.
    List,
}

impl ViewMode {
    /// The smallest card of the grid, in points: under it the pane shows the list.
    const SMALLEST_GRID_CARD: f32 = 64.0;

    /// What the pane shows for the chosen `mode` and size of the cards.
    fn shown(mode: Self, card: f32) -> Self {
        if card < Self::SMALLEST_GRID_CARD {
            Self::List
        } else {
            mode
        }
    }
}

/// What the Assets pane remembers between frames.
pub(super) struct AssetsState {
    /// What was read from the content folder, if a project is open.
    content: Option<Content>,
    /// The search text.
    search: String,
    /// The filter by kind.
    filter: KindFilter,
    /// Grid or list, as chosen.
    view: ViewMode,
    /// The size of a tile's card, in points.
    card: f32,
    /// The folder into which the user asked to import, until the shell asks for the files.
    import_request: Option<PathBuf>,
    /// What the user asked to do with a file or a folder, until the shell takes it.
    request: Option<AssetRequest>,
    /// The pictures in work, as a task of the status bar.
    thumbnail_task: progress::ThumbnailTask,
    generation: u64,
    saves: u64,
    /// The identities that the pictures of the scenes were made with.
    identities: u64,
}

impl Default for AssetsState {
    fn default() -> Self {
        Self {
            content: None,
            search: String::new(),
            filter: KindFilter::All,
            view: ViewMode::Grid,
            card: DEFAULT_CARD,
            import_request: None,
            request: None,
            thumbnail_task: progress::ThumbnailTask::default(),
            generation: 0,
            saves: 0,
            identities: 0,
        }
    }
}

impl AssetsState {
    /// Tells the session how many pictures are in work, also while the pane is hidden. The
    /// shell calls it once per frame.
    pub(super) fn report_thumbnails(&mut self, session: &mut EditorSession) {
        let in_work = self.content.as_mut().map_or(0, |c| c.thumbnails.in_work());
        let now = std::time::Instant::now();
        self.thumbnail_task.report(session, in_work, now);
    }

    /// Reads the folder again after the imports that ended, and selects the first file the
    /// last of them made. The shell calls it once per frame.
    pub(super) fn take_imported(&mut self, session: &mut EditorSession) {
        let Some(content) = self.content.as_mut() else {
            return;
        };
        for imported in session.take_imported() {
            import::imported(session, content, imported.made);
        }
        for copy in session.take_duplicated() {
            self.show_copy(session, copy);
        }
    }

    /// Selects `copy`, which was just made, and scrolls to it. A search that does not find it
    /// ends, since it would hide the copy.
    fn show_copy(&mut self, session: &mut EditorSession, copy: PathBuf) {
        let Some(content) = self.content.as_mut() else {
            return;
        };
        content.refresh();
        let is_searching = !self.search.is_empty() || self.filter != KindFilter::All;
        let found = content.tree.search(&self.search, self.filter);
        if !(is_searching && found.iter().any(|entry| entry.path == copy)) {
            content.navigate(copy.parent().unwrap_or(&copy).to_owned());
            self.clear_search();
        }
        if let Some(content) = self.content.as_mut() {
            content.reveal_entry = Some(copy.clone());
        }
        session.select_asset(copy);
    }

    pub(super) fn take_request(&mut self) -> Option<AssetRequest> {
        self.request.take()
    }

    /// Reads the content folder again and shows `folder`, which was just made. A search ends,
    /// since it would hide the folder.
    pub(super) fn show_folder(&mut self, folder: PathBuf) {
        self.clear_search();
        if let Some(content) = &mut self.content {
            content.refresh();
            content.navigate(folder);
        }
    }

    fn clear_search(&mut self) {
        self.search.clear();
        self.filter = KindFilter::All;
    }

    /// Reads the content folder again after files changed. The folder shown stays.
    pub(super) fn read_again(&mut self) {
        if let Some(content) = &mut self.content {
            content.refresh();
        }
    }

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
    /// Whether the tree scrolls the row of `current` into view in the next frame.
    reveal: bool,
    /// The file whose tile or row scrolls into view in the next frame.
    reveal_entry: Option<PathBuf>,
    thumbnails: Thumbnails,
    inspection: inspection::Inspection,
}

impl Content {
    fn load(root: &Path, cache_dir: PathBuf, project: &AssetRoot) -> Self {
        Self {
            tree: scan::scan(root),
            current: root.to_path_buf(),
            expanded: HashSet::from([root.to_path_buf()]),
            reveal: false,
            reveal_entry: None,
            thumbnails: Thumbnails::new(cache_dir, project),
            inspection: inspection::Inspection::default(),
        }
    }

    /// Reads the content folder again, keeping the current folder, or the nearest one above it
    /// that still exists.
    fn refresh(&mut self) {
        self.tree = scan::scan(&self.tree.entry.path);
        let mut above = self.current.ancestors();
        let found = above.find(|folder| self.tree.find(folder).is_some());
        self.current = found.unwrap_or(&self.tree.entry.path).to_owned();
        self.thumbnails.clear();
        self.inspection = inspection::Inspection::default();
    }

    /// Shows `folder` in the grid, expands the tree down to it and scrolls its row into
    /// view (REQ-EDITOR-134).
    fn navigate(&mut self, folder: PathBuf) {
        let root = self.tree.entry.path.clone();
        for ancestor in folder.ancestors().skip(1) {
            if !ancestor.starts_with(&root) {
                break;
            }
            self.expanded.insert(ancestor.to_path_buf());
        }
        self.current = folder;
        self.reveal = true;
    }
}

/// What the grid or the list shows, and how.
struct Listing<'a> {
    entries: Vec<&'a Entry>,
    /// The content folder.
    root: &'a Path,
    selected: Option<&'a Path>,
    /// The file that scrolls into view.
    reveal: Option<&'a Path>,
    /// The size of a tile's card, in points.
    card: f32,
}

/// A file dragged from the grid. The Viewport pane accepts models and scenes, and the folders of
/// the pane accept every asset.
pub(super) enum DraggedAsset {
    /// A model file, which the viewport adds to the scene.
    Model(PathBuf),
    /// A scene file, which the viewport opens.
    Scene(PathBuf),
    /// Another asset, which a folder accepts, and a field of the Inspector that takes its
    /// ending.
    Other(PathBuf),
}

impl DraggedAsset {
    pub(super) fn path(&self) -> &Path {
        let (Self::Model(path) | Self::Scene(path) | Self::Other(path)) = self;
        path
    }
}

/// What the person asked to do with a file or a folder, which the shell does: it can need a
/// dialog.
pub(super) enum AssetRequest {
    /// Ask for a new name of the file.
    Rename(PathBuf),
    /// Move the file into the folder.
    Into(PathBuf, PathBuf),
    /// Ask for the name of a new folder in this one.
    NewFolder(PathBuf),
    /// Ask whether to delete the file.
    Delete(PathBuf),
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
    /// Make a copy of this file.
    Duplicate(PathBuf),
    /// Rename, move or delete a file, or make a folder.
    Ask(AssetRequest),
    /// Read the content folder again.
    Refresh,
    /// Empty the search text and choose all kinds.
    ClearSearch,
    /// Ask for files to import into the folder shown.
    RequestImport,
    /// Copy these files, dropped on the window, into the folder shown.
    Import(Vec<PathBuf>),
}

/// Draws the Assets pane.
pub(super) fn show(ui: &mut egui::Ui, session: &mut EditorSession, state: &mut AssetsState) {
    if state.content.is_none() {
        view::no_project(ui);
        return;
    }
    let mut actions = view::show(ui, session, state);
    actions.extend(import::dropped_files(ui));
    let Some(content) = state.content.as_mut() else {
        return;
    };
    for action in actions {
        match action {
            Action::ClearSearch => {
                state.search.clear();
                state.filter = KindFilter::All;
            }
            Action::Ask(request) => state.request = Some(request),
            Action::RequestImport => state.import_request = Some(content.current.clone()),
            action => apply(action, ui.ctx(), session, content),
        }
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

fn apply(action: Action, ctx: &egui::Context, session: &mut EditorSession, content: &mut Content) {
    match action {
        Action::Navigate(folder) => content.navigate(folder),
        Action::Toggle(folder) => {
            if !content.expanded.remove(&folder) {
                content.expanded.insert(folder);
            }
        }
        Action::Select(path) => session.select_asset(path),
        Action::Duplicate(file) => {
            session.duplicate_asset(&file);
        }
        Action::ClearSelection => session.selected_asset_path = None,
        Action::Open(entry) => match entry.kind {
            AssetKind::Folder => content.navigate(entry.path),
            AssetKind::Scene => {
                session.open_scene(&entry.path);
            }
            _ => {}
        },
        Action::CopyPath(path) => ctx.copy_text(path.display().to_string()),
        Action::ShowInFileManager(folder) => show_in_file_manager(&folder),
        Action::Refresh => {
            session.read_identities_again();
            content.refresh();
        }
        Action::Import(files) => import::import(session, content, &files),
        Action::ClearSearch | Action::RequestImport | Action::Ask(_) => {}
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
