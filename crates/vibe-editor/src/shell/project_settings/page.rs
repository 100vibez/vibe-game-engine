//! The two sides of the Project Settings window: the list of categories with the search at
//! the left, and the page of settings at the right.

use egui::{Align2, Response, Sense, Ui, WidgetInfo};
use vibe_engine::renderer::RenderChoices;

use super::table::{Category, Setting};
use super::WindowState;
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The height of a row of the page and of an item of the list.
const ROW_HEIGHT: f32 = 28.0;
/// The width of the names of settings.
const LABEL_WIDTH: f32 = 188.0;
/// The room at the left of a name for the mark of a changed value.
const MARK_ROOM: f32 = 12.0;
/// The radius of the mark of a changed value.
const MARK_RADIUS: f32 = 2.5;
/// The side of a button with an icon only.
const ICON_BUTTON: f32 = 24.0;
/// How far below the top of the page a section still counts as the one shown.
const CURRENT_SLACK: f32 = 24.0;
/// The size of the icon in the search field.
const SEARCH_ICON_SIZE: f32 = 13.0;

/// The settings of `category` that the search shows, by their place.
fn shown(category: &Category, search: &str, choices: &RenderChoices) -> Vec<usize> {
    let whole = matches(search, category.name);
    let found =
        |setting: &Setting| whole || matches(search, setting.name) || matches(search, setting.hint);
    let settings = category.settings.iter().enumerate();
    settings
        .filter(|(_, setting)| (setting.shown)(choices) && found(setting))
        .map(|(index, _)| index)
        .collect()
}

/// Whether every word of `search` is in `text`, in any case.
pub(super) fn matches(search: &str, text: &str) -> bool {
    let text = text.to_lowercase();
    search
        .split_whitespace()
        .all(|word| text.contains(&word.to_lowercase()))
}

/// The page: a section for each category with a setting that the search shows.
pub(super) fn page(
    ui: &mut Ui,
    categories: &[Category],
    state: &mut WindowState,
    choices: &mut RenderChoices,
    defaults: &RenderChoices,
) {
    let scroll_to = state.scroll_to.take();
    let margin = egui::Margin::symmetric(tokens::SPACE_24 as i8, tokens::SPACE_16 as i8);
    // The scroll bar shows also while the pointer is elsewhere, and the edges fade where
    // more settings follow (REQ-EDITOR-217).
    let mut scroll = ui.spacing().scroll;
    scroll.dormant_handle_opacity = scroll.active_handle_opacity;
    ui.spacing_mut().scroll = scroll;
    let output = egui::ScrollArea::vertical()
        .auto_shrink(false)
        .show(ui, |ui| {
            egui::Frame::new()
                .inner_margin(margin)
                .show(ui, |ui| {
                    sections(ui, categories, (state, scroll_to), choices, defaults)
                })
                .inner
        });
    theme::paint_scroll_fades(ui, &output, tokens::BG_PANEL);
    let tops = output.inner;
    let top = ui.clip_rect().top() + CURRENT_SLACK;
    let current = tops.iter().rev().find(|(_, y)| *y <= top).or(tops.first());
    state.current = scroll_to.or(current.map(|(index, _)| *index)).unwrap_or(0);
}

/// The sections of the categories that the search shows anything of, or what the page
/// says when it shows nothing. Returns the place and the top of each section.
fn sections(
    ui: &mut Ui,
    categories: &[Category],
    (state, scroll_to): (&WindowState, Option<usize>),
    choices: &mut RenderChoices,
    defaults: &RenderChoices,
) -> Vec<(usize, f32)> {
    let mut tops = Vec::new();
    for (index, category) in categories.iter().enumerate() {
        let rows = shown(category, &state.search, choices);
        if rows.is_empty() {
            continue;
        }
        let scroll = scroll_to == Some(index);
        let top = section(ui, category, &rows, choices, defaults, scroll);
        tops.push((index, top));
    }
    if tops.is_empty() {
        nothing_found(ui, &state.search);
    }
    tops
}

