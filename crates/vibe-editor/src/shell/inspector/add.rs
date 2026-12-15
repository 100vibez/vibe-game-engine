//! Add Component (REQ-EDITOR-067, REQ-EDITOR-126): a button over the width of the pane at the
//! end of the sections, which opens a list with a search field, the components of the
//! engine and then those of the game, each with its icon and its name in words. Under the
//! list, Update Game Components runs the game's program, so that the list knows the game's
//! components again (REQ-EDITOR-081).

use uuid::Uuid;

use super::components::component_icon;
use super::words::words;
use super::{Action, Addable, Fields};
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The height of the Add Component button.
const BUTTON_HEIGHT: f32 = 28.0;
/// The tallest that the list of components is before it scrolls.
const LIST_HEIGHT: f32 = 320.0;
/// The item under the list that runs the game's program to write the types of its
/// components.
const UPDATE_TYPES: &str = "Update Game Components";

/// Draws Add Component for `entity`. Disabled when there is nothing to add.
pub(super) fn show(fields: &mut Fields<'_>, ui: &mut egui::Ui, entity: Uuid) {
    let addable = Addable {
        built_in: fields.session.addable_components(entity),
        game: fields.session.addable_game_components(entity),
    };
    let any = !addable.built_in.is_empty() || !addable.game.is_empty();
    let line = egui::Stroke::new(1.0, tokens::LINE_SUBTLE);
    let top = ui.cursor().top();
    ui.painter().hline(ui.max_rect().x_range(), top + 0.5, line);
    egui::Frame::new()
        .inner_margin(egui::Margin {
            left: tokens::PANE_MARGIN_X as i8,
            right: tokens::PANE_MARGIN_X as i8,
            top: tokens::SPACE_12 as i8,
            bottom: tokens::SPACE_8 as i8,
        })
        .show(ui, |ui| {
            let width = ui.available_width();
            let button = egui::Button::new(label())
                .min_size(egui::vec2(width, BUTTON_HEIGHT))
                .fill(tokens::BG_RAISED);
            let button = ui.add_enabled(any, button).accessible_name("Add Component");
            let search_id = ui.make_persistent_id("add component search");
            if button.clicked() {
                fields.state.add_search.clear();
                ui.memory_mut(|memory| memory.request_focus(search_id));
            }
            // Under the button, or over it at the bottom of the pane.
            let aligns = [egui::RectAlign::TOP_START];
            let chosen = egui::Popup::menu(&button)
                .width(width)
                .align(egui::RectAlign::BOTTOM_START)
                .align_alternatives(&aligns)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    let chosen = list(fields, ui, entity, &addable, search_id);
                    chosen.or_else(|| update_types(fields, ui))
                })
                .and_then(|shown| shown.inner);
            fields.actions.extend(chosen);
        });
}

/// The text of the button: the icon of adding, then "Add Component".
fn label() -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let icon = egui::TextFormat {
        font_id: theme::icon_font(tokens::ICON_SIZE_SMALL, false),
        color: tokens::TEXT_SECONDARY,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(&icons::ADD.to_string(), 0.0, icon);
    let text = egui::TextFormat {
        font_id: egui::FontId::proportional(theme::BODY_SIZE),
        color: tokens::TEXT_PRIMARY,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append("Add Component", tokens::SPACE_6, text);
    job
}

/// The open list: the search field, then the components that match it, by origin. Returns
/// the action of the one clicked.
fn list(
    fields: &mut Fields<'_>,
    ui: &mut egui::Ui,
    entity: Uuid,
    addable: &Addable,
    search_id: egui::Id,
) -> Option<Action> {
    let field = egui::TextEdit::singleline(&mut fields.state.add_search)
        .id(search_id)
        .hint_text("Search components")
        .desired_width(f32::INFINITY);
    ui.add(field).accessible_name("Search components");
    let search = fields.state.add_search.clone();
    let found = |name: &str| super::row::matches(&search, &words(name));
    let built_in: Vec<_> = addable
        .built_in
        .iter()
        .filter(|component| found(component.name()))
        .collect();
    let game: Vec<&String> = addable.game.iter().filter(|name| found(name)).collect();
    if built_in.is_empty() && game.is_empty() {
        ui.label(egui::RichText::new("No component matches").color(tokens::TEXT_DISABLED));
        return None;
    }
    let mut chosen = None;
    egui::ScrollArea::vertical()
        .max_height(LIST_HEIGHT)
        .show(ui, |ui| {
            if !built_in.is_empty() {
                group(ui, "Engine");
            }
            for component in built_in {
                if item(ui, component.name()) {
                    chosen = Some(Action::AddComponent(entity, *component));
                }
            }
            if !game.is_empty() {
                group(ui, "Game");
            }
            for name in game {
                if item(ui, name) {
                    chosen = Some(Action::AddGameComponent(entity, name.clone()));
                }
            }
        });
    if chosen.is_some() {
        ui.close();
    }
    chosen
}

/// Update Game Components, under the list: runs the program of the game to write the types of
/// its components, and the list offers them when it ends (REQ-EDITOR-081). Enabled as long
/// as the program can run.
fn update_types(fields: &Fields<'_>, ui: &mut egui::Ui) -> Option<Action> {
    ui.separator();
    let mut job = egui::text::LayoutJob::default();
    let icon = egui::TextFormat {
        font_id: theme::icon_font(tokens::ICON_SIZE_SMALL, false),
        color: tokens::TEXT_SECONDARY,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(&icons::REFRESH.to_string(), 0.0, icon);
    let text = egui::TextFormat {
        font_id: egui::FontId::proportional(theme::BODY_SIZE),
        color: tokens::TEXT_PRIMARY,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(UPDATE_TYPES, tokens::SPACE_8, text);
    let enabled = fields.session.can_write_component_types();
    let button = egui::Button::selectable(false, job).min_size(egui::vec2(0.0, tokens::ROW_HEIGHT));
    let item = ui
        .add_enabled(enabled, button)
        .accessible_name(UPDATE_TYPES);
    let item = item
        .on_hover_text(
            "Run the game's program, so that this list offers its components as they are now",
        )
        .on_disabled_hover_text(
            "Needs a project that names the game's program, while no game runs",
        );
    if !item.clicked() {
        return None;
    }
    ui.close();
    Some(Action::WriteComponentTypes)
}

/// The heading of a group of the list.
fn group(ui: &mut egui::Ui, title: &str) {
    ui.add_space(tokens::SPACE_4);
    ui.label(
        egui::RichText::new(title)
            .size(theme::SMALL_SIZE)
            .color(tokens::TEXT_DISABLED),
    );
}

/// An item of the list: the icon of the component and its name in words. Returns whether it
/// was clicked.
fn item(ui: &mut egui::Ui, name: &str) -> bool {
    let (icon, colour) = component_icon(name);
    let title = words(name);
    let mut job = egui::text::LayoutJob::default();
    let icon_format = egui::TextFormat {
        font_id: theme::icon_font(tokens::ICON_SIZE_SMALL, false),
        color: colour,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(&icon.to_string(), 0.0, icon_format);
    let text = egui::TextFormat {
        font_id: egui::FontId::proportional(theme::BODY_SIZE),
        color: tokens::TEXT_PRIMARY,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(&title, tokens::SPACE_8, text);
    let button = egui::Button::selectable(false, job).min_size(egui::vec2(0.0, tokens::ROW_HEIGHT));
    ui.add(button).accessible_name(&title).clicked()
}
