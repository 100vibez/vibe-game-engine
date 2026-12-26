//! The editor's interface on egui: the menu bar, the docked panes and the dialogs.
//!
//! [`EditorShell`] draws into an [`egui::Ui`] and changes an
//! [`EditorSession`]. It opens no window and uses no GPU
//! device, so tests drive it with `egui_kittest`. The window that hosts it is
//! [`crate::window`].

mod actions;
mod assets;
mod console;
mod console_log;
mod dialogs;
mod hierarchy;
pub mod icons;
mod inspector;
mod layout;
mod menu;
mod notifications;
mod pane_tabs;
mod panes;
mod play_frame;
mod play_input;
mod project_settings;
mod recording;
mod reveal;
mod saved_layout;
mod scene_tabs;
mod status;
mod status_message;
mod task_paint;
pub mod theme;
mod top_bar;
mod undo_place;
mod viewport;

use egui_tiles::Tree;

use crate::session::EditorSession;

pub use console_log::{ConsoleLog, CONSOLE_LEVELS};
pub use dialogs::{FilePicker, FileRequest};
pub use layout::{LayoutPreset, Pane};
pub use theme::install_theme;
pub(crate) use viewport::SELECTION_COLOUR;
pub use viewport::{DrawnMarker, MarkerLink, ViewportStats};

/// How often the shell looks at the program of the game while it runs.
const GAME_WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(100);

/// How often the shell looks at the work in the background of the session while it runs.
const WORK_WATCH_INTERVAL: std::time::Duration = std::time::Duration::from_millis(50);

/// What the viewport pane needs from, and reports to, the code that renders the scene.
pub struct ViewportLink {
    /// The texture that holds the rendered scene, once a renderer is attached.
    pub texture: Option<egui::TextureId>,
    /// The size of the picture in physical pixels, as of the last frame.
    pub size_px: [u32; 2],
    /// The rectangle of the picture in points, as of the last frame.
    pub rect: egui::Rect,
    /// What the window measures for the statistics of the pane (REQ-EDITOR-146).
    pub stats: ViewportStats,
    /// The markers that the pane drew, and how much of each the scene hides
    /// (REQ-EDITOR-157).
    pub markers: MarkerLink,
    /// The texture that holds the newest frame of a game that Play shows in the Viewport
    /// (REQ-EDITOR-250).
    pub game_texture: Option<egui::TextureId>,
    /// When the frames of the game were shown, for the statistics.
    pub game_stats: ViewportStats,
}

