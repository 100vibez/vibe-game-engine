//! The editor's interface on egui: the menu bar and the docked panes.
//!
//! [`EditorShell`] draws into an [`egui::Ui`] and changes an
//! [`EditorSession`]. It opens no window and uses no GPU
//! device, so tests drive it with `egui_kittest`. The window that hosts it is
//! [`crate::window`].

mod assets;
mod fonts;
mod hierarchy;
mod inspector;
mod layout;
mod menu;
mod panes;

use egui_tiles::Tree;

use crate::session::{EditorSession, Notice};

pub use fonts::install_fonts;
pub use layout::Pane;

/// The most console lines the shell keeps.
const MAX_CONSOLE_LINES: usize = 1000;

/// What the viewport pane needs from, and reports to, the code that renders the scene.
pub struct ViewportLink {
    /// The texture that holds the rendered scene, once a renderer is attached.
    pub texture: Option<egui::TextureId>,
    /// The size of the pane in physical pixels, as of the last frame.
    pub size_px: [u32; 2],
    /// The rectangle of the pane in points, as of the last frame.
    pub rect: egui::Rect,
}

impl Default for ViewportLink {
    fn default() -> Self {
        Self {
            texture: None,
            size_px: [0, 0],
            rect: egui::Rect::NOTHING,
        }
    }
}

/// The editor's interface: a session, the layout of the panes and what they show.
pub struct EditorShell {
    /// The editor's state and operations.
    pub session: EditorSession,
    /// The link between the viewport pane and the scene renderer.
    pub viewport: ViewportLink,
    tree: Tree<Pane>,
    hierarchy: hierarchy::HierarchyState,
    assets: assets::AssetsState,
    inspector: inspector::InspectorState,
    console: Vec<Notice>,
    exit_requested: bool,
}

impl EditorShell {
    /// Creates the interface for `session`, with the default layout.
    #[must_use]
    pub fn new(session: EditorSession) -> Self {
        Self {
            session,
            viewport: ViewportLink::default(),
            tree: layout::default_tree(),
            hierarchy: hierarchy::HierarchyState::default(),
            assets: assets::AssetsState::default(),
            inspector: inspector::InspectorState::default(),
            console: Vec::new(),
            exit_requested: false,
        }
    }

    /// Draws the whole editor into `ui`.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("menu_bar").show(ui, |ui| self.menu_bar(ui));
        self.collect_notices();
        egui::CentralPanel::default().show(ui, |ui| {
            let mut behavior = panes::PaneBehavior {
                session: &mut self.session,
                viewport: &mut self.viewport,
                hierarchy: &mut self.hierarchy,
                assets: &mut self.assets,
                inspector: &mut self.inspector,
                console: &self.console,
            };
            self.tree.ui(&mut behavior, ui);
        });
    }

    /// Puts the panes back in the default layout.
    pub fn reset_layout(&mut self) {
        self.tree = layout::default_tree();
    }

    /// Whether the user asked to close the editor.
    #[must_use]
    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// Moves the session's new messages to the console, dropping the oldest lines over the
    /// limit.
    fn collect_notices(&mut self) {
        self.console.extend(self.session.take_notices());
        let excess = self.console.len().saturating_sub(MAX_CONSOLE_LINES);
        self.console.drain(..excess);
    }
}
