//! The right side of the top bar, from the right: Settings, Build and the open project
//! (REQ-EDITOR-100, REQ-EDITOR-103, REQ-EDITOR-104).

use egui::{vec2, Atom, IdSalt, Label, Rect, RectAlign, Response, RichText, Sense, Ui};

use crate::session::{EditorSession, Progress, Task};

use super::super::actions::Action;
use super::super::icons;
use super::super::task_paint::{progress_bar, spinner, units_text};
use super::super::theme::{self, tokens};
use super::super::EditorShell;

/// The accessible name of the Build button. Not "Build", which is the item of the File menu.
pub(super) const BUILD_NAME: &str = "Build the game";

/// The size of the Settings button, in points.
const SETTINGS_BUTTON: egui::Vec2 = vec2(26.0, tokens::ROW_HEIGHT);

/// The widest the name of the project is drawn, in points; a longer name is cut.
const PROJECT_WIDTH: f32 = 220.0;

/// What the user asked for on the right side of the bar.
pub(super) enum RightClick {
    /// Build the project.
    Build,
    /// Show the build that runs in the list of tasks of the status bar.
    ShowProgress,
}

impl EditorShell {
    /// Draws the right side of the bar into `ui`, laid out from the right, and gives what
    /// was clicked.
    pub(super) fn right_side(&mut self, ui: &mut Ui) -> Option<RightClick> {
        self.settings_button(ui);
        ui.add_space(tokens::SPACE_4);
        let click = build_button(ui, &self.session, self.is_enabled(Action::Build));
        ui.add_space(tokens::SPACE_12);
        project_label(ui, &self.session);
        click
    }

    /// The gear: a menu of the settings of the editor.
    fn settings_button(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(SETTINGS_BUTTON, Sense::click());
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
        paint_icon_button(ui, rect, &response, open);
        let font = theme::icon_font(tokens::ICON_SIZE, false);
        let colour = if response.hovered() || open {
            tokens::TEXT_PRIMARY
        } else {
            tokens::TEXT_SECONDARY
        };
        let centre = rect.center();
        let align = egui::Align2::CENTER_CENTER;
        ui.painter()
            .text(centre, align, icons::SETTINGS, font, colour);
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), "Settings")
        });
        let response = response.on_hover_text("Settings");
        egui::Popup::menu(&response)
            .align(RectAlign::BOTTOM_END)
            .show(|ui| self.settings_menu(ui));
    }
}

/// The fill of an icon button: the colour of hover, of press, or of a menu that is open; and
/// the focus ring when it has the keyboard focus.
fn paint_icon_button(ui: &Ui, rect: Rect, response: &Response, open: bool) {
    let radius = egui::CornerRadius::same(tokens::RADIUS_FIELD);
    let fill = if open || response.is_pointer_button_down_on() {
        Some(tokens::BG_ACTIVE)
    } else if response.hovered() {
        Some(tokens::BG_HOVER)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, radius, fill);
    }
    if response.has_focus() {
        let ring = egui::Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        let kind = egui::StrokeKind::Inside;
        ui.painter().rect_stroke(rect, radius, ring, kind);
    }
}

/// Build: the icon and the word; while the build runs, a spinner in place of the icon and
/// the bar of its progress under the button. A click builds, or, while the build runs,
/// shows it in the list of tasks of the status bar.
fn build_button(ui: &mut Ui, session: &EditorSession, enabled: bool) -> Option<RightClick> {
    let progress = session
        .task_progress()
        .filter(|progress| progress.task == Task::Build);
    if let Some(progress) = progress {
        return building_button(ui, &progress).then_some(RightClick::ShowProgress);
    }
    let icon = RichText::new(icons::BUILD)
        .font(theme::icon_font(tokens::ICON_SIZE, false))
        .color(tokens::TEXT_SECONDARY);
    let button = egui::Button::new((icon, "Build")).min_size(vec2(0.0, tokens::ROW_HEIGHT));
    let response = ui.add_enabled(enabled, button);
    let response = response
        .accessible_name(BUILD_NAME)
        .on_hover_text("Build the game into the folder Build/")
        .on_disabled_hover_text(format!("Build\n{}", build_why(session)));
    response.clicked().then_some(RightClick::Build)
}

/// Why Build cannot act now.
fn build_why(session: &EditorSession) -> &'static str {
    let Some(project) = &session.project else {
        return "Open a project to build it";
    };
    if project.descriptor.game.is_none() {
        return "The project names no program of its game";
    }
    if !session.play_state().is_editing() {
        return "Stop play mode to build";
    }
    "A program of the game runs. Stop it first"
}

/// The Build button while the build runs. Gives whether it was clicked.
fn building_button(ui: &mut Ui, progress: &Progress) -> bool {
    let id = IdSalt::new("build_spinner");
    let size = vec2(tokens::ICON_SIZE_SMALL, tokens::ICON_SIZE_SMALL);
    let atoms = (Atom::custom(id, size), "Build");
    let button = egui::Button::new(atoms)
        .selected(true)
        .min_size(vec2(0.0, tokens::ROW_HEIGHT));
    let shown = button.atom_ui(ui);
    if let Some(rect) = shown.rect(id) {
        spinner(ui, rect, tokens::TEXT_PRIMARY);
    }
    let rect = shown.response.rect;
    let top = rect.bottom() + tokens::SPACE_2;
    let bar = Rect::from_min_max(
        egui::pos2(rect.left(), top),
        egui::pos2(rect.right(), top + tokens::SPACE_2),
    );
    progress_bar(ui, bar, progress.units.map(|units| units.fraction()));
    let stage = progress.stage_text();
    let tip = match progress.units {
        Some(units) => format!(
            "{stage}  ·  {}\nClick to see it in the list of tasks",
            units_text(units)
        ),
        None => format!("{stage}\nClick to see it in the list of tasks"),
    };
    let response = shown
        .response
        .accessible_name(BUILD_NAME)
        .on_hover_text(tip);
    response.clicked()
}

/// The icon of a project and its name, or that no project is open; the folder of the
/// project when the pointer is over it.
fn project_label(ui: &mut Ui, session: &EditorSession) {
    let (name, colour, folder) = match &session.project {
        Some(project) => (
            project.name().to_owned(),
            tokens::TEXT_SECONDARY,
            Some(project.root.display().to_string()),
        ),
        None => ("No project".to_owned(), tokens::TEXT_DISABLED, None),
    };
    let width = ui.available_width().min(PROJECT_WIDTH);
    let label = ui
        .scope(|ui| {
            ui.set_max_width(width);
            ui.add(Label::new(RichText::new(name).color(colour)).truncate())
        })
        .inner;
    if let Some(folder) = folder {
        label.on_hover_text(folder);
    }
    if ui.available_width() > tokens::ICON_SIZE {
        let icon = RichText::new(icons::PROJECT)
            .font(theme::icon_font(tokens::ICON_SIZE_SMALL, false))
            .color(tokens::TEXT_DISABLED);
        ui.add(Label::new(icon).selectable(false));
    }
}