impl Default for ViewportLink {
    fn default() -> Self {
        Self {
            texture: None,
            size_px: [0, 0],
            rect: egui::Rect::NOTHING,
            stats: ViewportStats::default(),
            markers: MarkerLink::default(),
            game_texture: None,
            game_stats: ViewportStats::default(),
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
    viewport_state: viewport::ViewportState,
    /// Where the input goes while a game plays in the Viewport.
    play_input: play_input::PlayInput,
    hierarchy: hierarchy::HierarchyState,
    assets: assets::AssetsState,
    inspector: inspector::InspectorState,
    environment: inspector::EnvironmentState,
    console: ConsoleLog,
    dialogs: dialogs::DialogsState,
    /// The list of tasks and the toasts (`notifications`).
    notifications: notifications::NotificationsState,
    /// Whether the Project Settings window is open.
    project_settings_open: bool,
    exit_requested: bool,
    /// What Undo is for: it follows the pane that was used last.
    undo_place: undo_place::UndoPlace,
}

impl EditorShell {
    /// Creates the interface for `session`, with the pane layout saved in its preferences, or
    /// the default layout when none is saved or the saved one cannot be used.
    #[must_use]
    pub fn new(session: EditorSession) -> Self {
        let tree = saved_layout::restore_or_default(session.preferences.pane_layout.as_ref());
        Self {
            session,
            viewport: ViewportLink::default(),
            tree,
            viewport_state: viewport::ViewportState::default(),
            play_input: play_input::PlayInput::default(),
            hierarchy: hierarchy::HierarchyState::default(),
            assets: assets::AssetsState::default(),
            inspector: inspector::InspectorState::default(),
            environment: inspector::EnvironmentState::default(),
            console: ConsoleLog::default(),
            dialogs: dialogs::DialogsState::default(),
            notifications: notifications::NotificationsState::default(),
            project_settings_open: false,
            exit_requested: false,
            undo_place: undo_place::UndoPlace::default(),
        }
    }

    /// Draws the whole editor into `ui`, or only the welcome window while it is shown.
    pub fn ui(&mut self, ui: &mut egui::Ui) {
        self.ui_with_game_frame(ui, |_| {});
    }

    /// Take the frame to be displayed before projecting the tools. Swapping the
    /// texture afterwards would put the previous camera over the new picture.
    pub(crate) fn ui_with_game_frame(&mut self, ui: &mut egui::Ui, show: impl FnOnce(&mut Self)) {
        let ctx = ui.ctx().clone();
        self.watch_game(&ctx);
        if self.session.game_in_viewport() {
            show(self);
        }
        // Before the shortcuts: the keys of a game that has the input are not the editor's.
        self.viewport_state.focus_picture =
            self.play_input
                .route(&ctx, &mut self.session, self.viewport.rect);
        let editing = self.session.play_state().is_editing() && !self.dialogs.is_open();
        self.viewport_state.chooser.begin(&ctx, editing);
        if !self.viewport_state.chooser.active() {
            self.shortcuts(&ctx);
        }
        self.autosave(&ctx);
        self.watch_background_work(&ctx);
        self.assets.sync(&self.session, &ctx);
        if self.dialogs.welcome_shown() {
            self.collect_notices();
            self.welcome_ui(ui);
            return;
        }
        self.editor_ui(ui, &ctx);
        self.viewport_state.chooser.finish();
    }

    /// Draws the editor: its bars, the panes, the toasts and the dialogs.
    fn editor_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::top("top_bar")
            .exact_size(theme::tokens::TOP_BAR_HEIGHT)
            .frame(top_bar::frame())
            .show(ui, |ui| self.top_bar(ui));
        if !self.session.scenes.is_empty() {
            egui::Panel::top("scene_tabs")
                .exact_size(theme::tokens::TAB_STRIP_HEIGHT)
                .frame(scene_tabs::frame())
                .show_separator_line(false)
                .show(ui, |ui| self.scene_tabs(ui));
        }
        self.collect_notices();
        let open_task_list = self.notifications.take_task_list_request();
        let status = egui::Panel::bottom("status_bar")
            .exact_size(theme::tokens::STATUS_BAR_HEIGHT)
            .frame(status::frame())
            .show_separator_line(false)
            .show(ui, |ui| {
                status::show(ui, &self.session, &self.console, open_task_list)
            });
        if let Some(action) = status.inner {
            self.perform_notice(action);
        }
        let frame = egui::Frame::central_panel(ui.style()).inner_margin(theme::tokens::PANE_GAP);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let mut behavior = panes::PaneBehavior {
                session: &mut self.session,
                viewport: &mut self.viewport,
                viewport_state: &mut self.viewport_state,
                hierarchy: &mut self.hierarchy,
                assets: &mut self.assets,
                inspector: &mut self.inspector,
                environment: &mut self.environment,
                console: &mut self.console,
                undo_place: &mut self.undo_place,
            };
            self.tree.ui(&mut behavior, ui);
        });
        self.import_requested_assets();
        self.take_asset_request();
        self.assets.take_imported(&mut self.session);
        self.assets.sync(&self.session, ctx);
        self.assets.report_thumbnails(&mut self.session);
        self.toasts_ui(ctx, status.response.rect.top());
        self.project_settings_ui(ctx);
        self.dialogs_ui(ctx);
        self.session.remember_open_scenes();
    }

    /// The tabs of the open scenes, a strip that shows only while a scene is open: a click
    /// makes a scene the active one, and its close button or the middle button closes it,
    /// after the question about unsaved changes when it has any.
    fn scene_tabs(&mut self, ui: &mut egui::Ui) {
        match scene_tabs::show(ui, &self.session) {
            Some(scene_tabs::TabAction::Activate(tab_id)) => {
                self.session.activate_scene(tab_id);
            }
            Some(scene_tabs::TabAction::Close(tab_id)) => self.request_close_scene(tab_id),
            None => {}
        }
    }

    /// The title for the editor's window: the editor, the open project and the active
    /// scene, with `*` after a scene that would lose changes if it were closed.
    #[must_use]
    pub fn window_title(&self) -> String {
        status::window_title(&self.session)
    }

    /// Autosaves when it is due, and asks for a frame at the end of the interval, so that an
    /// editor that receives no input still autosaves.
    fn autosave(&mut self, ctx: &egui::Context) {
        if !self.session.is_autosave_on() {
            return;
        }
        self.session.autosave_if_due(std::time::Instant::now());
        // Never at once: an interval of zero would draw frames without a pause.
        let wait = self
            .session
            .autosave_interval()
            .max(std::time::Duration::from_secs(1));
        ctx.request_repaint_after(wait);
    }

    /// Moves the output of the program of the game to the Console, and asks for frames
    /// while it runs, so that its lines and its end are shown without input; and follows
    /// the build in the background (REQ-EDITOR-257).
    fn watch_game(&mut self, ctx: &egui::Context) {
        self.session.update_game();
        if self.session.game_running() {
            ctx.request_repaint_after(GAME_WATCH_INTERVAL);
        }
        // A build that runs or is due; the watch wakes the window itself when it sees a change.
        if let Some(wait) = self.session.background_build_wake() {
            ctx.request_repaint_after(wait);
        }
    }

    /// Moves the progress of the session's work in the background to the status bar, ends
    /// the work that is done, and asks for frames while some runs. A project that failed to
    /// open in the background shows the project browser with the reason.
    fn watch_background_work(&mut self, ctx: &egui::Context) {
        // Another program can have moved assets while it had the focus.
        let focused = |event: &egui::Event| matches!(event, egui::Event::WindowFocused(true));
        if ctx.input(|input| input.events.iter().any(focused)) {
            self.session.read_identities_again();
        }
        self.session.update_background_work();
        if self.session.background_work_runs() {
            ctx.request_repaint_after(WORK_WATCH_INTERVAL);
        }
        if let Some((path, error)) = self.session.take_failed_open() {
            self.show_failed_open(&path, &error);
        }
    }

    /// The work of a frame that must not wait for a picture: autosave, the program of the
    /// game and the list of the open scenes. The window calls it when it cannot draw, for
    /// example while it is hidden, minimised or covered, and so draws no frame.
    pub fn run_without_frame(&mut self, now: std::time::Instant) {
        self.session.autosave_if_due(now);
        self.session.update_game();
        self.session.update_background_work();
        // The output of the game would gather in the session while no frame is drawn.
        self.collect_notices();
        self.session.remember_open_scenes();
    }

    /// Puts the panes back in the default layout.
    pub fn reset_layout(&mut self) {
        self.tree = layout::default_tree();
    }

    /// Draws the pictures of the models in the Assets pane that are ready to be drawn, at
    /// most one per call. The window calls it once per frame with its GPU; without these
    /// calls a model shows a picture only when one is in the project's cache folder.
    pub fn render_model_thumbnails(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.assets.render_model_thumbnails(device, queue);
    }

    /// Lends the window GPU for at most one saved scene or studio picture this frame.
    pub fn render_asset_thumbnails(
        &mut self,
        instance: &wgpu::Instance,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) {
        self.assets
            .render_asset_thumbnails(instance, adapter, device, queue);
    }

    /// Writes the current pane layout into the session's preferences, so that
    /// [`EditorSession::save_preferences`] saves it and the next [`EditorShell::new`] restores
    /// it.
    pub fn store_layout(&mut self) {
        self.session.keep_view();
        self.session.remember_open_scenes();
        self.session.preferences.pane_layout = saved_layout::save(&self.tree);
    }

    /// Whether the editor should close: the user asked to, and answered for every scene with
    /// unsaved changes (see [`EditorShell::request_exit`]).
    #[must_use]
    pub fn exit_requested(&self) -> bool {
        self.exit_requested
    }

    /// Moves the session's new messages to the console, which drops the oldest lines over
    /// its limit. It runs every frame, also while the Console pane is hidden.
    fn collect_notices(&mut self) {
        self.console.extend(self.session.take_notices());
    }
}
