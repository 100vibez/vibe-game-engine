//! The project browser (REQ-EDITOR-200 to REQ-EDITOR-203; `docs/editor/design.md`, "Project
//! browser"): the editor's mark beside two pages, the recent projects and a new project.
//!
//! At start, without a project, it is the welcome window: it fills the editor's window, with
//! nothing behind it to go back to. From the File menu it is a dialog over the editor, which
//! Cancel, Escape or a click beside it closes.

mod create;
mod empty;
mod fit;
mod footer;
mod projects;
mod row;
mod search;
mod sidebar;

use std::path::{Path, PathBuf};

use egui::{pos2, vec2, Rect, Sense, Stroke, Ui, Vec2};

pub(super) use create::{CreateAction, CreateForm};
use footer::{Footer, FooterClick};
use projects::{ListAction, ListState};

use crate::recent_projects::RecentProject;
use crate::shell::theme::tokens;

/// The size of the browser as a dialog, in points.
const DIALOG_SIZE: Vec2 = vec2(880.0, 560.0);
/// The size of the welcome window, in points: the editor's window takes it while the welcome
/// window is shown (REQ-EDITOR-200).
pub(in crate::shell) const WELCOME_SIZE: Vec2 = vec2(960.0, 620.0);
/// The least space kept around the browser in the editor's window, in points.
const WINDOW_MARGIN: f32 = tokens::SPACE_16;
/// The space around a page, in points.
const PAGE_MARGIN: Vec2 = vec2(tokens::SPACE_24, tokens::SPACE_24);

/// The pages of the browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Page {
    /// The recent projects.
    Projects,
    /// A new project.
    Create,
}

/// What the project browser remembers while it is open.
pub(super) struct BrowserState {
    /// The browser is the welcome window: it fills the window and cannot be cancelled.
    pub welcome: bool,
    /// The page shown.
    pub page: Page,
    list: ListState,
    /// The new project.
    pub form: CreateForm,
    /// Why the last attempt to open a project failed.
    pub error: Option<String>,
    /// The project that opens in the background while the browser waits for it.
    pub opening: Option<PathBuf>,
}

impl BrowserState {
    /// A browser that shows `page`, whose new project is made in `location`.
    pub fn new(welcome: bool, page: Page, location: &Path) -> Self {
        Self {
            welcome,
            page,
            list: ListState::default(),
            form: CreateForm::new(location),
            error: None,
            opening: None,
        }
    }

    /// Shows `page`. The name of a new project takes the keyboard's focus.
    pub fn show_page(&mut self, page: Page) {
        if page == Page::Create && self.page != page {
            self.form.focus_requested = false;
        }
        self.page = page;
    }
}

/// What the user chose in the project browser.
pub(super) enum BrowserAction {
    /// Open the project in this folder.
    Open(PathBuf),
    /// Choose a project folder in a file dialog.
    OpenOther,
    /// Remove the project in this folder from the recent projects.
    Forget(PathBuf),
    /// Create the project of the form.
    Create,
    /// Choose the location of the new project in a file dialog.
    Browse,
    /// Close the browser.
    Close,
}

/// Draws the browser as a dialog over the editor.
pub(super) fn show_dialog(
    ctx: &egui::Context,
    state: &mut BrowserState,
    projects: &[RecentProject],
) -> Option<BrowserAction> {
    let mut action = None;
    let room = ctx.content_rect().size() - Vec2::splat(2.0 * WINDOW_MARGIN);
    let modal = egui::Modal::new(egui::Id::unique("project_browser"))
        .frame(egui::Frame::NONE)
        .show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(DIALOG_SIZE.min(room), Sense::hover());
            action = card(ui, (rect, true), state, projects);
        });
    if action.is_none() && modal.should_close() {
        action = Some(BrowserAction::Close);
    }
    action
}

/// Draws the browser as the welcome window: over the whole of `ui` when the editor's window
/// is about its size, as the window takes it, and else as a card in its middle. Escape on the
/// page of a new project goes back to the recent projects.
pub(super) fn show_welcome(
    ui: &mut Ui,
    state: &mut BrowserState,
    projects: &[RecentProject],
) -> Option<BrowserAction> {
    let area = ui.max_rect();
    let room = area.size() - Vec2::splat(2.0 * WINDOW_MARGIN);
    let fills = area.width() <= WELCOME_SIZE.x + 2.0 * WINDOW_MARGIN
        && area.height() <= WELCOME_SIZE.y + 2.0 * WINDOW_MARGIN;
    let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    if escape && state.page == Page::Create {
        state.show_page(Page::Projects);
    }
    if fills {
        return card(ui, (area, false), state, projects);
    }
    let rect = Rect::from_center_size(area.center(), WELCOME_SIZE.min(room));
    card(ui, (rect, true), state, projects)
}