/// A section: the name of the category with its Reset button, and a row per setting.
/// Returns the top of the section.
fn section(
    ui: &mut Ui,
    category: &Category,
    rows: &[usize],
    choices: &mut RenderChoices,
    defaults: &RenderChoices,
    scroll: bool,
) -> f32 {
    let any_changed = rows
        .iter()
        .any(|index| category.settings[*index].differs(choices, defaults));
    let head = ui.horizontal(|ui| {
        ui.set_min_height(ROW_HEIGHT);
        let title = egui::RichText::new(category.name)
            .size(theme::HEADING_SIZE)
            .family(theme::semibold())
            .color(tokens::TEXT_PRIMARY);
        ui.label(title);
        if !any_changed {
            return;
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let name = format!("Reset {}", category.name);
            if reset_button(ui, &name).clicked() {
                let settings = rows.iter().map(|index| &category.settings[*index]);
                settings.for_each(|setting| (setting.copy)(defaults, choices));
            }
        });
    });
    if scroll {
        ui.scroll_to_rect(head.response.rect, Some(egui::Align::TOP));
    }
    let line = egui::Stroke::new(1.0, tokens::LINE_SUBTLE);
    let under = head.response.rect.bottom() + tokens::SPACE_2;
    ui.painter().hline(ui.max_rect().x_range(), under, line);
    ui.add_space(tokens::SPACE_6);
    for index in rows {
        row(ui, &category.settings[*index], choices, defaults);
    }
    ui.add_space(tokens::SPACE_24);
    head.response.rect.top()
}

/// The row of one setting: the mark of a changed value, the name, the control, and the
/// button that puts a changed value back.
fn row(ui: &mut Ui, setting: &Setting, choices: &mut RenderChoices, defaults: &RenderChoices) {
    let changed = setting.differs(choices, defaults);
    ui.horizontal(|ui| {
        ui.set_min_height(ROW_HEIGHT);
        ui.spacing_mut().item_spacing.x = 0.0;
        name(ui, setting, changed);
        (setting.draw)(ui, setting.name, choices);
        ui.add_space(tokens::SPACE_6);
        if changed {
            let name = format!("Reset {}", setting.name);
            if icon_button(ui, icons::RESET, &name, true).clicked() {
                (setting.copy)(defaults, choices);
            }
        }
    });
}

/// The name of a setting, in `text.primary` with the mark of the accent at its left when it
/// differs from the default; what it does in its tooltip.
fn name(ui: &mut Ui, setting: &Setting, changed: bool) {
    let size = egui::vec2(LABEL_WIDTH, ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, setting.name));
    let painter = ui.painter();
    if changed {
        let centre = egui::pos2(rect.left() + MARK_RADIUS, rect.center().y);
        painter.circle_filled(centre, MARK_RADIUS, tokens::ACCENT);
    }
    let colour = if changed {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = egui::FontId::proportional(theme::BODY_SIZE);
    let wrap = rect.width() - MARK_ROOM - tokens::SPACE_8;
    let galley = painter.layout(setting.name.to_owned(), font, colour, wrap);
    let top = rect.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(rect.left() + MARK_ROOM, top), galley, colour);
    let tip = if changed {
        format!(
            "{}\nChanged from the default of a new project.",
            setting.hint
        )
    } else {
        setting.hint.to_owned()
    };
    response.on_hover_text(tip);
}

/// What the page says when the search finds no setting.
fn nothing_found(ui: &mut Ui, search: &str) {
    ui.add_space(tokens::SPACE_24);
    ui.vertical_centered(|ui| {
        let title = egui::RichText::new(format!(
            "No setting matches \u{201c}{}\u{201d}",
            search.trim()
        ))
        .size(theme::HEADING_SIZE)
        .family(theme::semibold())
        .color(tokens::TEXT_PRIMARY);
        ui.label(title);
        ui.add_space(tokens::SPACE_4);
        let hint = egui::RichText::new("Search by the name of a setting or by what it does.")
            .color(tokens::TEXT_SECONDARY);
        ui.label(hint);
    });
}

/// The list at the left: the search, then the categories, the one shown marked.
pub(super) fn sidebar(
    ui: &mut Ui,
    categories: &[Category],
    state: &mut WindowState,
    choices: &RenderChoices,
) {
    ui.painter().rect_filled(ui.max_rect(), 0, tokens::BG_BASE);
    let inner = ui.max_rect().shrink(tokens::SPACE_12);
    let mut list = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    list.spacing_mut().item_spacing.y = tokens::SPACE_2;
    search(&mut list, &mut state.search);
    list.add_space(tokens::SPACE_12);
    let group = egui::RichText::new("RENDERING")
        .size(theme::SMALL_SIZE)
        .family(theme::semibold())
        .color(tokens::TEXT_DISABLED);
    list.add(egui::Label::new(group).selectable(false));
    list.add_space(tokens::SPACE_4);
    for (index, category) in categories.iter().enumerate() {
        let found = !shown(category, &state.search, choices).is_empty();
        let current = index == state.current && found;
        if category_item(&mut list, category, current, found).clicked() {
            state.scroll_to = Some(index);
            state.current = index;
        }
    }
}

