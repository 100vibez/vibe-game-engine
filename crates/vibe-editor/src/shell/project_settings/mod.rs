//! The Project Settings window: the render settings of the open project (REQ-EDITOR-096,
//! ADR-0045), as a window of the design (REQ-EDITOR-217, REQ-EDITOR-218).
//!
//! A header with the title and a close button; at the left a search field and the list of
//! categories; at the right the settings of every category, each category a section that the
//! list scrolls to; under them where the settings are kept. A value that differs from the
//! choices of a new project has a mark at the left of its name and a button that puts it
//! back; each section puts all of its values back.
//!
//! Each change is in the next picture of the viewport and written to the project's file at
//! once.

mod page;
mod table;

use vibe_engine::renderer::RenderChoices;

use crate::session::{EditorSession, RenderSource};
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

use super::EditorShell;

/// The size of the window when it first opens.
const DEFAULT_SIZE: egui::Vec2 = egui::vec2(760.0, 520.0);
/// The smallest that the window can be made.
const MIN_SIZE: egui::Vec2 = egui::vec2(560.0, 360.0);
/// The height of the header and of the footer of the window.
const BAR_HEIGHT: f32 = 44.0;
/// The width of the list of categories.
const SIDEBAR_WIDTH: f32 = 196.0;

/// What the window remembers between frames: the search and the category to show.
#[derive(Clone, Default)]
struct WindowState {
    search: String,
    /// The category whose section the page scrolls to in the next frame.
    scroll_to: Option<usize>,
    /// The category whose section is at the top of the page.
    current: usize,
}

impl EditorShell {
    /// Shows the Project Settings window, while a project is open.
    pub fn show_project_settings(&mut self) {
        self.project_settings_open = self.session.project.is_some();
    }

    /// Draws the Project Settings window when it is open, and writes a change of the
    /// settings to the project.
    pub(super) fn project_settings_ui(&mut self, ctx: &egui::Context) {
        if self.session.project.is_none() {
            self.project_settings_open = false;
        }
        if !self.project_settings_open {
            return;
        }
        let mut open = true;
        let mut choices = self.session.render_choices().clone();
        let id = egui::Id::unique("project_settings");
        let mut state: WindowState = ctx.data(|data| data.get_temp(id)).unwrap_or_default();
        let frame = theme::dialog_frame().inner_margin(0).fill(tokens::BG_PANEL);
        egui::Window::new("Project Settings")
            .id(id)
            .title_bar(false)
            .frame(frame)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .default_size(DEFAULT_SIZE)
            .min_size(MIN_SIZE)
            .resizable(true)
            .show(ctx, |ui| {
                let session = &self.session;
                window_body(ui, session, &mut state, &mut choices, &mut open);
            });
        ctx.data_mut(|data| data.insert_temp(id, state));
        self.project_settings_open = open;
        if &choices != self.session.render_choices() {
            self.session.set_render_choices(choices);
        }
    }
}

/// The header, the list and the page side by side, and the footer.
fn window_body(
    ui: &mut egui::Ui,
    session: &EditorSession,
    state: &mut WindowState,
    choices: &mut RenderChoices,
    open: &mut bool,
) {
    ui.set_min_size(ui.available_size());
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    header(ui, session, open);
    let footer_top = ui.max_rect().bottom() - BAR_HEIGHT;
    let body = egui::Rect::from_x_y_ranges(ui.max_rect().x_range(), ui.cursor().top()..=footer_top);
    let sidebar = body.with_max_x(body.left() + SIDEBAR_WIDTH);
    let page = body.with_min_x(sidebar.right());
    let categories = table::categories();
    let defaults = RenderChoices::for_new_project();
    let mut page_ui = ui.new_child(egui::UiBuilder::new().max_rect(page));
    page::page(&mut page_ui, &categories, state, choices, &defaults);
    let mut side_ui = ui.new_child(egui::UiBuilder::new().max_rect(sidebar));
    page::sidebar(&mut side_ui, &categories, state, choices);
    let line = egui::Stroke::new(1.0, tokens::LINE_SUBTLE);
    ui.painter().vline(sidebar.right(), body.y_range(), line);
    let footer_rect =
        egui::Rect::from_x_y_ranges(body.x_range(), footer_top..=ui.max_rect().bottom());
    let mut footer_ui = ui.new_child(egui::UiBuilder::new().max_rect(footer_rect));
    footer(&mut footer_ui, session, choices);
    ui.allocate_rect(ui.max_rect(), egui::Sense::hover());
}