/// The browser in `rect`: its side and the page shown. A `framed` card has the corners,
/// outline and shadow of a window; one that fills the editor's window has the window's own.
fn card(
    ui: &mut Ui,
    (rect, framed): (Rect, bool),
    state: &mut BrowserState,
    projects: &[RecentProject],
) -> Option<BrowserAction> {
    let painter = ui.painter();
    let radius = if framed { tokens::RADIUS_WINDOW } else { 0 };
    if framed {
        painter.add(tokens::SHADOW.as_shape(rect, tokens::RADIUS_WINDOW));
        let outline = if state.welcome {
            tokens::LINE_SUBTLE
        } else {
            tokens::LINE_STRONG
        };
        painter.rect(
            rect,
            radius,
            tokens::BG_PANEL,
            Stroke::new(1.0, outline),
            egui::StrokeKind::Outside,
        );
    } else {
        painter.rect_filled(rect, radius, tokens::BG_PANEL);
    }
    let side = rect.with_max_x(rect.left() + sidebar::WIDTH);
    let mut page = state.page;
    sidebar::show(ui, side, radius, &mut page);
    state.show_page(page);
    let footer = Rect::from_min_max(pos2(side.right(), rect.bottom() - footer::HEIGHT), rect.max);
    let body = Rect::from_min_max(
        side.right_top() + PAGE_MARGIN,
        pos2(
            rect.right() - PAGE_MARGIN.x,
            footer.top() - tokens::SPACE_12,
        ),
    );
    match state.page {
        Page::Projects if projects.is_empty() => empty::show(ui, body, footer, state),
        Page::Projects => projects_page(ui, body, footer, state, projects),
        Page::Create => create_page(ui, body, footer, state),
    }
}

/// The recent projects and their footer.
fn projects_page(
    ui: &mut Ui,
    body: Rect,
    footer_rect: Rect,
    state: &mut BrowserState,
    projects: &[RecentProject],
) -> Option<BrowserAction> {
    let mut action = None;
    let open_other = |ui: &mut Ui| {
        let button = egui::Button::new("Open Other...").min_size(vec2(0.0, tokens::ROW_HEIGHT));
        if ui.add(button).clicked() {
            action = Some(BrowserAction::OpenOther);
        }
    };
    let listed = projects::show(ui, body, &mut state.list, projects, open_other);
    let selected = state.list.selected().cloned();
    let missing = selected.as_ref().is_some_and(|p| state.list.is_missing(p));
    let busy = state.opening.as_ref().map(|path| opening_text(path));
    let footer = Footer {
        hint: "\u{2191} \u{2193} to choose, Enter to open, Delete to remove from the list",
        error: state.error.as_deref(),
        busy: busy.as_deref(),
        primary: Some("Open"),
        primary_enabled: selected.is_some() && !missing && busy.is_none(),
        primary_disabled_reason: "The folder of this project is gone",
        cancel: !state.welcome,
    };
    let clicked = footer::show(ui, footer_rect, &footer);
    let listed = match (clicked, listed) {
        (Some(FooterClick::Cancel), _) => return Some(BrowserAction::Close),
        (Some(FooterClick::Primary), _) => selected.map(|path| state.list.open(&path)),
        (None, listed) => listed,
    };
    match listed {
        Some(ListAction::Open(path)) if state.opening.is_none() => Some(BrowserAction::Open(path)),
        Some(ListAction::Open(_)) => None,
        Some(ListAction::Forget(path)) => Some(BrowserAction::Forget(path)),
        Some(ListAction::Missing(path)) => {
            let gone = format!("No project is in {} any more", path.display());
            state.error = Some(gone);
            None
        }
        None => action,
    }
}

/// The text beside the spinner while the project in `path` opens.
fn opening_text(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    format!("Opening {name}\u{2026}")
}

/// The page of a new project and its footer.
fn create_page(
    ui: &mut Ui,
    body: Rect,
    footer_rect: Rect,
    state: &mut BrowserState,
) -> Option<BrowserAction> {
    let created = create::show(ui, body, &mut state.form);
    let busy = state.opening.as_ref().map(|path| opening_text(path));
    let footer = Footer {
        hint: "Enter to create",
        error: state.form.error.as_deref(),
        busy: busy.as_deref(),
        primary: Some("Create"),
        primary_enabled: busy.is_none(),
        primary_disabled_reason: "A project is opening",
        cancel: !state.welcome,
    };
    match (footer::show(ui, footer_rect, &footer), created) {
        (Some(FooterClick::Cancel), _) => Some(BrowserAction::Close),
        (Some(FooterClick::Primary), _) | (None, Some(CreateAction::Create)) => {
            Some(BrowserAction::Create)
        }
        (None, Some(CreateAction::Browse)) => Some(BrowserAction::Browse),
        (None, None) => None,
    }
}