/// The search of the settings: a field with the icon of search.
fn search(ui: &mut Ui, text: &mut String) {
    let field = egui::TextEdit::singleline(text)
        .hint_text("Search settings")
        .desired_width(f32::INFINITY)
        .min_size(egui::vec2(0.0, tokens::FIELD_HEIGHT))
        .align(Align2::LEFT_CENTER)
        .margin(egui::Margin {
            left: tokens::SPACE_24 as i8,
            right: tokens::SPACE_6 as i8,
            top: tokens::SPACE_2 as i8,
            bottom: tokens::SPACE_2 as i8,
        });
    let response = ui.add(field).accessible_name("Search settings");
    ui.painter().text(
        egui::pos2(
            response.rect.left() + tokens::SPACE_8,
            response.rect.center().y,
        ),
        Align2::LEFT_CENTER,
        icons::SEARCH,
        theme::icon_font(SEARCH_ICON_SIZE, false),
        tokens::TEXT_SECONDARY,
    );
    if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        text.clear();
    }
}

/// An item of the list of categories: its icon and its name. The category shown has the
/// selection's fill and a bar of the accent; one that the search finds nothing in is dimmed.
fn category_item(ui: &mut Ui, category: &Category, current: bool, found: bool) -> Response {
    let size = egui::vec2(ui.available_width(), ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(egui::Role::Button, true, current, category.name));
    let painter = ui.painter();
    if current {
        painter.rect_filled(rect, tokens::RADIUS_FIELD, tokens::SELECTION);
        let bar = egui::Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
        painter.rect_filled(bar, 1, tokens::ACCENT);
    } else if response.hovered() {
        painter.rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_HOVER);
    }
    let (icon_colour, text_colour) = match (current, found) {
        (_, false) => (tokens::TEXT_DISABLED, tokens::TEXT_DISABLED),
        (true, true) => (tokens::TEXT_PRIMARY, tokens::TEXT_PRIMARY),
        (false, true) => (tokens::TEXT_SECONDARY, tokens::TEXT_PRIMARY),
    };
    let icon_at = egui::pos2(rect.left() + tokens::SPACE_8, rect.center().y);
    let font = theme::icon_font(tokens::ICON_SIZE, false);
    painter.text(
        icon_at,
        Align2::LEFT_CENTER,
        category.icon,
        font,
        icon_colour,
    );
    let text_at = icon_at + egui::vec2(tokens::ICON_SIZE + tokens::SPACE_8, 0.0);
    let font = egui::FontId::proportional(theme::BODY_SIZE);
    painter.text(
        text_at,
        Align2::LEFT_CENTER,
        category.name,
        font,
        text_colour,
    );
    response
}

/// A square button with an icon, named `name` in its tooltip and for assistive technology.
pub(super) fn icon_button(ui: &mut Ui, icon: char, name: &str, enabled: bool) -> Response {
    let size = egui::Vec2::splat(ICON_BUTTON);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, name));
    let hot = enabled && response.hovered();
    if hot {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_HOVER);
    }
    let colour = match (enabled, hot) {
        (false, _) => tokens::TEXT_DISABLED,
        (true, true) => tokens::TEXT_PRIMARY,
        (true, false) => tokens::TEXT_SECONDARY,
    };
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    ui.painter()
        .text(rect.center(), Align2::CENTER_CENTER, icon, font, colour);
    response.on_hover_text(name)
}

/// The button that puts every value of a section back: its icon and "Reset".
fn reset_button(ui: &mut Ui, name: &str) -> Response {
    let font = egui::FontId::proportional(theme::BODY_SIZE);
    let text = ui
        .painter()
        .layout_no_wrap("Reset".to_owned(), font, tokens::TEXT_SECONDARY);
    let width = tokens::SPACE_8 * 2.0 + tokens::ICON_SIZE_SMALL + tokens::SPACE_6 + text.size().x;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, ICON_BUTTON), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, name));
    let colour = if response.hovered() {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_HOVER);
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let icon_at = egui::pos2(rect.left() + tokens::SPACE_8, rect.center().y);
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    ui.painter()
        .text(icon_at, Align2::LEFT_CENTER, icons::RESET, font, colour);
    let text_at = icon_at + egui::vec2(tokens::ICON_SIZE_SMALL + tokens::SPACE_6, 0.0);
    let top = rect.center().y - text.size().y / 2.0;
    ui.painter()
        .galley(egui::pos2(text_at.x, top), text, colour);
    response.on_hover_text("Put every value of this section back to the default of a new project")
}