/// The title, the name of the project and the close button, over a line.
fn header(ui: &mut egui::Ui, session: &EditorSession, open: &mut bool) {
    let rect = egui::Rect::from_min_size(
        ui.max_rect().min,
        egui::vec2(ui.max_rect().width(), BAR_HEIGHT),
    );
    let mut bar = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(egui::vec2(tokens::SPACE_16, 0.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    bar.spacing_mut().item_spacing.x = tokens::SPACE_8;
    title(&mut bar);
    let project = session.project.as_ref();
    if let Some(project) = project {
        let name = &project.descriptor.project.name;
        bar.label(egui::RichText::new(name).color(tokens::TEXT_SECONDARY));
    }
    bar.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if page::icon_button(ui, icons::CLOSE, "Close Project Settings", true).clicked() {
            *open = false;
        }
    });
    let line = egui::Stroke::new(1.0, tokens::LINE_SUBTLE);
    ui.painter().hline(rect.x_range(), rect.bottom(), line);
    ui.allocate_rect(rect, egui::Sense::hover());
}

/// The icon and the title. The window is named "Project Settings" for assistive technology
/// already, so the title is painted, not a label of its own.
fn title(ui: &mut egui::Ui) {
    let font = egui::FontId::new(theme::HEADING_SIZE, theme::semibold());
    let galley =
        ui.painter()
            .layout_no_wrap("Project Settings".to_owned(), font, tokens::TEXT_PRIMARY);
    let icon_room = tokens::ICON_SIZE_PLAY + tokens::SPACE_8;
    let size = egui::vec2(icon_room + galley.size().x, BAR_HEIGHT);
    let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
    let painter = ui.painter();
    painter.text(
        egui::pos2(rect.left(), rect.center().y),
        egui::Align2::LEFT_CENTER,
        icons::SETTINGS,
        theme::icon_font(tokens::ICON_SIZE_PLAY, false),
        tokens::TEXT_SECONDARY,
    );
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley(
        egui::pos2(rect.left() + icon_room, top),
        galley,
        tokens::TEXT_PRIMARY,
    );
}

/// Where the settings are kept, and what the renderer refuses, over the bottom of the
/// window.
fn footer(ui: &mut egui::Ui, session: &EditorSession, choices: &RenderChoices) {
    let rect = ui.max_rect();
    let line = egui::Stroke::new(1.0, tokens::LINE_SUBTLE);
    ui.painter().hline(rect.x_range(), rect.top(), line);
    let inner = rect.shrink2(egui::vec2(tokens::SPACE_16, 0.0));
    let mut row = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(inner)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    row.spacing_mut().item_spacing.x = tokens::SPACE_6;
    let (icon, colour, text) = match choices.config().validate() {
        Err(error) => (
            icons::WARNING,
            tokens::STATE_WARNING,
            format!("The renderer refuses this frame: {error}"),
        ),
        Ok(()) => (icons::FILE, tokens::TEXT_SECONDARY, file_text(session)),
    };
    row.label(
        egui::RichText::new(icon)
            .font(theme::icon_font(tokens::ICON_SIZE_SMALL, false))
            .color(colour),
    );
    let note = egui::RichText::new(text)
        .size(theme::SMALL_SIZE)
        .color(tokens::TEXT_SECONDARY);
    row.add(egui::Label::new(note).truncate()).on_hover_text(
        "The game and the viewport draw with these settings. Features that a game adds in \
         code are not drawn in the viewport.",
    );
}

/// Where the settings are kept, against the folder of the project.
fn file_text(session: &EditorSession) -> String {
    let file = session.rendering_file().unwrap_or_default();
    let root = session.asset_folder();
    let shown = file
        .strip_prefix(&root)
        .unwrap_or(&file)
        .display()
        .to_string();
    match session.render_source() {
        RenderSource::Missing => {
            format!("{shown} is not there yet: a change makes it. Until then the engine's defaults apply.")
        }
        RenderSource::Unreadable(reason) => {
            format!("{shown} cannot be read ({reason}). A change writes it again.")
        }
        RenderSource::File | RenderSource::NoProject => {
            format!("Saved in {shown}. The game and the viewport draw with these settings.")
        }
    }
}
